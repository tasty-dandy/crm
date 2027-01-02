//! What a program does with the public forms: the same as on their page.

use crm_kernel::culture::Names;
use serde::Serialize;
use ts_rs::TS;

use crate::words;

/// What can be done with a form: the buttons of its screen, and what a program is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FormDeed {
    Add,
    Change,
    Delete,
    Open,
    Close,
    /// Where it can be shown.
    Sites,
}

impl FormDeed {
    pub const fn names(self) -> Names {
        match self {
            Self::Add => words::ADD,
            Self::Change => words::CHANGE,
            Self::Delete => words::DELETE,
            Self::Open => words::OPEN,
            Self::Close => words::CLOSE,
            Self::Sites => words::SITES,
        }
    }
}
