//! The types of record that a tenant makes in its modules. Everything that works
//! with those of the program works with them too: they are told in the same
//! words, and only the names come from the tenant.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use crate::events::{Column, ObjectType, Part};
use crate::records::RecordType;
use crate::screens::{LINKED, Screen, ScreenType, Supplied};
use crate::structure::{ObjectTable, PartTable};
use crate::views::Shows;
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
    /// To see its records, then to change them, to archive them and to merge them.
    pub permissions: [Permission; 4],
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
            archive: Some(self.permissions[2]),
            merge: Some(self.permissions[3]),
            lists: Vec::new(),
            in_charge: Some(&self.assignment),
            relations: Vec::new(),
        }
    }

    pub(crate) fn screen(&'static self) -> ScreenType {
        ScreenType {
            screen: &self.screen,
            supplied: self.supplied.iter().collect(),
            page: None,
        }
    }
}

/// A page that a tenant makes in one of its modules. It starts from no record.
/// Told for as long as the program runs, like the objects.
#[derive(Debug)]
pub struct OwnPage {
    /// Key of its module.
    pub module: &'static str,
    pub screen: Screen,
    /// To open it. It lets see nothing else: each widget on it needs its own.
    pub read: Permission,
}

impl OwnPage {
    fn screen(&'static self) -> ScreenType {
        ScreenType {
            screen: &self.screen,
            supplied: Vec::new(),
            page: Some(self),
        }
    }
}

/// A table that a tenant links to a type of record, of the program or its own.
/// It is in one of its modules, and the object knows nothing of it: it is added
/// to what tells the object. Told for as long as the program runs too.
#[derive(Debug)]
pub struct OwnPart {
    /// Key of its module.
    pub module: &'static str,
    /// Full name of the table of the records that it is linked to.
    pub to: &'static str,
    pub part: Part,
    pub table: PartTable,
    /// When it does not follow the rights of the record: whoever lacks the first one never
    /// learns that it is there.
    pub rights: Option<OwnRights>,
}

/// What lets people see and change a table linked to a type of record, apart from the record.
#[derive(Clone, Copy, Debug)]
pub struct OwnRights {
    /// It needs the one that lets see the record.
    pub read: Permission,
    pub write: Permission,
}

impl OwnPart {
    /// Whether whoever asks may know of it.
    pub fn is_seen(&self, tx: &TenantTx) -> bool {
        self.rights.is_none_or(|rights| tx.allows(rights.read))
    }
}

/// What tells a type of record, then the tables that a tenant linked to it, by
/// where they are: all of them stay until the program stops.
type Added = (usize, Vec<usize>);

/// Those told so far: a few kilobytes for each set of tables.
static OBJECTS: LazyLock<Mutex<HashMap<Added, &'static ObjectType>>> =
    LazyLock::new(Mutex::default);
static TABLES: LazyLock<Mutex<HashMap<Added, &'static ObjectTable>>> =
    LazyLock::new(Mutex::default);
static WIDGETS: LazyLock<Mutex<HashMap<Added, &'static Supplied>>> = LazyLock::new(Mutex::default);

fn place<T>(of: &'static T) -> usize {
    std::ptr::from_ref(of).addr()
}

/// The same one for the same key.
fn once<T>(
    known: &Mutex<HashMap<Added, &'static T>>,
    key: Added,
    make: impl FnOnce() -> T,
) -> &'static T {
    // Nothing can be left half-written there.
    let mut known = known.lock().unwrap_or_else(PoisonError::into_inner);
    known
        .entry(key)
        .or_insert_with(|| Box::leak(Box::new(make())))
}

fn lasting<T>(all: Vec<T>) -> &'static [T] {
    Box::leak(all.into_boxed_slice())
}

/// An object, with those of these tables that are linked to it.
pub(crate) fn object_with(
    object: &'static ObjectType,
    parts: &[&'static OwnPart],
) -> &'static ObjectType {
    let parts = parts.iter().copied();
    let parts: Vec<_> = parts.filter(|part| part.to == object.table).collect();
    if parts.is_empty() {
        return object;
    }
    let key = (place(object), parts.iter().copied().map(place).collect());
    once(&OBJECTS, key, || {
        let mut fields = object.fields.to_vec();
        fields.extend(parts.iter().map(|one| Column {
            key: one.part.field,
            names: one.table.look.names(),
        }));
        let mut all = object.parts.to_vec();
        all.extend(parts.iter().map(|one| one.part));
        ObjectType {
            fields: lasting(fields),
            parts: lasting(all),
            ..*object
        }
    })
}

/// A type of record, with those of these tables that are linked to it.
pub(crate) fn record_with(mut record: RecordType, parts: &[&'static OwnPart]) -> RecordType {
    let table = record.table;
    let to = record.object.table;
    let own = parts.iter().copied();
    let own: Vec<_> = own.filter(|part| part.to == to).collect();
    if own.is_empty() {
        return record;
    }
    let key = (place(table), own.iter().copied().map(place).collect());
    record.table = once(&TABLES, key, || {
        let mut all = table.parts.to_vec();
        all.extend(own.iter().map(|one| one.table));
        ObjectTable {
            parts: lasting(all),
            ..*table
        }
    });
    record.object = object_with(record.object, parts);
    record
}

/// A screen, with a widget for each of these tables that is linked to the type
/// of its record. They come after everything else of the wide column.
pub(crate) fn screen_with(
    mut screen: ScreenType,
    records: &[RecordType],
    parts: &[&'static OwnPart],
) -> ScreenType {
    let mut records = records.iter();
    let record = records.find(|one| Some(one.object.name) == screen.screen.object);
    let Some(to) = record.map(|record| record.object.table) else {
        return screen;
    };
    // What only some rows have is shown with them.
    let on_page = |part: &&OwnPart| part.to == to && part.table.look.host().is_none();
    for part in parts.iter().copied().filter(on_page) {
        let key = (place(part), vec![place(screen.screen)]);
        screen.supplied.push(once(&WIDGETS, key, || Supplied {
            key: Box::leak(format!("{LINKED}{}", part.part.table).into_boxed_str()),
            names: part.table.look.names(),
            screen: screen.screen.key,
            read: None,
            aside: false,
            past: true,
            shows: Shows::Part,
            fields: Some(part.part.table),
        }));
    }
    screen
}

/// The tables that the tenant linked to objects, as they are now: those that whoever asks
/// may know of. What has to know them all reads with every right: see
/// [`look_as_them`](crate::events::look_as_them).
pub(crate) async fn parts(tx: &mut TenantTx) -> Result<Vec<&'static OwnPart>> {
    let settings = tx.settings();
    let mut own = Vec::new();
    for module in settings.modules() {
        own.extend(module.own_parts(tx).await?);
    }
    own.retain(|part| part.is_seen(tx));
    Ok(own)
}

/// Every screen of the tenant: the pages of its objects, then those it made.
pub(crate) async fn screens(tx: &mut TenantTx) -> Result<Vec<ScreenType>> {
    let objects = all(tx).await?.into_iter().map(OwnObject::screen);
    let mut screens: Vec<_> = objects.collect();
    screens.extend(pages(tx).await?.into_iter().map(OwnPage::screen));
    Ok(screens)
}

/// The pages of the tenant, as they are now.
pub(crate) async fn pages(tx: &mut TenantTx) -> Result<Vec<&'static OwnPage>> {
    let settings = tx.settings();
    let mut own = Vec::new();
    for module in settings.modules() {
        own.extend(module.own_pages(tx).await?);
    }
    Ok(own)
}

/// Those that only the history of the tenant knows.
pub(crate) async fn former(tx: &mut TenantTx) -> Result<Vec<&'static ObjectType>> {
    let settings = tx.settings();
    let mut former = Vec::new();
    for module in settings.modules() {
        former.extend(module.former_objects(tx).await?);
    }
    Ok(former)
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
