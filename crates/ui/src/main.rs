use crownos_myphone_core::util::clock::LocalClock;
use crownos_myphone_ui::{app::link_events::finish_link, shell, state::Store, util::worker::pump};
use crownui::{
    kit::provide_configured_theme,
    prelude::{AppConfig, component},
};

fn main() -> anyhow::Result<()> {
    crownui::run(
        component(|cx| {
            provide_configured_theme(cx);
            let store = Store::new(cx, LocalClock::now());
            let (events, receiver) = tokio::sync::mpsc::unbounded_channel();
            cx.spawn(crownos_myphone_link::watch_devices(events), |_, ()| {});
            pump(cx, receiver, move |cx, events| {
                finish_link(cx, store, events)
            });
            shell(store)
        }),
        AppConfig::new("My Phone").size(520, 700),
    )?;
    Ok(())
}
