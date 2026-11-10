//! The connection to crownlink for as long as the window is open.

use std::{ops::ControlFlow, path::PathBuf, time::Duration};

use crownlink_linux::ipc::proto::{self as proto, DeviceId};
use crownos_ipc::adapter::tokio::AsyncClient;
use crownos_myphone_core::bridge::link::{LinkCommand, LinkEvent};
use tokio::{
    sync::mpsc::{UnboundedReceiver, UnboundedSender},
    time::{Instant, sleep_until, timeout},
};

use crate::{
    LinkError, decode,
    job::{Job, Progress},
    plan,
    roster::{Followup, Roster},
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
    serve_link(Endpoint::Session, events, commands).await;
}

/// Like [`run`] against a crownlink bound in `dir`.
pub async fn run_in(
    dir: PathBuf,
    events: UnboundedSender<LinkEvent>,
    commands: UnboundedReceiver<LinkCommand>,
) {
    serve_link(Endpoint::Directory(dir), events, commands).await;
}

async fn serve_link(
    endpoint: Endpoint,
    events: UnboundedSender<LinkEvent>,
    mut commands: UnboundedReceiver<LinkCommand>,
) {
    let mut announced = None;
    let mut delay = FIRST_RETRY_DELAY;
    loop {
        if let Some(session) = Session::open(&endpoint).await {
            announce(&events, &mut announced, true);
            delay = FIRST_RETRY_DELAY;
            if session.serve(&mut commands, &events).await.is_break() {
                return;
            }
        }
        announce(&events, &mut announced, false);
        if refuse_until(Instant::now() + delay, &mut commands, &events)
            .await
            .is_break()
        {
            return;
        }
        delay = (delay * 2).min(MAX_RETRY_DELAY);
    }
}

fn announce(events: &UnboundedSender<LinkEvent>, announced: &mut Option<bool>, available: bool) {
    if *announced == Some(available) {
        return;
    }
    *announced = Some(available);
    events.send(LinkEvent::Available(available)).ok();
    if !available {
        events.send(LinkEvent::Phones(Vec::new())).ok();
    }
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

struct Session {
    client: AsyncClient,
    roster: Roster,
    jobs: Vec<Box<dyn Job>>,
}

impl Session {
    async fn open(endpoint: &Endpoint) -> Option<Self> {
        let mut client = endpoint.connect().ok()?;
        timeout(SETUP_TIMEOUT, decode::subscribe(&mut client))
            .await
            .ok()?
            .ok()?;
        Some(Self {
            client,
            roster: Roster::default(),
            jobs: Vec::new(),
        })
    }

    /// Serves until the connection breaks (`Continue`) or the window is gone
    /// (`Break`); whatever was still in flight then fails.
    async fn serve(
        mut self,
        commands: &mut UnboundedReceiver<LinkCommand>,
        events: &UnboundedSender<LinkEvent>,
    ) -> ControlFlow<()> {
        let flow = self.serve_until_closed(commands, events).await;
        for mut job in self.jobs.drain(..) {
            emit(events, job.fail(LinkError::Unavailable));
        }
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
        self.launch(plan::computer_headsets(), events);
        loop {
            let deadline = self.jobs.iter().map(|job| job.deadline()).min();
            tokio::select! {
                command = commands.recv() => match command {
                    Some(command) => self.launch(plan::plan(command), events),
                    None => return ControlFlow::Break(()),
                },
                pumped = self.client.pump() => if pumped.is_err() {
                    return ControlFlow::Continue(());
                },
                () = expiry(deadline) => {}
            }
            if self.settle(events).await.is_err() {
                return ControlFlow::Continue(());
            }
            self.harvest(events);
            if self.client.client().is_closed() {
                return ControlFlow::Continue(());
            }
        }
    }

    fn launch(&mut self, mut job: Box<dyn Job>, events: &UnboundedSender<LinkEvent>) {
        match job.start(self.client.client_mut()) {
            Ok(()) => self.jobs.push(job),
            Err(error) => emit(events, job.fail(error.into())),
        }
    }

    fn harvest(&mut self, events: &UnboundedSender<LinkEvent>) {
        let now = Instant::now();
        let client = self.client.client_mut();
        self.jobs.retain_mut(|job| match job.poll(client) {
            Progress::Done(answer) => {
                emit(events, answer);
                false
            }
            Progress::Waiting if job.deadline() <= now => {
                emit(events, job.fail(LinkError::TimedOut));
                false
            }
            Progress::Waiting => true,
        });
    }

    /// The listing is the ground truth after every (re)connect, since events
    /// are neither replayed nor guaranteed.
    async fn relist(&mut self, events: &UnboundedSender<LinkEvent>) -> Result<(), LinkError> {
        let listing = self
            .client
            .call::<proto::devices>(&proto::devices {}, Vec::new());
        let devices = timeout(SETUP_TIMEOUT, listing)
            .await
            .map_err(|_| LinkError::TimedOut)??;
        let arrived = self.roster.seed(devices);
        emit(events, vec![LinkEvent::Phones(self.roster.phones())]);
        self.probe(arrived, events);
        Ok(())
    }

    fn probe(&mut self, arrived: Vec<DeviceId>, events: &UnboundedSender<LinkEvent>) {
        for job in arrived.into_iter().flat_map(plan::probe) {
            self.launch(job, events);
        }
    }

    /// Applies every queued event in the order crownlink sent them.
    async fn settle(&mut self, events: &UnboundedSender<LinkEvent>) -> Result<(), LinkError> {
        let mut out = Vec::new();
        while let Some(message) = self.client.client_mut().next_event_raw() {
            let Some(event) = decode::event(&message) else {
                continue;
            };
            match self.roster.apply(event, &mut out) {
                Followup::Settled => {}
                Followup::Probe(arrived) => self.probe(arrived, events),
                Followup::Relist => {
                    emit(events, std::mem::take(&mut out));
                    self.relist(events).await?;
                }
            }
        }
        emit(events, out);
        Ok(())
    }
}
