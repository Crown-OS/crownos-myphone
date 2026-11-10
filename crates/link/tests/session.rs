#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{path::Path, time::Duration};

use crownlink_linux::ipc::proto::{
    self as proto, CallInfo, CallKind, CallLogEntry, CallLogPage, CallStatus, Collections,
    DeviceClass, DeviceId, DeviceInfo, FeatureSet, LinkKind,
};
use crownos_ipc::{
    MethodMsg, PeerId, RemoteError, Server, ServiceBuilder, adapter::tokio::serve_with_outbox,
    postcard,
};
use crownos_myphone_core::{
    bridge::link::{Action, Collection, LinkCommand, LinkEvent},
    model::{
        call::{CallKind as Kind, CallPhase},
        device::DeviceKey,
    },
};
use tokio::{
    sync::mpsc::{self, UnboundedReceiver, UnboundedSender},
    time::timeout,
};

const PATIENCE: Duration = Duration::from_secs(10);
const PIXEL: DeviceId = DeviceId([1; 32]);
const PIXEL_KEY: DeviceKey = DeviceKey([1; 32]);

fn pixel() -> DeviceInfo {
    DeviceInfo {
        id: PIXEL,
        name: "Pixel".to_owned(),
        class: DeviceClass::Phone,
        trusted: true,
        connected: true,
        link: LinkKind::Lan,
        battery: None,
        features: FeatureSet::EMPTY,
        active: FeatureSet::EMPTY,
    }
}

fn missed_call() -> CallLogEntry {
    CallLogEntry {
        entry_id: "41".to_owned(),
        number: "+15550100".to_owned(),
        name: Some("Ada".to_owned()),
        contact_key: None,
        kind: CallKind::Missed,
        start_unix_ms: 1_000,
        duration_s: 0,
        is_new: true,
        sim_slot: None,
    }
}

/// What the test makes the fake daemon do on its own.
enum Push {
    Call(CallStatus),
    AnswerWifi,
}

fn reply<M: MethodMsg>(
    server: &mut Server,
    peer: PeerId,
    req_id: u32,
    reply: &M::Reply,
) -> Result<(), crownos_ipc::Error> {
    let payload = postcard::to_stdvec(reply)?;
    server.reply(peer, req_id, &payload, Vec::new())
}

/// Stands in for crownlink: one connected phone, a one-row call log, Wi-Fi
/// requests held until the test says, and every other new method unknown,
/// as a daemon before the clusters land answers them.
fn fake_crownlink(dir: &Path) -> UnboundedSender<Push> {
    let mut server = ServiceBuilder::new(proto::SERVICE)
        .directory(dir)
        .build()
        .unwrap();
    let (pushes, mut outbox) = mpsc::unbounded_channel::<Push>();
    tokio::spawn(async move {
        let held_wifi = std::sync::Mutex::new(None::<(PeerId, u32)>);
        serve_with_outbox(
            &mut server,
            |server, peer, message| {
                let id = message.req_id;
                match message.selector {
                    proto::devices::SELECTOR => {
                        reply::<proto::devices>(server, peer, id, &vec![pixel()])?;
                    }
                    proto::collections::SELECTOR => {
                        reply::<proto::collections>(server, peer, id, &Collections::default())?;
                    }
                    proto::state::SELECTOR => reply::<proto::state>(server, peer, id, &None)?,
                    proto::call_log::SELECTOR => {
                        let page = CallLogPage {
                            items: vec![missed_call()],
                            next: None,
                        };
                        reply::<proto::call_log>(server, peer, id, &page)?;
                    }
                    proto::hangup_call::SELECTOR => {
                        reply::<proto::hangup_call>(server, peer, id, &())?;
                    }
                    proto::request_wifi::SELECTOR => *held_wifi.lock().unwrap() = Some((peer, id)),
                    selector => {
                        server.reply_err(peer, id, &RemoteError::unknown_method(selector))?;
                    }
                }
                Ok(true)
            },
            |cx| outbox.poll_recv(cx),
            |server, push| match push {
                Push::Call(status) => {
                    let call = CallInfo {
                        call_id: "7".to_owned(),
                        number: "+15550100".to_owned(),
                        contact_name: None,
                        status,
                        answered_unix_ms: None,
                    };
                    server
                        .emit(&proto::CallStateChanged { id: PIXEL, call })
                        .unwrap();
                }
                Push::AnswerWifi => {
                    if let Some((peer, id)) = held_wifi.lock().unwrap().take() {
                        reply::<proto::request_wifi>(server, peer, id, &()).unwrap();
                    }
                }
            },
        )
        .await
        .unwrap();
    });
    pushes
}

async fn next(events: &mut UnboundedReceiver<LinkEvent>) -> LinkEvent {
    timeout(PATIENCE, events.recv()).await.unwrap().unwrap()
}

/// Skips events until `wanted` picks one out.
async fn until<T>(
    events: &mut UnboundedReceiver<LinkEvent>,
    wanted: impl Fn(LinkEvent) -> Option<T>,
) -> T {
    loop {
        if let Some(found) = wanted(next(events).await) {
            return found;
        }
    }
}

#[tokio::test]
async fn requests_run_side_by_side_and_events_reach_the_window() {
    let dir = tempfile::tempdir().unwrap();
    let pushes = fake_crownlink(dir.path());
    let (events, mut received) = mpsc::unbounded_channel();
    let (commands, inbox) = mpsc::unbounded_channel();
    tokio::spawn(crownos_myphone_link::run_in(
        dir.path().to_path_buf(),
        events,
        inbox,
    ));

    assert_eq!(next(&mut received).await, LinkEvent::Available(true));
    let phones = until(&mut received, |event| match event {
        LinkEvent::Phones(phones) => Some(phones),
        _ => None,
    })
    .await;
    assert_eq!(phones.len(), 1);
    assert_eq!(phones[0].key, PIXEL_KEY);

    commands
        .send(LinkCommand::RequestWifi {
            device: PIXEL_KEY,
            ssid: "Studio".to_owned(),
        })
        .unwrap();
    commands
        .send(LinkCommand::Load {
            device: PIXEL_KEY,
            collection: Collection::Recents,
            cursor: None,
        })
        .unwrap();
    let page = until(&mut received, |event| match event {
        LinkEvent::Recents { page, .. } => Some(page),
        _ => None,
    })
    .await
    .unwrap();
    assert_eq!(page.items[0].kind, Kind::Missed);
    assert_eq!(page.items[0].caller(), "Ada");

    commands
        .send(LinkCommand::HangUp {
            call_id: "7".to_owned(),
        })
        .unwrap();
    let hung_up = until(&mut received, |event| match event {
        LinkEvent::Done { action, result } => Some((action, result)),
        _ => None,
    })
    .await;
    assert_eq!(
        hung_up,
        (Action::HangUp, Ok(())),
        "the Wi-Fi request did not hold it up"
    );

    commands
        .send(LinkCommand::Ring { device: PIXEL_KEY })
        .unwrap();
    let ring = until(&mut received, |event| match event {
        LinkEvent::Done { action, result } => Some((action, result)),
        _ => None,
    })
    .await;
    assert_eq!(
        ring,
        (
            Action::Ring,
            Err("This version of CrownLink cannot do that yet".to_owned())
        )
    );

    pushes.send(Push::Call(CallStatus::Ringing)).unwrap();
    let report = until(&mut received, |event| match event {
        LinkEvent::Call { report, .. } => Some(report),
        _ => None,
    })
    .await;
    assert_eq!(report.phase, CallPhase::Ringing);

    pushes.send(Push::AnswerWifi).unwrap();
    let wifi = until(&mut received, |event| match event {
        LinkEvent::Done { action, result } => Some((action, result)),
        _ => None,
    })
    .await;
    assert_eq!(wifi, (Action::RequestWifi, Ok(())));
}

#[tokio::test]
async fn commands_without_crownlink_fail_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let (events, mut received) = mpsc::unbounded_channel();
    let (commands, inbox) = mpsc::unbounded_channel();
    tokio::spawn(crownos_myphone_link::run_in(
        dir.path().to_path_buf(),
        events,
        inbox,
    ));
    assert_eq!(next(&mut received).await, LinkEvent::Available(false));
    commands
        .send(LinkCommand::Dial {
            device: PIXEL_KEY,
            number: "5550100".to_owned(),
        })
        .unwrap();
    let dial = until(&mut received, |event| match event {
        LinkEvent::Done { action, result } => Some((action, result)),
        _ => None,
    })
    .await;
    assert_eq!(
        dial,
        (Action::Dial, Err("CrownLink is not running".to_owned()))
    );
}
