use super::time::UnixMillis;

/// One voicemail the phone holds, with its transcript when the phone has one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Voicemail {
    pub id: String,
    pub number: String,
    pub name: Option<String>,
    pub received: UnixMillis,
    pub duration_s: u32,
    pub heard: bool,
    pub transcript: Option<String>,
    pub transcript_truncated: bool,
    /// The blob to fetch to hear it; `None` when the phone cannot share the audio.
    pub audio_key: Option<String>,
}

impl Voicemail {
    #[must_use]
    pub fn caller(&self) -> &str {
        self.name
            .as_deref()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or(&self.number)
    }
}
