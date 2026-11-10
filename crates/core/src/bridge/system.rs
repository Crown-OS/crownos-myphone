use std::path::PathBuf;

/// What the window asks of the desktop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SystemCommand {
    /// Open a link or a file with the user's default handler.
    Open(String),
    /// Play an audio file, stopping whatever was playing.
    Play(PathBuf),
    StopPlayback,
    /// Look up the Wi-Fi network this computer is on.
    ReadWifi,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Playback {
    Playing(PathBuf),
    Stopped,
    Failed(String),
}

/// What the desktop answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SystemEvent {
    Playback(Playback),
    /// The SSID of the Wi-Fi network this computer is on, if any.
    Wifi(Option<String>),
    OpenFailed(String),
    /// Another launch asked this window to open a link.
    OpenUri(String),
}
