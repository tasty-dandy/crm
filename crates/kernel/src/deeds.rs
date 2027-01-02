//! What someone can do from a list of records, or from the page of one: its buttons. Each
//! one is told once, here on the server. The screens draw it ([`crate::actions`]), and the
//! programs that work for someone call it, with the same rights and the same refusals.
//!
//! What works with any type of record is told by whoever knows all of them. A module only
//! tells what is its own: see [`crate::Module::deeds`].

use std::fmt;

use serde::{Serialize, Serializer};
use serde_json::{Map, Value};
use ts_rs::TS;
use uuid::Uuid;

use crate::culture::Labels;
use crate::fields::Field;
use crate::records::{RecordType, Values};
use crate::{Error, Permission, Reason, Result, TenantTx, environments, merging, views};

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
    /// Nothing can be done with it any more: it was merged into another one, or its module
    /// says so ([`crate::Module::is_closed`]).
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

/// A button of a screen. It is there for everyone: without the right, it says so.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct ScreenAction {
    key: String,
    names: Labels,
    /// Why it cannot be done now, as in a refusal. `None` if it can.
    #[ts(type = "{ reason: string } | null")]
    off: Option<Map<String, Value>>,
}

impl From<&Deed> for ScreenAction {
    fn from(deed: &Deed) -> Self {
        Self {
            key: deed.key.clone(),
            names: deed.names.clone(),
            off: deed.off.as_ref().map(Error::told),
        }
    }
}

/// As the screens read it: `#[ts(as = "ScreenAction")]` where it is told.
impl Serialize for Deed {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        ScreenAction::from(self).serialize(serializer)
    }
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
    /// What was told is only true for this version of what it changes, the record most
    /// often: nothing is done once it has another.
    pub version: Option<String>,
}

/// The record that a deed leads to.
#[derive(Clone, PartialEq, Eq)]
pub struct Done {
    pub object: String,
    pub id: Uuid,
    /// The whole value that was asked for, if that is what the deed gives. It is told once,
    /// and kept nowhere.
    pub shown: Option<String>,
}

impl Done {
    pub fn new(object: impl Into<String>, id: Uuid) -> Self {
        Self {
            object: object.into(),
            id,
            shown: None,
        }
    }
}

/// Without the value: it never goes to the logs.
impl fmt::Debug for Done {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { object, id, .. } = self;
        f.debug_struct("Done")
            .field("object", object)
            .field("id", id)
            .finish_non_exhaustive()
    }
}

impl Deed {
    /// One that the person may do, which waits as long as nobody changes any record.
    pub fn new(key: impl Into<String>, names: impl Into<Labels>, pause: Option<&Reason>) -> Self {
        Self {
            key: key.into(),
            names: names.into(),
            is_allowed: true,
            off: pause.cloned().map(Error::conflict),
        }
    }
}

impl Place {
    /// Not found for a record that the person does not see.
    pub async fn of(tx: &mut TenantTx, object: &str, id: Option<Uuid>) -> Result<Self> {
        let record = views::record(tx, object).await?;
        tx.context().require(record.table.read)?;
        let on = match id {
            Some(id) => {
                let sheet = views::sheet(tx, object, id).await?;
                let mut closed = merging::merged(tx, id).await?.is_some();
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
        let deed = Deed::new(key, names, self.pause.as_ref());
        Deed {
            is_allowed: refused.is_none(),
            off: deed.off.or(refused),
            ..deed
        }
    }
}

/// Why nobody can change a record for now. `None` the rest of the time.
pub async fn pause(tx: &mut TenantTx) -> Result<Option<Reason>> {
    environments::pause(tx).await
}

/// Those that the modules add to what any record has.
pub async fn of_modules(tx: &mut TenantTx, place: &Place) -> Result<Vec<Deed>> {
    let mut all = Vec::new();
    for module in tx.settings().modules() {
        all.extend(module.deeds(tx, place).await?);
    }
    Ok(all)
}

/// Nobody else changes what the modules have on this record until the end of the
/// transaction. Before holding the record itself, as they do.
pub async fn hold(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    for module in tx.settings().modules() {
        module.hold(tx, id).await?;
    }
    Ok(())
}

/// Why one that is not there any more is gone, if a module can tell.
pub async fn gone(tx: &mut TenantTx, place: &Place, key: &str) -> Result<Option<Error>> {
    for module in tx.settings().modules() {
        if let Some(error) = module.deed_gone(tx, place, key).await? {
            return Ok(Some(error));
        }
    }
    Ok(None)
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
