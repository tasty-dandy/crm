//! What a program does in « Modules », for whoever builds them: the same as the grids of the
//! screen, with what they ask ([`crate::parameters`]), and the same refusals. Whatever is not
//! given stays as it is.

use serde_json::{Map, Value};
use uuid::Uuid;

use crate::culture::Labels;
use crate::deeds::Deed;
use crate::elements::Element;
use crate::fields::Field;
use crate::parameters::{Parameter, ParameterGroup};
use crate::services::Caller;
use crate::views::Table;
use crate::{Context, Db, Error, Result, TenantTx};

/// What something is done to.
#[derive(Debug)]
pub enum Site {
    /// « Modules » itself: what makes a new one.
    Modules,
    /// A module of the tenant, or one of the program.
    Module { id: Uuid, key: String },
    /// Something that a module is made of.
    Element(Element),
}

/// What is asked for.
#[derive(Debug, Default)]
pub struct Form {
    pub parameters: Vec<Parameter>,
    /// What a record has, as an action on one asks for it. They come after the parameters.
    pub fields: Vec<Field>,
    /// Those of the parameters, in the order shown.
    pub groups: Vec<ParameterGroup>,
    /// What each parameter has until the program says something else, by key. One that is not
    /// there is empty.
    pub start: Map<String, Value>,
    /// Nothing is done: it leads to the records of this type.
    pub records: Option<String>,
    /// What was told is only true for this version of what it changes.
    pub version: Option<String>,
    /// Something comes before, with no transaction open: see [`Ahead`].
    pub ahead: bool,
}

/// What an action does before, with no transaction open: to ask an outside site, or to run
/// scripts.
#[derive(Clone, Copy)]
pub struct Ahead<'a> {
    pub db: &'a Db,
    pub ctx: &'a Context,
    pub caller: &'a Caller,
    pub site: &'a Site,
    pub key: &'a str,
    /// As [`build`] will have them.
    pub values: &'a Map<String, Value>,
}

/// What came of it.
#[derive(Debug)]
pub enum Came {
    /// What is then given to [`build`], with the values. The same is checked again before.
    Ready(Map<String, Value>),
    /// That was all: nothing is changed.
    Over(Built),
}

pub async fn deeds(tx: &mut TenantTx, site: &Site) -> Result<Vec<Deed>> {
    let mut all = Vec::new();
    for module in tx.settings().modules() {
        all.extend(module.build_deeds(tx, site).await?);
    }
    Ok(all)
}

/// `given`: what the program has said so far, which the rest can depend on. Empty for what
/// nobody knows.
pub async fn form(
    tx: &mut TenantTx,
    site: &Site,
    key: &str,
    given: &Map<String, Value>,
) -> Result<Form> {
    for module in tx.settings().modules() {
        if let Some(form) = module.build_form(tx, site, key, given).await? {
            return Ok(form);
        }
    }
    Ok(Form::default())
}

/// What the screen asks before, or what refuses it. To call in a transaction that is then
/// undone: it may have been tried.
pub async fn confirmation(tx: &mut TenantTx, site: &Site, key: &str) -> Result<Option<Labels>> {
    for module in tx.settings().modules() {
        if let Some(asked) = module.build_confirmation(tx, site, key).await? {
            return Ok(Some(asked));
        }
    }
    Ok(None)
}

/// Does it, and returns the id of what was made, changed or taken away. `values`: one for each parameter
/// that can be given, of its kind. Whoever calls this undoes the transaction if it fails.
pub async fn build(
    tx: &mut TenantTx,
    site: &Site,
    key: &str,
    values: &Map<String, Value>,
) -> Result<Option<Built>> {
    for module in tx.settings().modules() {
        if let Some(built) = module.build(tx, site, key, values).await? {
            return Ok(Some(built));
        }
    }
    Ok(None)
}

/// What comes before, for a [`Form`] that says so.
pub async fn ahead(asked: Ahead<'_>) -> Result<Option<Came>> {
    for module in asked.db.settings().modules() {
        if let Some(came) = module.build_ahead(asked).await? {
            return Ok(Some(came));
        }
    }
    Ok(None)
}

/// Once it is done for good: what goes with it elsewhere than in the database of the tenant.
/// It is done, whatever comes of that.
pub async fn after(db: &Db, ctx: &Context, site: &Site, key: &str) {
    for module in db.settings().modules() {
        if let Err(error) = module.built(db, ctx, site, key).await {
            tracing::error!(?error, key, "what goes with an action stays");
        }
    }
}

/// What came of one of them.
#[derive(Debug)]
pub enum Built {
    Done {
        /// What was made or changed.
        id: Uuid,
        /// What became of what is inside it, when lines were given.
        parts: Option<Parts>,
        /// What the person should know about it.
        note: Option<Labels>,
    },
    /// Nothing is kept: whoever calls undoes the transaction.
    Tried {
        /// What it was asked on.
        id: Uuid,
        /// What would be shown with it.
        shown: Option<Table>,
        note: Option<Labels>,
    },
    /// Everything that is refused. Whoever calls undoes the transaction.
    Wrong(Vec<Wrong>),
}

impl From<Uuid> for Built {
    fn from(id: Uuid) -> Self {
        Self::Done {
            id,
            parts: None,
            note: None,
        }
    }
}

/// By key, or by id for what has none.
#[derive(Debug, Default)]
pub struct Parts {
    pub added: Vec<String>,
    pub changed: Vec<String>,
    /// Given as they are, or not given.
    pub kept: Vec<String>,
    /// Left out of what is always given whole, such as the columns of a widget.
    pub removed: Vec<String>,
}

/// A value that is refused.
#[derive(Debug)]
pub struct Wrong {
    pub field: String,
    pub error: Error,
}
