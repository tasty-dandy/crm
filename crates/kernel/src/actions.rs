//! What people can do with something: the buttons and the menus of the screens.
//! Each action is told once, here on the server. The screens draw it and the API
//! gives it, with the same name and the same reason when it is not possible.

use serde::Serialize;
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::Error;
use crate::culture::Names;

/// An action on something, for whoever asks.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export)]
pub struct Action<K> {
    /// Never changes: programs name it.
    pub key: K,
    pub names: Names,
    /// Why it cannot be done now, as in a refusal. `None` if it can.
    #[ts(type = "{ reason: string } | null")]
    pub off: Option<Map<String, Value>>,
}

impl<K> Action<K> {
    /// `off`: what would refuse it.
    pub fn new(key: K, names: Names, off: Option<&Error>) -> Self {
        Self {
            key,
            names,
            off: off.map(|error| error.reason().cloned().unwrap_or_default()),
        }
    }
}
