//! What an administrator chose to expose: types of record, and their columns. A column that
//! tells who someone is only comes out if they chose it, or if it did before it was said to
//! be one. Any other comes out with its record, even one added later, unless they took it
//! away.

use std::collections::{HashMap, HashSet};

use crm_kernel::{Context, Result, TenantTx};
use uuid::Uuid;

use crate::tables::{Column, Kind, Table};

#[derive(Debug, sqlx::FromRow)]
pub struct Chosen {
    pub id: Uuid,
    pub object: String,
    pub included: Vec<String>,
    pub excluded: Vec<String>,
    pub fields: Vec<Uuid>,
}

pub struct Exposed {
    /// By type of record.
    chosen: HashMap<String, Chosen>,
    /// The fields of the company that did not tell who someone is at some point.
    once_plain: HashSet<Uuid>,
    /// Those supplied here that only the company says to be so: table and key.
    said_since: HashSet<(String, String)>,
}

impl Exposed {
    pub async fn read(tx: &mut TenantTx) -> Result<Self> {
        let rows: Vec<Chosen> = sqlx::query_as(
            "SELECT id, object, included, excluded, fields FROM feed.exposed_objects",
        )
        .fetch_all(tx.conn())
        .await?;
        let once_plain = sqlx::query_scalar(
            "SELECT DISTINCT row_id FROM schemas.fields_history WHERE data -> 'personal' = 'false'",
        )
        .fetch_all(tx.conn())
        .await?;
        let said_since = sqlx::query_as("SELECT table_name, key FROM schemas.personal_fields")
            .fetch_all(tx.conn())
            .await?;
        Ok(Self {
            chosen: rows
                .into_iter()
                .map(|row| (row.object.clone(), row))
                .collect(),
            once_plain: once_plain.into_iter().collect(),
            said_since: said_since.into_iter().collect(),
        })
    }

    pub fn of(&self, object: &str) -> Option<&Chosen> {
        self.chosen.get(object)
    }

    pub fn all(&self) -> impl Iterator<Item = &Chosen> {
        self.chosen.values()
    }

    /// Whether it did not tell who someone is before someone said so.
    fn was_plain(&self, column: &Column) -> bool {
        match &column.supplied {
            Some((table, key)) => self
                .said_since
                .contains(&(table.clone(), (*key).to_owned())),
            None => column
                .added
                .iter()
                .all(|field| self.once_plain.contains(field)),
        }
    }

    /// Whether a column of a type of record that is exposed comes out.
    pub fn lets_out(&self, object: &str, column: &Column) -> bool {
        let Some(choice) = &column.choice else {
            return true;
        };
        let Some(chosen) = self.of(object) else {
            return false;
        };
        if chosen.excluded.contains(choice) {
            return false;
        }
        !column.personal
            || match chosen.saw(column) {
                true => chosen.included.contains(choice),
                false => self.was_plain(column),
            }
    }

    /// Whether it came after the last choice.
    pub fn is_new(&self, object: &str, column: &Column) -> bool {
        let chosen = self.of(object);
        column.choice.is_some() && chosen.is_some_and(|chosen| !chosen.saw(column))
    }
}

impl Chosen {
    /// Whether it was there when they chose. Another field can have the same name.
    fn saw(&self, column: &Column) -> bool {
        let named = column.choice.as_ref();
        named.is_some_and(|choice| self.included.contains(choice) || self.excluded.contains(choice))
            && column.added.iter().all(|field| self.fields.contains(field))
    }
}

/// The tables that come out for a program, each with the columns that do.
/// `views` are those that it reads, whatever is exposed.
pub fn exposed(
    tables: Vec<Table>,
    views: Vec<Table>,
    exposed: &Exposed,
    ctx: &Context,
) -> Vec<Table> {
    let mut out = Vec::new();
    let mut lists = Vec::new();
    for mut table in tables {
        let Some(object) = &table.object else {
            lists.push(table);
            continue;
        };
        if exposed.of(object).is_none() || !ctx.allows(table.read) {
            continue;
        }
        table
            .columns
            .retain(|column| exposed.lets_out(object, column));
        // Without its value, a row of a field says nothing.
        if table.kind == Kind::Values && table.column("value").is_none() {
            continue;
        }
        out.push(table);
    }
    out.extend(views);
    with_lists(out, lists)
}

/// A list comes out with the columns that have its values.
pub fn with_lists(mut tables: Vec<Table>, lists: Vec<Table>) -> Vec<Table> {
    let columns = tables.iter().flat_map(|table| &table.columns);
    let links = columns.filter_map(|column| column.link.as_ref());
    let used: HashSet<String> = links.map(|link| link.table.clone()).collect();
    tables.extend(lists.into_iter().filter(|list| used.contains(&list.name)));
    tables
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::sample;

    fn exposed(included: &[&str], excluded: &[&str], fields: &[Uuid]) -> Exposed {
        let texts = |all: &[&str]| all.iter().map(|one| (*one).to_owned()).collect();
        let chosen = Chosen {
            id: Uuid::nil(),
            object: "account".to_owned(),
            included: texts(included),
            excluded: texts(excluded),
            fields: fields.to_vec(),
        };
        Exposed {
            chosen: [("account".to_owned(), chosen)].into(),
            once_plain: HashSet::new(),
            said_since: HashSet::new(),
        }
    }

    fn column(personal: bool, field: Uuid) -> Column {
        let mut column = sample().columns.remove(1);
        column.choice = Some("account.name".to_owned());
        column.personal = personal;
        column.added = vec![field];
        column
    }

    #[test]
    fn what_tells_who_someone_is_waits_for_a_choice() {
        let field = Uuid::from_u128(1);
        let (plain, personal) = (column(false, field), column(true, field));
        let new = exposed(&[], &[], &[]);
        assert!(new.lets_out("account", &plain) && !new.lets_out("account", &personal));
        assert!(new.is_new("account", &plain) && new.is_new("account", &personal));
        let chosen = exposed(&["account.name"], &[], &[field]);
        assert!(chosen.lets_out("account", &personal) && !chosen.is_new("account", &personal));
        let refused = exposed(&[], &["account.name"], &[field]);
        assert!(!refused.lets_out("account", &plain));
        assert!(!chosen.lets_out("contact", &plain));
    }

    #[test]
    fn another_field_with_the_same_name_waits_too() {
        let chosen = exposed(&["account.name"], &[], &[Uuid::from_u128(1)]);
        assert!(!chosen.lets_out("account", &column(true, Uuid::from_u128(2))));
    }

    #[test]
    fn what_came_out_before_it_was_said_to_still_does() {
        let field = Uuid::from_u128(1);
        let mut exposed = exposed(&[], &[], &[]);
        exposed.once_plain.insert(field);
        assert!(exposed.lets_out("account", &column(true, field)));
    }
}
