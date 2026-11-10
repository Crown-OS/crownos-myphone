//! `tel:` (RFC 3966) and `callto:` links, as a browser hands them over.

use crate::{error::UriError, util::phone_number::dialable};

/// Links longer than this are refused rather than parsed.
pub const MAX_URI_BYTES: usize = 2048;
const SCHEMES: [&str; 2] = ["tel:", "callto:"];

/// The number a `tel:` or `callto:` link dials: visual separators dropped,
/// parameters such as `;phone-context=` and `;ext=` left out, percent-escapes
/// decoded.
pub fn number_from_uri(uri: &str) -> Result<String, UriError> {
    if uri.len() > MAX_URI_BYTES {
        return Err(UriError::TooLong { max: MAX_URI_BYTES });
    }
    let rest = SCHEMES
        .iter()
        .find_map(|scheme| strip_prefix_ignore_case(uri.trim(), scheme))
        .ok_or_else(|| UriError::UnsupportedScheme(uri.to_owned()))?;
    let rest = rest.trim_start_matches('/');
    let subscriber = rest.split([';', '?']).next().unwrap_or_default();
    let number = dialable(&percent_decode(subscriber));
    if number.is_empty() {
        return Err(UriError::NoNumber);
    }
    Ok(number)
}

fn strip_prefix_ignore_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| text.get(prefix.len()..))
        .flatten()
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        let escaped = (byte == b'%')
            .then(|| bytes.get(index + 1..index + 3))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(value) => {
                decoded.push(value);
                index += 3;
            }
            None => {
                decoded.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_numbers_lose_their_separators_and_parameters() {
        assert_eq!(
            number_from_uri("tel:+1-555-0100;ext=12"),
            Ok("+15550100".to_owned())
        );
        assert_eq!(
            number_from_uri("tel:(020) 7946.0018"),
            Ok("02079460018".to_owned())
        );
        assert_eq!(
            number_from_uri("TEL:7042;phone-context=example.com"),
            Ok("7042".to_owned())
        );
    }

    #[test]
    fn callto_and_escapes_are_understood() {
        assert_eq!(
            number_from_uri("callto://+44%2020%207946"),
            Ok("+44207946".to_owned())
        );
        assert_eq!(number_from_uri("tel:*31%23"), Ok("*31#".to_owned()));
    }

    #[test]
    fn other_links_are_refused() {
        assert!(matches!(
            number_from_uri("sms:+15550100"),
            Err(UriError::UnsupportedScheme(_))
        ));
        assert_eq!(number_from_uri("tel:;ext=1"), Err(UriError::NoNumber));
        let long = format!("tel:{}", "1".repeat(MAX_URI_BYTES));
        assert!(matches!(
            number_from_uri(&long),
            Err(UriError::TooLong { .. })
        ));
    }
}
