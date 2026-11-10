/// The phone's call log and voicemail counters, as last published.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct CallCounts {
    pub call_log_revision: u64,
    pub voicemail_revision: u64,
    pub missed: u32,
    pub unheard_voicemails: u32,
    /// The phone can hand over voicemail audio.
    pub voicemail_audio: bool,
    /// The phone has voicemail transcripts.
    pub voicemail_transcripts: bool,
}

/// The phone's address book counters, as last published.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ContactCounts {
    pub revision: u64,
    pub count: u32,
    /// The phone can hand over contact photos.
    pub photos: bool,
}
