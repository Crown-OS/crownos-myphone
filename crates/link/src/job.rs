//! One IPC request in flight. Jobs are started on the connection and then
//! polled after every batch of inbound frames, so a slow answer (a location
//! fix, a Wi-Fi approval) never holds up the others.

use std::time::Duration;

use crownos_ipc::{Client, MethodMsg, Pending};
use crownos_myphone_core::bridge::link::LinkEvent;
use tokio::time::Instant;

use crate::LinkError;

pub(crate) enum Progress {
    Waiting,
    Done(Vec<LinkEvent>),
}

pub(crate) trait Job: Send {
    fn start(&mut self, client: &mut Client) -> Result<(), crownos_ipc::Error>;
    fn poll(&mut self, client: &mut Client) -> Progress;
    fn fail(&mut self, error: LinkError) -> Vec<LinkEvent>;
    fn deadline(&self) -> Instant;
}

type Finish<R> = Box<dyn FnOnce(Result<R, LinkError>) -> Vec<LinkEvent> + Send>;

struct Request<M: MethodMsg> {
    args: M::Args,
    patience: Duration,
    pending: Option<Pending<M::Reply>>,
    deadline: Instant,
    finish: Option<Finish<M::Reply>>,
}

/// A method call whose reply `finish` turns into events, given up on after
/// `patience`.
pub(crate) fn request<M>(
    args: M,
    patience: Duration,
    finish: impl FnOnce(Result<M::Reply, LinkError>) -> Vec<LinkEvent> + Send + 'static,
) -> Box<dyn Job>
where
    M: MethodMsg<Args = M> + Send + 'static,
    M::Reply: Send + 'static,
{
    Box::new(Request::<M> {
        args,
        patience,
        pending: None,
        deadline: Instant::now() + patience,
        finish: Some(Box::new(finish)),
    })
}

impl<M> Job for Request<M>
where
    M: MethodMsg + Send,
    M::Args: Send,
    M::Reply: Send,
{
    fn start(&mut self, client: &mut Client) -> Result<(), crownos_ipc::Error> {
        self.deadline = Instant::now() + self.patience;
        self.pending = Some(client.start_request::<M>(&self.args, Vec::new())?);
        Ok(())
    }

    fn poll(&mut self, client: &mut Client) -> Progress {
        let Some(pending) = &self.pending else {
            return Progress::Waiting;
        };
        match client.take(pending) {
            Ok(None) => Progress::Waiting,
            Ok(Some(reply)) => Progress::Done(self.finish(Ok(reply))),
            Err(error) => Progress::Done(self.finish(Err(error.into()))),
        }
    }

    fn fail(&mut self, error: LinkError) -> Vec<LinkEvent> {
        self.finish(Err(error))
    }

    fn deadline(&self) -> Instant {
        self.deadline
    }
}

impl<M: MethodMsg> Request<M> {
    fn finish(&mut self, result: Result<M::Reply, LinkError>) -> Vec<LinkEvent> {
        self.finish
            .take()
            .map(|finish| finish(result))
            .unwrap_or_default()
    }
}

struct Notice<M: MethodMsg> {
    args: M::Args,
}

/// A `notify` method: sent, never answered.
pub(crate) fn notice<M>(args: M) -> Box<dyn Job>
where
    M: MethodMsg<Args = M> + Send + 'static,
{
    Box::new(Notice::<M> { args })
}

impl<M> Job for Notice<M>
where
    M: MethodMsg + Send,
    M::Args: Send,
{
    fn start(&mut self, client: &mut Client) -> Result<(), crownos_ipc::Error> {
        client.notify::<M>(&self.args, Vec::new())
    }

    fn poll(&mut self, _client: &mut Client) -> Progress {
        Progress::Done(Vec::new())
    }

    fn fail(&mut self, _error: LinkError) -> Vec<LinkEvent> {
        Vec::new()
    }

    fn deadline(&self) -> Instant {
        Instant::now()
    }
}

struct Refusal {
    events: Vec<LinkEvent>,
}

/// A command turned down before it reached the daemon; `events` say why.
pub(crate) fn refusal(events: Vec<LinkEvent>) -> Box<dyn Job> {
    Box::new(Refusal { events })
}

impl Job for Refusal {
    fn start(&mut self, _client: &mut Client) -> Result<(), crownos_ipc::Error> {
        Ok(())
    }

    fn poll(&mut self, _client: &mut Client) -> Progress {
        Progress::Done(std::mem::take(&mut self.events))
    }

    fn fail(&mut self, _error: LinkError) -> Vec<LinkEvent> {
        std::mem::take(&mut self.events)
    }

    fn deadline(&self) -> Instant {
        Instant::now()
    }
}
