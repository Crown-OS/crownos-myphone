//! The daemon's events this session follows.

use crownlink_linux::ipc::proto;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    Devices,
    Full,
}

/// Subscribes `client` to the events the window uses.
pub(crate) async fn subscribe(
    client: &mut crownos_ipc::adapter::tokio::AsyncClient,
    scope: Scope,
) -> Result<(), crownos_ipc::Error> {
    client.subscribe::<proto::DevicesChanged>().await?;
    client.subscribe::<proto::DeviceConnected>().await?;
    client.subscribe::<proto::BatteryChanged>().await?;
    client.subscribe::<proto::FeatureChanged>().await?;
    client.subscribe::<proto::FeatureFailed>().await?;
    if scope == Scope::Devices {
        return Ok(());
    }
    client.subscribe::<proto::CallStateChanged>().await?;
    client.subscribe::<proto::CollectionsChanged>().await?;
    client.subscribe::<proto::FocusChanged>().await?;
    client.subscribe::<proto::LiveActivitiesChanged>().await?;
    client.subscribe::<proto::AudioRoutesChanged>().await?;
    client.subscribe::<proto::CaptureFinished>().await
}
