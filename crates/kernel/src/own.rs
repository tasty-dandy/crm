//! The types of record that a tenant makes in its modules. Everything that works
//! with those of the program works with them too: they are told in the same
//! words, and only the names come from the tenant.

use crate::events::ObjectType;
use crate::records::RecordType;
use crate::screens::{Screen, ScreenType, Supplied};
use crate::structure::ObjectTable;
use crate::{Assignment, Permission, Result, TenantTx};

/// Starts the name of the database schema of each module of a tenant, and no
/// other: those of the program are refused if they have it.
pub const PREFIX: &str = "m_";

/// A type of record of a tenant, which follows the standard « Objet ».
///
/// It is told for as long as the program runs, as if it were written in its
/// code. Whoever makes one keeps it, to give the same again.
#[derive(Debug)]
pub struct OwnObject {
    /// Key of its module, that the tenant made too.
    pub module: &'static str,
    /// Its name cannot be that of a type of the program.
    pub object: ObjectType,
    pub table: ObjectTable,
    pub assignment: Assignment,
    /// To see its records, then to change them and to archive them.
    pub permissions: [Permission; 3],
    /// Its page.
    pub screen: Screen,
    pub supplied: Vec<Supplied>,
}

impl OwnObject {
    pub(crate) fn record(&'static self) -> RecordType {
        RecordType {
            object: &self.object,
            table: &self.table,
            write: Some(self.permissions[1]),
            lists: Vec::new(),
            in_charge: Some(&self.assignment),
            relations: Vec::new(),
        }
    }

    pub(crate) fn screen(&'static self) -> ScreenType {
        ScreenType {
            screen: &self.screen,
            supplied: self.supplied.iter().collect(),
        }
    }
}

/// Those of the tenant, as they are now.
pub(crate) async fn all(tx: &mut TenantTx) -> Result<Vec<&'static OwnObject>> {
    let settings = tx.settings();
    let mut own = Vec::new();
    for module in settings.modules() {
        own.extend(module.own_objects(tx).await?);
    }
    Ok(own)
}
