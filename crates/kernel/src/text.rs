//! Clean-up and checks shared by all short text inputs.

use crate::{Error, Reason, Result};

/// Of a short text.
pub const MAX_LENGTH: usize = 255;

pub fn required(field: &str, value: String) -> Result<String> {
    optional(field, Some(value))?.ok_or_else(|| Error::invalid(Reason::Required).on(field))
}

/// Trims the value; an empty one counts as absent.
pub fn optional(field: &str, value: Option<String>) -> Result<Option<String>> {
    let Some(value) = value else { return Ok(None) };
    let value = value.trim();
    if value.chars().count() > MAX_LENGTH {
        return Err(Error::invalid(Reason::TooLong { max: MAX_LENGTH }).on(field));
    }
    if value.chars().any(char::is_control) {
        return Err(Error::invalid(Reason::ForbiddenCharacter).on(field));
    }
    Ok((!value.is_empty()).then(|| value.to_owned()))
}

/// A key made from a name: « Boutique Paris » gives `boutique-paris`. None if no letter of
/// it can be in a key. `joint` is ASCII.
pub fn key_of(name: &str, joint: char, max: usize) -> Option<String> {
    let mut key = String::new();
    for letter in name.to_lowercase().chars() {
        let plain = match letter {
            'a'..='z' | '0'..='9' => {
                key.push(letter);
                continue;
            }
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => "a",
            'ç' => "c",
            'è' | 'é' | 'ê' | 'ë' => "e",
            'ì' | 'í' | 'î' | 'ï' => "i",
            'ñ' => "n",
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => "o",
            'ù' | 'ú' | 'û' | 'ü' => "u",
            'ý' | 'ÿ' => "y",
            'œ' => "oe",
            'æ' => "ae",
            'ß' => "ss",
            _ => {
                if !key.is_empty() && !key.ends_with(joint) {
                    key.push(joint);
                }
                continue;
            }
        };
        key.push_str(plain);
    }
    let cut: String = key.trim_matches(joint).chars().take(max).collect();
    Some(cut.trim_matches(joint).to_owned()).filter(|key| !key.is_empty())
}

/// An e-mail address, in lowercase.
pub fn normalized_email(email: &str) -> Result<String> {
    let email = email.trim().to_lowercase();
    let well_formed = email.len() <= 254
        && !email.chars().any(|c| c.is_whitespace() || c.is_control())
        && matches!(email.split_once('@'), Some((name, domain))
            if !name.is_empty() && !domain.is_empty() && !domain.contains('@'));
    if well_formed {
        Ok(email)
    } else {
        Err(Error::invalid(Reason::InvalidEmail).on("email"))
    }
}
