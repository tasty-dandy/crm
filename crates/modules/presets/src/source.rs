//! Where a preset can copy a value from. It is read when a form opens, and not
//! when the preset is saved: the forms follow what the source has become.

use crm_kernel::{Result, TenantTx, auth};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::fillable::Kind;

/// Never renamed once delivered: the presets keep it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "PresetSource")]
pub enum Source {
    /// The country of reference of the tenant.
    #[serde(rename = "company.country")]
    CompanyCountry,
    #[serde(rename = "company.name")]
    CompanyName,
}

impl Source {
    /// The fields that can have its value.
    pub fn kind(self) -> Kind {
        match self {
            Self::CompanyCountry => Kind::Country,
            Self::CompanyName => Kind::Text,
        }
    }
}

/// What the sources have now.
pub struct Sources(auth::Identity);

impl Sources {
    pub async fn read(tx: &mut TenantTx) -> Result<Self> {
        Ok(Self(auth::identity(tx).await?))
    }

    pub fn get(&self, source: Source) -> Value {
        match source {
            Source::CompanyCountry => self.0.country.as_str().into(),
            Source::CompanyName => self.0.name.as_str().into(),
        }
    }
}
