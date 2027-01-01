//! What someone can do from a list of records, or from the page of one: its buttons. Each
//! one is told once, here on the server. The screens draw it ([`crate::actions`]), and the
//! programs that work for someone call it, with the same rights and the same refusals.
//!
//! What works with any type of record is told by whoever knows all of them. A module only
//! tells what is its own: see [`crate::Module::deeds`].

use serde_json::{Map, Value};
use uuid::Uuid;

use crate::culture::Labels;
use crate::fields::Field;
use crate::records::{RecordType, Values};
use crate::{Error, Permission, Reason, Result, TenantTx, environments, views};

/// Where someone is: on the list of some records, or on the page of one that they see.
#[derive(Clone, Debug)]
pub struct Place {
    pub record: RecordType,
    pub on: Option<Standing>,
    /// Nobody changes any record for now.
    pub pause: Option<Reason>,
}

/// A record as it is now.
#[derive(Clone, Copy, Debug)]
pub struct Standing {
    pub id: Uuid,
    pub version: i32,
    pub archived: bool,
    /// Nothing can be done with it any more: see [`crate::Module::is_closed`].
    pub closed: bool,
}

/// Something to do there.
#[derive(Debug)]
pub struct Deed {
    /// Never changes: programs name it.
    pub key: String,
    pub names: Labels,
    /// The person has the right to do it. The screens show it to the others too, to tell
    /// them whom to ask.
    pub is_allowed: bool,
    /// What would refuse it now.
    pub off: Option<Error>,
}

/// What a deed needs, once it is chosen.
#[derive(Debug, Default)]
pub struct Asks {
    pub fields: Vec<Field>,
    /// Those that nobody is asked for yet, unless a preset fills them.
    pub later: Vec<Field>,
    /// What each field has until the person says something else, by key. One that is not
    /// there is empty.
    pub start: Map<String, Value>,
    /// The table, as named in the schemas, whose presets can fill the fields.
    pub target: Option<&'static str>,
    /// What the screen asks before doing it.
    pub confirmation: Option<Labels>,
    /// What was told is only true for this version of the record: nothing is done once it
    /// has another.
    pub version: Option<i32>,
}

/// The record that a deed leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Done {
    pub object: String,
    pub id: Uuid,
}

impl Place {
    /// Not found for a record that the person does not see.
    pub async fn of(tx: &mut TenantTx, object: &str, id: Option<Uuid>) -> Result<Self> {
        let record = views::record(tx, object).await?;
        tx.context().require(record.table.read)?;
        let on = match id {
            Some(id) => {
                let sheet = views::sheet(tx, object, id).await?;
                let mut closed = false;
                for module in tx.settings().modules() {
                    closed |= module.is_closed(tx, object, id).await?;
                }
                Some(Standing {
                    id,
                    version: sheet.version,
                    archived: sheet.archived_at.is_some(),
                    closed,
                })
            }
            None => None,
        };
        Ok(Self {
            record,
            on,
            pause: environments::pause(tx).await?,
        })
    }

    pub fn object(&self) -> &'static str {
        self.record.object.name
    }

    /// The record of this page, unless it is archived: then it can only be restored, if it
    /// can.
    pub fn open(&self) -> Option<Uuid> {
        self.on
            .filter(|one| !one.archived && !one.closed)
            .map(|one| one.id)
    }

    /// One that changes a record: it waits with the others, and needs this permission.
    pub fn deed(
        &self,
        tx: &TenantTx,
        key: impl Into<String>,
        names: impl Into<Labels>,
        needs: Permission,
    ) -> Deed {
        let refused = tx.context().require(needs).err();
        Deed {
            key: key.into(),
            names: names.into(),
            is_allowed: refused.is_none(),
            off: self.pause.clone().map(Error::conflict).or(refused),
        }
    }
}

/// Those that the modules add to what any record has.
pub async fn of_modules(tx: &mut TenantTx, place: &Place) -> Result<Vec<Deed>> {
    let mut all = Vec::new();
    for module in tx.settings().modules() {
        all.extend(module.deeds(tx, place).await?);
    }
    Ok(all)
}

/// What one of them needs, if a module knows it. `given`: what the person has said so far,
/// which others can depend on.
pub async fn asks(
    tx: &mut TenantTx,
    place: &Place,
    key: &str,
    given: &Values,
) -> Result<Option<Asks>> {
    for module in tx.settings().modules() {
        if let Some(asks) = module.deed_asks(tx, place, key, given).await? {
            return Ok(Some(asks));
        }
    }
    Ok(None)
}

/// Does it, if a module does. Whoever calls this checked that it can be done, and that the values suit its
/// fields, and undoes the transaction if it fails.
pub async fn act(
    tx: &mut TenantTx,
    place: &Place,
    key: &str,
    values: &Values,
) -> Result<Option<Done>> {
    for module in tx.settings().modules() {
        if let Some(done) = module.act(tx, place, key, values).await? {
            return Ok(Some(done));
        }
    }
    Ok(None)
}
