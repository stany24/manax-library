//! The rule for a new password and its generator, one for server and client.
//!
//! A password has `min_length` characters or more, a lowercase letter, an uppercase letter, and a digit or a
//! special character. The generator makes [`GENERATED_LENGTH`] characters, or `min_length` when longer.

use crate::dto::limits::PasswordRulesDto;

/// The special characters of the rule and of the generator.
pub const SPECIAL_CHARACTERS: &str = r#"!@#$%^&*()_+-=[]{};':"\|,.<>/?"#;

/// Length of a generated password, longer when the rules ask for more.
pub const GENERATED_LENGTH: usize = 14;

const LOWER: &str = "abcdefghijklmnopqrstuvwxyz";
const UPPER: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &str = "0123456789";

/// Which parts of the rule a password meets, for a form that tells what is missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasswordCheck {
    /// `rules.min_length` characters or more.
    pub long_enough: bool,
    pub lowercase: bool,
    pub uppercase: bool,
    /// A digit or one of [`SPECIAL_CHARACTERS`].
    pub digit_or_special: bool,
}

impl PasswordCheck {
    /// Whether every part is met, which is what [`is_valid`] says.
    pub fn passes(&self) -> bool {
        self.long_enough && self.lowercase && self.uppercase && self.digit_or_special
    }
}

/// The parts of the rule `password` meets.
pub fn check(password: &str, rules: &PasswordRulesDto) -> PasswordCheck {
    PasswordCheck {
        long_enough: password.chars().count() >= rules.min_length as usize,
        lowercase: password.chars().any(|c| c.is_ascii_lowercase()),
        uppercase: password.chars().any(|c| c.is_ascii_uppercase()),
        digit_or_special: password
            .chars()
            .any(|c| c.is_ascii_digit() || SPECIAL_CHARACTERS.contains(c)),
    }
}

/// The rule for a new password: `rules.min_length` characters or more, a lowercase and an uppercase letter,
/// and a digit or a special character.
pub fn is_valid(password: &str, rules: &PasswordRulesDto) -> bool {
    check(password, rules).passes()
}

/// A random password that passes [`is_valid`]: [`GENERATED_LENGTH`] characters or `rules.min_length` when
/// longer, at least one lowercase letter, one uppercase letter, one digit and one special character.
pub fn generate(rules: &PasswordRulesDto) -> String {
    let length = GENERATED_LENGTH.max(rules.min_length as usize);
    let sets: [Vec<char>; 4] = [LOWER, UPPER, DIGITS, SPECIAL_CHARACTERS].map(|set| set.chars().collect());
    let all: Vec<char> = sets.concat();

    let mut password: Vec<char> = sets.iter().map(|set| set[random_below(set.len())]).collect();
    while password.len() < length {
        password.push(all[random_below(all.len())]);
    }
    // Fisher-Yates, so the required characters are not always first.
    for i in (1..password.len()).rev() {
        password.swap(i, random_below(i + 1));
    }
    password.into_iter().collect()
}

/// Uniform in `0..bound`, by rejection.
fn random_below(bound: usize) -> usize {
    let bound = bound as u32;
    let zone = u32::MAX - u32::MAX % bound;
    loop {
        let mut bytes = [0u8; 4];
        getrandom::fill(&mut bytes).expect("no random source");
        let value = u32::from_le_bytes(bytes);
        if value < zone {
            return (value % bound) as usize;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(min_length: u32) -> PasswordRulesDto {
        PasswordRulesDto { min_length }
    }

    #[test]
    fn checks_the_rule() {
        let table = [
            ("Correct-horse-battery", true),
            ("Correcthorsebattery7", true),
            ("Abcdefghijklm\\", true),
            ("Abcdefghijkl'|", true),
            ("", false),
            ("Short-pass-1", false),
            ("no-uppercase-here-1", false),
            ("NO-LOWERCASE-HERE-1", false),
            ("NoDigitNorSpecialHere", false),
            ("!@#$%^&*()_+-=[]{};':", false),
            ("12345678901234567890", false),
            ("Éàçüöäèéêëîïôûùÿ-1-É", false),
            ("Correct-horse-é-1", true),
        ];
        for (password, valid) in table {
            assert_eq!(is_valid(password, &rules(14)), valid, "{password}");
        }
    }

    #[test]
    fn tells_the_missing_parts() {
        let rules = rules(14);
        let letters = check("abcdefghijklmnop", &rules);
        assert!(letters.long_enough && letters.lowercase);
        assert!(!letters.uppercase && !letters.digit_or_special && !letters.passes());
        let short = check("Short-1", &rules);
        assert!(!short.long_enough && short.lowercase && short.uppercase && short.digit_or_special);
        assert!(!check("", &rules).long_enough);
        assert!(!check("", &rules).passes());
        assert!(check("Correct-horse-battery", &rules).passes());
    }

    #[test]
    fn counts_characters_not_bytes() {
        assert!(is_valid("Aa1éééééééééééé", &rules(15)));
        assert!(!is_valid("Aa1éééééééééééé", &rules(16)));
    }

    #[test]
    fn generated_passwords_pass_and_hold_every_class() {
        for min_length in [14, 30] {
            let rules = rules(min_length);
            for _ in 0..1000 {
                let password = generate(&rules);
                assert!(is_valid(&password, &rules), "{password}");
                assert_eq!(password.chars().count(), GENERATED_LENGTH.max(min_length as usize));
                assert!(password.chars().any(|c| c.is_ascii_lowercase()), "{password}");
                assert!(password.chars().any(|c| c.is_ascii_uppercase()), "{password}");
                assert!(password.chars().any(|c| c.is_ascii_digit()), "{password}");
                assert!(password.chars().any(|c| SPECIAL_CHARACTERS.contains(c)), "{password}");
            }
        }
    }

    #[test]
    fn generated_passwords_differ() {
        assert_ne!(generate(&rules(14)), generate(&rules(14)));
    }
}
