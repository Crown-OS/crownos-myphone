use crate::{
    model::{call::RecentCall, contact::Contact, voicemail::Voicemail},
    util::phone_number::digits,
};

/// Fewer digits than this match too many numbers to be worth searching by.
const MIN_DIGITS: usize = 3;

/// A search typed into the toolbar, split once into what it can match.
struct Needle {
    lowercase: String,
    digits: String,
}

impl Needle {
    fn new(query: &str) -> Option<Self> {
        let query = query.trim();
        (!query.is_empty()).then(|| Self {
            lowercase: query.to_lowercase(),
            digits: digits(query),
        })
    }

    fn matches_text(&self, text: &str) -> bool {
        text.to_lowercase().contains(&self.lowercase)
    }

    fn matches_number(&self, number: &str) -> bool {
        self.digits.len() >= MIN_DIGITS && digits(number).contains(&self.digits)
    }
}

#[must_use]
pub fn matches_call(call: &RecentCall, query: &str) -> bool {
    Needle::new(query).is_none_or(|needle| {
        call.name
            .as_deref()
            .is_some_and(|name| needle.matches_text(name))
            || needle.matches_number(&call.number)
            || needle.matches_text(&call.number)
    })
}

#[must_use]
pub fn matches_voicemail(voicemail: &Voicemail, query: &str) -> bool {
    Needle::new(query).is_none_or(|needle| {
        needle.matches_text(voicemail.caller())
            || needle.matches_number(&voicemail.number)
            || voicemail
                .transcript
                .as_deref()
                .is_some_and(|transcript| needle.matches_text(transcript))
    })
}

#[must_use]
pub fn matches_contact(contact: &Contact, query: &str) -> bool {
    Needle::new(query).is_none_or(|needle| {
        needle.matches_text(contact.display_name())
            || contact
                .organization
                .as_deref()
                .is_some_and(|organization| needle.matches_text(organization))
            || contact
                .numbers
                .iter()
                .any(|number| needle.matches_number(&number.number))
            || contact
                .emails
                .iter()
                .any(|email| needle.matches_text(email))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::contact::{ContactNumber, NumberLabel};

    fn ada() -> Contact {
        Contact {
            key: "1".to_owned(),
            name: "Ada Lovelace".to_owned(),
            starred: false,
            numbers: vec![ContactNumber {
                number: "+44 20 7946 0018".to_owned(),
                label: NumberLabel::Mobile,
            }],
            emails: vec!["ada@example.org".to_owned()],
            organization: Some("Analytical Engines".to_owned()),
            photo_key: None,
        }
    }

    #[test]
    fn contacts_match_by_name_company_number_and_email() {
        let contact = ada();
        for query in ["", "lovel", "ENGINES", "7946", "ada@ex"] {
            assert!(matches_contact(&contact, query), "{query}");
        }
        for query in ["babbage", "79", "0019"] {
            assert!(!matches_contact(&contact, query), "{query}");
        }
    }
}
