//! The daemon's events this session subscribes to, and the one state topic
//! it reads: the calls in progress, which no other method reports.

use crownlink_linux::ipc::proto::{self as proto, CallInfo, Event};
use crownos_ipc::{EventMsg, Message, postcard};
use serde::Deserialize;

/// Subscribes `client` to every event [`event`] decodes.
pub(crate) async fn subscribe(
    client: &mut crownos_ipc::adapter::tokio::AsyncClient,
) -> Result<(), crownos_ipc::Error> {
    client.subscribe::<proto::DevicesChanged>().await?;
    client.subscribe::<proto::DeviceConnected>().await?;
    client.subscribe::<proto::BatteryChanged>().await?;
    client.subscribe::<proto::FeatureChanged>().await?;
    client.subscribe::<proto::FeatureFailed>().await?;
    client.subscribe::<proto::CallStateChanged>().await?;
    client.subscribe::<proto::CollectionsChanged>().await?;
    client.subscribe::<proto::FocusChanged>().await?;
    client.subscribe::<proto::LiveActivitiesChanged>().await?;
    client.subscribe::<proto::AudioRoutesChanged>().await?;
    client.subscribe::<proto::CaptureFinished>().await
}

/// One queued event, in a single queue so that their order survives.
pub(crate) fn event(message: &Message) -> Option<Event> {
    fn as_event<E: EventMsg>(message: &Message, wrap: fn(E) -> Event) -> Option<Event> {
        (message.selector == E::SELECTOR)
            .then(|| postcard::from_bytes(&message.payload).ok())
            .flatten()
            .map(wrap)
    }
    as_event(message, Event::DevicesChanged)
        .or_else(|| as_event(message, Event::DeviceConnected))
        .or_else(|| as_event(message, Event::BatteryChanged))
        .or_else(|| as_event(message, Event::FeatureChanged))
        .or_else(|| as_event(message, Event::FeatureFailed))
        .or_else(|| as_event(message, Event::CallStateChanged))
        .or_else(|| as_event(message, Event::CollectionsChanged))
        .or_else(|| as_event(message, Event::FocusChanged))
        .or_else(|| as_event(message, Event::LiveActivitiesChanged))
        .or_else(|| as_event(message, Event::AudioRoutesChanged))
        .or_else(|| as_event(message, Event::CaptureFinished))
}

/// llts-signaling's `CallState { calls }`, whose calls are field for field
/// crownlink's own [`CallInfo`]; postcard ignores any field that follows.
#[derive(Deserialize)]
struct CallState {
    calls: Vec<CallInfo>,
}

/// The calls a device's `Calls` topic holds; none when it published nothing
/// or something this build cannot read.
pub(crate) fn calls(document: Option<&[u8]>) -> Vec<CallInfo> {
    document
        .and_then(|bytes| postcard::from_bytes::<CallState>(bytes).ok())
        .map(|state| state.calls)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use crownlink_linux::ipc::proto::CallStatus;

    use super::*;

    #[test]
    fn the_calls_topic_decodes_as_the_phone_publishes_it() {
        let call = CallInfo {
            call_id: "7".to_owned(),
            number: "123".to_owned(),
            contact_name: Some("Mum".to_owned()),
            status: CallStatus::Active,
            answered_unix_ms: Some(1),
        };
        let published = postcard::to_stdvec(&(vec![call.clone()],)).unwrap_or_default();
        assert_eq!(calls(Some(&published)), [call]);
        assert!(calls(Some(&[0xff, 0xff])).is_empty());
        assert!(calls(None).is_empty());
    }
}
