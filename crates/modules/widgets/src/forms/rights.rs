//! What a form may ask for, besides drawing what it is given. The screen does it, not
//! the form, once the server said yes.

use crm_guards::Catalogue;
use crm_kernel::culture::Names;
use crm_kernel::{CodeRight, Context, Error, Result, TenantTx};
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "FormRight")]
pub enum Right {
    /// Opens the page of a record that it shows.
    Open,
    /// Opens the screen that adds a record: the person fills it in and saves it.
    Create,
    /// Reads where the device is. The browser asks the person too.
    Position,
}

/// All of them, in the order shown to people.
pub const ALL: [Right; 3] = [Right::Open, Right::Create, Right::Position];

impl Right {
    /// As it is kept.
    pub fn told(self) -> CodeRight {
        match self {
            Self::Open => CodeRight {
                key: "open".to_owned(),
                names: Names::new(
                    "Ouvrir une fiche",
                    "Open a record",
                    "Abrir una ficha",
                    "Einen Eintrag öffnen",
                    "Aprire una scheda",
                )
                .into(),
            },
            Self::Create => CodeRight {
                key: "create".to_owned(),
                names: Names::new(
                    "Créer une fiche",
                    "Create a record",
                    "Crear una ficha",
                    "Einen Eintrag erstellen",
                    "Creare una scheda",
                )
                .into(),
            },
            Self::Position => CodeRight {
                key: "position".to_owned(),
                names: Names::new(
                    "Lire la position de l'appareil",
                    "Read the location of the device",
                    "Leer la ubicación del dispositivo",
                    "Den Standort des Geräts lesen",
                    "Leggere la posizione del dispositivo",
                )
                .into(),
            },
        }
    }

    pub fn of(key: &str) -> Option<Self> {
        ALL.into_iter().find(|right| right.told().key == key)
    }
}

/// In front of the full name of a service that a form may have called, among its
/// rights.
pub const SERVICE: &str = "service:";

/// The service of a right, if it is for one.
pub fn service_of(right: &str) -> Option<&str> {
    right.strip_prefix(SERVICE)
}

/// What a form gives a service, by the keys of its inputs.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "FormCall")]
pub struct Call {
    pub service: String,
    #[ts(type = "Record<string, unknown>")]
    pub inputs: crm_services::Inputs,
}

/// What a form asks for, on behalf of whoever looks at it.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "FormAction")]
pub struct Action {
    pub action: Right,
    /// Type of the records of its widget.
    pub object: String,
    /// The one to open.
    #[ts(optional)]
    pub record: Option<Uuid>,
}

/// Refuses what the form may not do, then what the person may not.
pub async fn check(
    tx: &mut TenantTx,
    ctx: &Context,
    rights: &[Right],
    asked: &Action,
) -> Result<()> {
    let Action {
        action,
        object,
        record,
    } = asked;
    if !rights.contains(action) {
        let action = action.told().names;
        return Err(Error::forbidden(Reason::ActionRefused { action }));
    }
    let catalogue = Catalogue::load(tx).await?;
    let on_object = |reason| Error::invalid(reason).on("object");
    match action {
        Right::Position => Ok(()),
        Right::Create => {
            let known = catalogue.record(object).map_err(on_object)?;
            ctx.require(known.write.ok_or(Error::NotFound)?)
        }
        Right::Open => {
            let known = catalogue.record(object).map_err(on_object)?;
            ctx.require(crm_guards::read(known))?;
            let table = known.object.table;
            let seen = catalogue.seen(table, "t").unwrap_or("true".to_owned());
            let sql = format!("SELECT EXISTS (SELECT FROM {table} t WHERE t.id = $1 AND {seen})");
            let seen: bool = sqlx::query_scalar(AssertSqlSafe(sql))
                .bind(record)
                .fetch_one(tx.conn())
                .await?;
            if seen { Ok(()) } else { Err(Error::NotFound) }
        }
    }
}
