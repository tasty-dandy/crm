use crm_kernel::events::MessagesTouched;
use crm_kernel::uses::Usage;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::retention::Above;

/// Why this module refuses something, besides [`crm_kernel::Reason`],
/// [`crm_openapi::Reason`] and [`crm_kernel::services::ServiceFailure`].
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "WebhookReason")]
pub enum Reason {
    WebhookNameTaken,
    /// Someone deleted it since.
    UnknownContract,
    /// The contract has none of this name.
    UnknownMethod {
        name: String,
    },
    /// The expression of the identifier of a method is badly written. `detail`: in the
    /// words of the engine, in French.
    IdentifierScript {
        method: String,
        line: Option<usize>,
        column: Option<usize>,
        detail: Option<String>,
    },
    /// It reads the time, draws at random, or reads what each message has of its own: the
    /// same data would never have the same identifier.
    IdentifierChanges {
        method: String,
    },
    /// The contract does not have this model, or this property of it.
    UnknownModel,
    /// The address changed: the contract is to be read first.
    ContractNotRead,
    /// Of a file already put in « Contrats entrants ».
    ContractNameTaken,
    /// It is not deleted: those services have it.
    ContractUsed {
        used_by: Vec<Usage>,
    },
    /// It is not deleted: those rely on it.
    WebhookServiceUsed {
        used_by: Vec<Usage>,
    },
    /// The same for one of its methods, that stays exposed.
    WebhookMethodUsed {
        method: String,
        used_by: Vec<Usage>,
    },
    /// Someone else saved it since it was read.
    WebhookServiceChanged,
    /// A service takes no more versions of its contract at once.
    WebhookVersionsFull {
        max: usize,
    },
    /// The only version of a service is not removed: the service is deleted instead.
    WebhookLastVersion,
    /// The contract says the same as the version that is there: nothing to add.
    WebhookSameContract,
    /// The transactions of these methods do not tell who sends a message, and two services
    /// would write on the same records: whoever asks says whether it is added.
    WebhookSenderMissing {
        methods: Vec<String>,
    },
    /// The key of a sender has small letters, figures and dashes between them.
    SenderFormat {
        max: usize,
    },
    /// Another service has this key, or had it: it is never given again.
    SenderTaken,
    /// For how many days the messages can be kept.
    RetentionDays {
        min: i32,
        max: i32,
    },
    /// The tenant does not let its services keep their messages so long.
    RetentionTooLong {
        max: i32,
    },
    /// The same, for settings that come from elsewhere.
    RetentionTooLongFor {
        service: String,
        max: i32,
    },
    /// Messages already received are concerned: whoever asks says again that they want it.
    RetentionConfirm {
        messages: MessagesTouched,
    },
    /// Those services keep their messages longer: they are brought to the maximum once
    /// whoever asks says so again. `messages`: nothing in a copy.
    RetentionAbove {
        services: Vec<Above>,
        messages: Option<MessagesTouched>,
    },
    /// Not the name of an HTTP header.
    HeaderFormat,
    /// Anyone could guess such a secret.
    SecretTooShort {
        min: usize,
    },
}

/// Why a message was refused, for the administrators only. Whoever sends it is told much
/// less.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "WebhookRefusal")]
pub enum Refusal {
    /// The signature or the key is wrong, or is not there.
    Proof,
    /// The time that is signed is too far from now.
    Time,
    /// Nobody gave a secret to this environment, or it was for another way.
    NoSecret,
    /// Not an object in JSON, or too deep.
    Unreadable,
    TooLarge,
    /// The contract has this method, that nobody exposed.
    NotExposed,
    /// Too many in the same minute.
    TooMany,
}

impl Refusal {
    pub fn key(self) -> &'static str {
        match self {
            Self::Proof => "proof",
            Self::Time => "time",
            Self::NoSecret => "no_secret",
            Self::Unreadable => "unreadable",
            Self::TooLarge => "too_large",
            Self::NotExposed => "not_exposed",
            Self::TooMany => "too_many",
        }
    }
}
