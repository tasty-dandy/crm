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

/// Puts what each word between braces stands for, such as `{company}`, in its place. Once: it
/// is not read again. A word that stands for nothing stays as it is.
pub fn fill<'a>(text: &str, value: impl Fn(&str) -> Option<&'a str>) -> String {
    let mut filled = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        filled.push_str(&rest[..start]);
        rest = &rest[start + 1..];
        let found = rest
            .split_once('}')
            .and_then(|(name, left)| Some((value(name)?, left)));
        match found {
            Some((value, left)) => {
                filled.push_str(value);
                rest = left;
            }
            None => filled.push('{'),
        }
    }
    filled + rest
}

/// A text of several lines, from a browser: its ends are trimmed, and it is not empty.
pub fn paragraphs(field: &str, text: &str, max: usize) -> Result<String> {
    let text = text.replace("\r\n", "\n").trim().to_owned();
    let refused = if text.is_empty() {
        Some(Reason::Required)
    } else if text.chars().count() > max {
        Some(Reason::TooLong { max })
    } else if text.chars().any(|c| c.is_control() && c != '\n') {
        Some(Reason::ForbiddenCharacter)
    } else {
        None
    };
    match refused {
        Some(reason) => Err(Error::invalid(reason).on(field)),
        None => Ok(text),
    }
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
