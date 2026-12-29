/// How many trailing digits two numbers must share to be the same line, so
/// `+44 7700 900123` and `07700900123` are one caller.
const LINE_TAIL: usize = 9;

/// The characters a phone line accepts: digits, a leading `+`, `*`, `#`, and
/// `,`/`;` for pauses and waits.
#[must_use]
pub fn dialable(input: &str) -> String {
    let mut number = String::with_capacity(input.len());
    for character in input.chars() {
        let keeps = match character {
            '+' => number.is_empty(),
            '0'..='9' | '*' | '#' | ',' | ';' => true,
            _ => false,
        };
        if keeps {
            number.push(character);
        }
    }
    number
}

#[must_use]
pub fn digits(number: &str) -> String {
    number.chars().filter(char::is_ascii_digit).collect()
}

/// Whether two numbers reach the same line. Two withheld numbers are the
/// same line; a withheld one is no other.
#[must_use]
pub fn same_line(left: &str, right: &str) -> bool {
    fn tail(number: &str) -> impl Iterator<Item = u8> + '_ {
        number
            .bytes()
            .rev()
            .filter(u8::is_ascii_digit)
            .take(LINE_TAIL)
    }
    tail(left).eq(tail(right))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialable_keeps_what_a_line_accepts() {
        assert_eq!(dialable("+1 (555) 010-0100"), "+15550100100");
        assert_eq!(dialable("12+34"), "1234");
        assert_eq!(dialable("*31#,1;2"), "*31#,1;2");
        assert_eq!(dialable("call me"), "");
    }

    #[test]
    fn short_codes_include_leading_zeroes_and_require_the_whole_number() {
        assert!(same_line("12 34", "1-234"));
        assert!(!same_line("01234", "1234"));
        assert!(!same_line("1 234", "+1 555 000 1234"));
        assert!(same_line("+44 (7700) 900 123", "0 7700 900 123"));
        assert!(!same_line("withheld", "0"));
    }

    #[test]
    fn lines_match_on_their_trailing_digits() {
        assert!(same_line("+44 7700 900123", "07700900123"));
        assert!(!same_line("07700900123", "07700900124"));
        assert!(same_line("", ""));
        assert!(!same_line("", "123"));
    }
}
