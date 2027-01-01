//! Where the values of the properties are, for what reads whole tables: the reports.

use crm_kernel::{Result, TenantTx};
use uuid::Uuid;

use crate::structure::{Holder, Storage};
use crate::{Field, store};

/// A property, and where its values are in the table that has it.
#[derive(Clone, Debug)]
pub struct Stored {
    pub field: Field,
    pub place: StoredIn,
}

#[derive(Clone, Debug)]
pub enum StoredIn {
    /// This column.
    Column(String),
    /// This table: a row for each value, in `value`, with the row that has it in
    /// `parent_id` and its rank in `position`.
    Values(String),
    /// The same for a group, with an `id` and what each one holds.
    Group(String, Vec<Stored>),
}

/// The properties of every table, read at once.
pub struct StoredFields(crate::structure::Properties);

impl StoredFields {
    pub async fn read(tx: &mut TenantTx) -> Result<Self> {
        store::properties(tx).await.map(Self)
    }

    /// Those of a table, by its name in the schemas and its full name, in their order. Not
    /// the archived ones.
    pub fn of(&self, target: &str, table: &'static str) -> Vec<Stored> {
        let mut schemas = self.0.schemas.iter();
        let schema = schemas.find(|schema| schema.target.as_deref() == Some(target));
        schema.map_or_else(Vec::new, |schema| {
            self.within(&Holder::of(table, schema.id), &mut vec![schema.id])
        })
    }

    /// `around` are the groups that this one is in: none is in itself.
    fn within(&self, holder: &Holder, around: &mut Vec<Uuid>) -> Vec<Stored> {
        let mut fields = self.0.fields_of(holder.schema);
        fields.retain(|field| field.archived_at.is_none());
        fields.sort_by_key(|field| (field.position, field.id));
        let mut stored = Vec::with_capacity(fields.len());
        for field in fields {
            let place = match Storage::of(field) {
                Storage::Column => holder.column(field).map(StoredIn::Column),
                Storage::Values => {
                    let table = holder.table(field);
                    table.map(|table| StoredIn::Values(table.name().to_owned()))
                }
                Storage::Group => holder.table(field).and_then(|table| {
                    if around.contains(&table.schema) {
                        return None;
                    }
                    around.push(table.schema);
                    let inner = self.within(&table, around);
                    around.pop();
                    Some(StoredIn::Group(table.name().to_owned(), inner))
                }),
            };
            if let Some(place) = place {
                let field = field.clone();
                stored.push(Stored { field, place });
            }
        }
        stored
    }
}
