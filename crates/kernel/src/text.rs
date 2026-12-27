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
