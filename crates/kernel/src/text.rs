//! Clean-up and checks shared by all short text inputs.

use crate::{Error, Result};

const MAX_LENGTH: usize = 255;

pub fn required(field: &str, value: String) -> Result<String> {
    optional(field, Some(value))?.ok_or_else(|| Error::invalid(format!("{field} : obligatoire")))
}

/// Trims the value; an empty one counts as absent.
pub fn optional(field: &str, value: Option<String>) -> Result<Option<String>> {
    let Some(value) = value else { return Ok(None) };
    let value = value.trim();
    if value.chars().count() > MAX_LENGTH {
        return Err(Error::invalid(format!(
            "{field} : {MAX_LENGTH} caractères maximum"
        )));
    }
    if value.chars().any(char::is_control) {
        return Err(Error::invalid(format!("{field} : caractère interdit")));
    }
    Ok((!value.is_empty()).then(|| value.to_owned()))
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
        Err(Error::invalid("email : adresse invalide"))
    }
}
