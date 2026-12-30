//! Set CROWN_TEST_WAYLAND_SOCKET to a private nested compositor socket.
//! Run with `cargo test --test device_window -- --ignored`.

use std::{
    env,
    error::Error,
    fs,
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

use crownlink_linux::ipc::proto::{
    self, DeviceClass, DeviceId, DeviceInfo, Feature, FeatureSet, LinkKind,
};
use crownos_ipc::{MethodMsg, ServiceBuilder, adapter::tokio::serve, postcard};
use tokio::time::{sleep, timeout};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct Window(Child);

impl Drop for Window {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn frames(trace: &Path) -> Result<usize> {
    Ok(fs::read_to_string(trace)?
        .matches("attach(wl_buffer")
        .count())
}

async fn wait_for_frame(window: &mut Window, trace: &Path, previous: usize) -> Result<()> {
    while frames(trace)? <= previous {
        if let Some(status) = window.0.try_wait()? {
            return Err(format!("My Phone exited with {status}").into());
        }
        sleep(Duration::from_millis(25)).await;
    }
    Ok(())
}

async fn show_phone(root: &Path, window: &mut Window, trace: &Path, connected: bool) -> Result<()> {
    let mut server = ServiceBuilder::new(proto::SERVICE)
        .directory(root.join("crownos"))
        .build()?;
    let phone = DeviceInfo {
        id: DeviceId([4; 32]),
        name: "Test phone".to_owned(),
        class: DeviceClass::Phone,
        trusted: true,
        connected,
        link: LinkKind::Lan,
        battery: None,
        features: FeatureSet::EMPTY
            .with(Feature::Calls)
            .with(Feature::Contacts),
        active: FeatureSet::EMPTY,
    };
    let payload = postcard::to_stdvec(&vec![phone])?;
    let mut listed = false;
    let previous = frames(trace)?;
    let (ready, mut replies) = tokio::sync::mpsc::unbounded_channel();
    let service = serve(&mut server, |server, peer, message| {
        assert_eq!(
            message.selector,
            proto::devices::SELECTOR,
            "the overview must only request the device list"
        );
        server.reply(peer, message.req_id, &payload, Vec::new())?;
        let _ = ready.send(());
        Ok(true)
    });
    tokio::select! {
        result = service => { result?; }
        outcome = async {
            replies.recv().await.ok_or("no reply")?;
            wait_for_frame(window, trace, previous).await?;
            sleep(Duration::from_millis(250)).await;
            Result::Ok(())
        } => { outcome?; listed = true; }
    }
    assert!(listed);
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
#[ignore = "needs a private nested Wayland display"]
async fn the_window_relists_after_the_daemon_restarts_without_reading_phone_content() -> Result<()>
{
    let socket = env::var("CROWN_TEST_WAYLAND_SOCKET")?;
    assert!(Path::new(&socket).is_absolute());
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let trace = root.join("window.log");
    let mut window = Window(
        Command::new(env!("CARGO_BIN_EXE_crownos-myphone"))
            .env("HOME", root)
            .env("CROWN_CONFIG_DIR", root.join("config"))
            .env("CROWN_CONFIG_LAYERS", "")
            .env("XDG_RUNTIME_DIR", root)
            .env("WAYLAND_DISPLAY", socket)
            .env("WAYLAND_DEBUG", "client")
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent/bus")
            .stderr(Stdio::from(fs::File::create(&trace)?))
            .spawn()?,
    );
    timeout(Duration::from_secs(25), async {
        wait_for_frame(&mut window, &trace, 0).await?;
        show_phone(root, &mut window, &trace, true).await?;
        let previous = frames(&trace)?;
        wait_for_frame(&mut window, &trace, previous).await?;
        show_phone(root, &mut window, &trace, false).await
    })
    .await?
}
