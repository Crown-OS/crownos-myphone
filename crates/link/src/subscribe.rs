//! The daemon's events this session follows.

use crownlink_linux::ipc::proto;

/// Subscribes `client` to every event [`Phones::apply`] reads.
///
/// [`Phones::apply`]: crate::phones::Phones::apply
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
