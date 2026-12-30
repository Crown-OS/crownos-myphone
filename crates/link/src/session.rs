//! The connection to crownlink for as long as the window is open.

use std::{ops::ControlFlow, path::PathBuf, time::Duration};

use crownlink_linux::{
    client::{Backoff, Gained, Resync, decode_event},
    ipc::proto::{self as proto, DeviceInfo, FeatureSet},
};
use crownos_ipc::adapter::tokio::AsyncClient;
use crownos_myphone_core::bridge::link::{LinkCommand, LinkEvent};
use tokio::{
    sync::mpsc::{UnboundedReceiver, UnboundedSender},
    time::{Instant, sleep_until, timeout},
};

use crate::{
    LinkError,
    job::{Job, Progress},
    phones::{Followup, Phones, Terms},
    plan::{self, Read},
    subscribe::{Scope, subscribe},
};

const FIRST_RETRY_DELAY: Duration = Duration::from_millis(250);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(15);
/// The device listing and subscriptions, which the daemon answers at once.
const SETUP_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
enum Endpoint {
    Session,
    Directory(PathBuf),
}

impl Endpoint {
    fn connect(&self) -> Result<AsyncClient, crownos_ipc::Error> {
        match self {
            Self::Session => AsyncClient::connect(proto::SERVICE),
            Self::Directory(dir) => AsyncClient::connect_in(dir, proto::SERVICE),
        }
    }
}

/// Serves `commands` against the session's crownlink until every command
/// sender is gone, reporting to `events`.
pub async fn run(events: UnboundedSender<LinkEvent>, commands: UnboundedReceiver<LinkCommand>) {
    serve_link(Endpoint::Session, Scope::Full, events, commands).await;
}

/// Like [`run`] against a crownlink bound in `dir`.
pub async fn run_in(
    dir: PathBuf,
    events: UnboundedSender<LinkEvent>,
    commands: UnboundedReceiver<LinkCommand>,
) {
    serve_link(Endpoint::Directory(dir), Scope::Full, events, commands).await;
}

/// Watch paired devices without a command channel or subscriptions to phone content.
pub async fn watch_devices(events: UnboundedSender<LinkEvent>) {
    let (_keep_open, commands) = tokio::sync::mpsc::unbounded_channel();
    tokio::select! {
        () = events.closed() => {}
        () = serve_link(Endpoint::Session, Scope::Devices, events.clone(), commands) => {}
    }
}

async fn serve_link(
    endpoint: Endpoint,
    scope: Scope,
    events: UnboundedSender<LinkEvent>,
    mut commands: UnboundedReceiver<LinkCommand>,
) {
    let mut announced = None;
    let mut backoff = Backoff::new(FIRST_RETRY_DELAY, MAX_RETRY_DELAY);
    loop {
        let mut held = Duration::ZERO;
        if let Some(session) = Session::open(&endpoint, scope).await {
            let opened = Instant::now();
            announce(&events, &mut announced, true);
            if session.serve(&mut commands, &events).await.is_break() {
                return;
            }
            held = opened.elapsed();
        }
        announce(&events, &mut announced, false);
        let retry_at = Instant::now() + backoff.pause_after(held);
        if refuse_until(retry_at, &mut commands, &events)
            .await
            .is_break()
        {
            return;
        }
    }
}

fn announce(events: &UnboundedSender<LinkEvent>, announced: &mut Option<bool>, available: bool) {
    if *announced == Some(available) {
        return;
    }
    *announced = Some(available);
    events.send(LinkEvent::Available(available)).ok();
}

fn emit(events: &UnboundedSender<LinkEvent>, batch: Vec<LinkEvent>) {
    for event in batch {
        events.send(event).ok();
    }
}

/// Turns commands away until `deadline`; `Break` once every sender is gone.
async fn refuse_until(
    deadline: Instant,
    commands: &mut UnboundedReceiver<LinkCommand>,
    events: &UnboundedSender<LinkEvent>,
) -> ControlFlow<()> {
    loop {
        tokio::select! {
            () = sleep_until(deadline) => return ControlFlow::Continue(()),
            command = commands.recv() => match command {
                Some(command) => emit(events, plan::plan(command).fail(LinkError::Unavailable)),
                None => return ControlFlow::Break(()),
            },
        }
    }
}

async fn expiry(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => sleep_until(deadline).await,
        None => std::future::pending().await,
    }
}

/// A request on its way. An answer about something the device stopped sharing
/// after it was asked for is not true any more, so the request then fails.
struct Flight {
    job: Box<dyn Job>,
    terms: Option<Terms>,
}

struct Session {
    scope: Scope,
    client: AsyncClient,
    phones: Phones,
    flights: Vec<Flight>,
    resync: Resync,
}

impl Session {
    async fn open(endpoint: &Endpoint, scope: Scope) -> Option<Self> {
        let mut client = endpoint.connect().ok()?;
        timeout(SETUP_TIMEOUT, subscribe(&mut client, scope))
            .await
            .ok()?
            .ok()?;
        Some(Self {
            scope,
            client,
            phones: Phones::default(),
            flights: Vec::new(),
            resync: Resync::default(),
        })
    }

    /// Serves until the connection breaks (`Continue`) or the window is gone
    /// (`Break`). Whatever was still in flight then fails and is not sent
    /// again, since it may have worked, and what the phones said goes.
    async fn serve(
        mut self,
        commands: &mut UnboundedReceiver<LinkCommand>,
        events: &UnboundedSender<LinkEvent>,
    ) -> ControlFlow<()> {
        let flow = self.serve_until_closed(commands, events).await;
        for mut flight in self.flights.drain(..) {
            emit(events, flight.job.fail(LinkError::Unavailable));
        }
        let mut out = Vec::new();
        self.phones.seed(Vec::new(), &mut out);
        emit(events, out);
        flow
    }

    async fn serve_until_closed(
        &mut self,
        commands: &mut UnboundedReceiver<LinkCommand>,
        events: &UnboundedSender<LinkEvent>,
    ) -> ControlFlow<()> {
        if self.relist(events).await.is_err() {
            return ControlFlow::Continue(());
        }
        if self.scope == Scope::Full {
            self.launch(plan::computer_headsets(), None, events);
        }
        loop {
            let deadline = self.flights.iter().map(|held| held.job.deadline()).min();
            let resync = self.resync.due().map(Instant::from_std);
            tokio::select! {
                command = commands.recv() => match command {
                    Some(command) => self.carry_out(command, events),
                    None => return ControlFlow::Break(()),
                },
                pumped = self.client.pump() => if pumped.is_err() {
                    return ControlFlow::Continue(());
                },
                () = expiry(deadline) => {}
                () = expiry(resync) => if self.reread(events).await.is_err() {
                    return ControlFlow::Continue(());
                },
            }
            self.harvest(events);
            if self.settle(events).await.is_err() {
                return ControlFlow::Continue(());
            }
            self.harvest(events);
            if self.client.client().is_closed() {
                return ControlFlow::Continue(());
            }
        }
    }

    fn carry_out(&mut self, command: LinkCommand, events: &UnboundedSender<LinkEvent>) {
        let subject = plan::subject(&command);
        let mut job = plan::plan(command);
        let terms = match subject {
            Some((id, feature)) => {
                let Some(terms) = self.phones.terms(id, FeatureSet::EMPTY.with(feature)) else {
                    emit(events, job.fail(LinkError::Withdrawn));
                    return;
                };
                Some(terms)
            }
            None => None,
        };
        self.launch(job, terms, events);
    }

    fn launch(
        &mut self,
        mut job: Box<dyn Job>,
        terms: Option<Terms>,
        events: &UnboundedSender<LinkEvent>,
    ) {
        match job.start(self.client.client_mut()) {
            Ok(()) => self.flights.push(Flight { job, terms }),
            Err(error) => emit(events, job.fail(error.into())),
        }
    }

    /// Reports the answers that came. crownlink gave each of them before the
    /// events that are still queued, which must thus be applied after.
    fn harvest(&mut self, events: &UnboundedSender<LinkEvent>) {
        let now = Instant::now();
        let client = self.client.client_mut();
        let phones = &self.phones;
        self.flights.retain_mut(|Flight { job, terms }| {
            if terms.as_ref().is_some_and(|terms| !phones.hold(terms)) {
                emit(events, job.fail(LinkError::Withdrawn));
                return false;
            }
            match job.poll(client) {
                Progress::Done(answer) => {
                    emit(events, answer);
                    false
                }
                Progress::Waiting if job.deadline() <= now => {
                    emit(events, job.fail(LinkError::TimedOut));
                    false
                }
                Progress::Waiting => true,
            }
        });
    }

    /// The listing is the ground truth after every (re)connect, since events
    /// are neither replayed nor guaranteed.
    async fn relist(&mut self, events: &UnboundedSender<LinkEvent>) -> Result<(), LinkError> {
        let gained = self.list(events).await?;
        self.read(&gained, events);
        Ok(())
    }

    /// Reads everything again, in case an event was dropped without a trace.
    async fn reread(&mut self, events: &UnboundedSender<LinkEvent>) -> Result<(), LinkError> {
        self.resync.start();
        self.list(events).await?;
        self.read(&self.phones.everything_shared(), events);
        Ok(())
    }

    async fn list(
        &mut self,
        events: &UnboundedSender<LinkEvent>,
    ) -> Result<Vec<Gained>, LinkError> {
        let listing = self
            .client
            .call::<proto::devices>(&proto::devices {}, Vec::new());
        let devices: Vec<DeviceInfo> = timeout(SETUP_TIMEOUT, listing)
            .await
            .map_err(|_| LinkError::TimedOut)??;
        let mut out = Vec::new();
        let gained = self.phones.seed(devices, &mut out);
        emit(events, out);
        self.harvest(events);
        Ok(gained)
    }

    fn read(&mut self, gained: &[Gained], events: &UnboundedSender<LinkEvent>) {
        if self.scope == Scope::Devices {
            return;
        }
        for gained in gained {
            let id = gained.link.device();
            for Read { features, job } in plan::read(gained, self.phones.shared(id)) {
                if let Some(terms) = self.phones.terms(id, features) {
                    self.launch(job, Some(terms), events);
                }
            }
        }
    }

    /// Applies every queued event in the order crownlink sent them.
    async fn settle(&mut self, events: &UnboundedSender<LinkEvent>) -> Result<(), LinkError> {
        while let Some(message) = self.client.client_mut().next_event_raw() {
            self.resync.heard_event(std::time::Instant::now());
            let Some(event) = decode_event(&message) else {
                continue;
            };
            let mut out = Vec::new();
            let followup = self.phones.apply(event, &mut out);
            emit(events, out);
            match followup {
                Followup::Settled => {}
                Followup::Read(gained) => self.read(&gained, events),
                Followup::Relist => self.relist(events).await?,
            }
        }
        Ok(())
    }
}
