/// What kind of line a contact's number is.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum NumberLabel {
    Mobile,
    Home,
    Work,
    Main,
    Custom(String),
    Other,
}

impl NumberLabel {
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Self::Mobile => "Mobile",
            Self::Home => "Home",
            Self::Work => "Work",
            Self::Main => "Main",
            Self::Custom(label) => label,
            Self::Other => "Phone",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ContactNumber {
    pub number: String,
    pub label: NumberLabel,
}

/// One contact from the phone's address book.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Contact {
    pub key: String,
    pub name: String,
    pub starred: bool,
    pub numbers: Vec<ContactNumber>,
    pub emails: Vec<String>,
    pub organization: Option<String>,
    pub photo_key: Option<String>,
}

impl Contact {
    /// The name to list it under: the name, else the company, else the first number.
    #[must_use]
    pub fn display_name(&self) -> &str {
        [
            Some(self.name.as_str()),
            self.organization.as_deref(),
            self.numbers.first().map(|number| number.number.as_str()),
        ]
        .into_iter()
        .flatten()
        .find(|candidate| !candidate.trim().is_empty())
        .unwrap_or("No name")
    }
}
