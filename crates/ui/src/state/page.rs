use crownui::kit::icons;

/// The window's pages, in sidebar order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Page {
    #[default]
    Recents,
    Contacts,
    Voicemail,
    Keypad,
    Find,
    Media,
    Wifi,
    Insert,
    Activities,
}

impl Page {
    pub const CALLS: [Self; 4] = [Self::Recents, Self::Contacts, Self::Voicemail, Self::Keypad];
    pub const CONTINUITY: [Self; 5] = [
        Self::Find,
        Self::Media,
        Self::Wifi,
        Self::Insert,
        Self::Activities,
    ];

    pub const fn title(self) -> &'static str {
        match self {
            Self::Recents => "Recents",
            Self::Contacts => "Contacts",
            Self::Voicemail => "Voicemail",
            Self::Keypad => "Keypad",
            Self::Find => "Find My",
            Self::Media => "Cast & Audio",
            Self::Wifi => "Wi-Fi",
            Self::Insert => "Insert from Phone",
            Self::Activities => "Live Activities",
        }
    }

    pub const fn icon(self) -> &'static str {
        match self {
            Self::Recents => icons::CLOCK,
            Self::Contacts => icons::CONTACT_ROUND,
            Self::Voicemail => icons::VOICEMAIL,
            Self::Keypad => icons::GRID_3X3,
            Self::Find => icons::LOCATE,
            Self::Media => icons::CAST,
            Self::Wifi => icons::WIFI,
            Self::Insert => icons::CAMERA,
            Self::Activities => icons::ACTIVITY,
        }
    }

    /// Pages the toolbar's search narrows.
    pub const fn is_searchable(self) -> bool {
        matches!(self, Self::Recents | Self::Contacts | Self::Voicemail)
    }
}
