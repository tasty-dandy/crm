use crm_kernel::culture::Labels;
use serde::Serialize;
use ts_rs::TS;

/// Why this module refuses something, besides [`crm_kernel::Reason`].
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export, rename = "FeedReason")]
pub enum Reason {
    /// Nothing that can be exposed has this name.
    UnknownExposedObject,
    UnknownExposedColumn {
        name: String,
    },
    /// In [a-z0-9_], from a letter, and never two underscores together.
    ViewKeyFormat,
    /// By a type of record or another view.
    ViewKeyTaken {
        key: String,
    },
    /// Another view has this name.
    ReportViewExists {
        name: String,
    },
    /// Letters, digits, "-", "_" and "." only: "myorg-myaccount".
    SnowflakeAccountFormat,
    /// Letters, digits and "_", from a letter.
    SnowflakeNameFormat,
    /// No account of Snowflake was given.
    SnowflakeNotLinked,
    /// Nothing is sent before a try went well.
    SnowflakeNotTried,
    /// Its guard has « est moi »: what comes out would depend on the owner of the key.
    ViewGuardAboutMe,
    /// A view uses a guard that is not there.
    ViewGuardMissing {
        name: Labels,
    },
}
