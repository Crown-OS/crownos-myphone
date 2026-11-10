use std::path::PathBuf;

/// What the phone is asked to capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CaptureKind {
    Photo,
    ScanPdf,
    ScanJpeg,
    Sketch,
}

impl CaptureKind {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Photo => "Photo",
            Self::ScanPdf | Self::ScanJpeg => "Scan",
            Self::Sketch => "Sketch",
        }
    }

    /// Scans go with documents, photos and sketches with pictures.
    #[must_use]
    pub const fn is_document(self) -> bool {
        matches!(self, Self::ScanPdf | Self::ScanJpeg)
    }
}

/// How a capture ended.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CaptureOutcome {
    Pending,
    Saved { path: PathBuf, mime: String },
    Cancelled,
    Failed(String),
}
