use super::time::UnixMillis;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FocusMode {
    Off,
    DoNotDisturb,
    Named(String),
}

/// The phone's Do Not Disturb or Focus mode.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Focus {
    pub mode: FocusMode,
    pub until: Option<UnixMillis>,
}

impl Focus {
    #[must_use]
    pub fn is_on(&self) -> bool {
        self.mode != FocusMode::Off
    }

    #[must_use]
    pub fn title(&self) -> &str {
        match &self.mode {
            FocusMode::Off => "Focus off",
            FocusMode::DoNotDisturb => "Do Not Disturb",
            FocusMode::Named(name) => name,
        }
    }
}
