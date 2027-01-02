//! The ways from a table to the others, for the programs that go down from a record.

use crate::tables::{Column, Table};

/// A way from the rows of a table.
pub struct Way<'a> {
    pub name: String,
    pub to: &'a Table,
    /// The columns with the same value, here and there.
    pub here: &'a Column,
    pub there: &'a Column,
    /// Any number of rows there.
    pub many: bool,
    /// Name of the same way from there.
    pub back: String,
}

fn from_column(column: &Column) -> String {
    format!("{}__link", column.name)
}

/// What a row has in another table, through one of its columns.
fn into_table(table: &Table, column: &Column) -> String {
    match column.link.as_ref().is_some_and(|link| link.inside) {
        true => table.name.clone(),
        false => format!("{}__{}", table.name, column.name),
    }
}

/// Those of a table, among those that can be read.
pub fn ways<'a>(tables: &'a [Table], table: &'a Table) -> Vec<Way<'a>> {
    let mut ways: Vec<Way<'a>> = Vec::new();
    for column in &table.columns {
        let Some(link) = &column.link else { continue };
        let to = tables.iter().find(|one| one.name == link.table);
        if let Some(to) = to
            && let Some(there) = to.column(link.column)
        {
            ways.push(Way {
                name: from_column(column),
                to,
                here: column,
                there,
                many: false,
                back: into_table(table, column),
            });
        }
    }
    for other in tables {
        for column in &other.columns {
            let Some(link) = column.link.as_ref().filter(|link| link.table == table.name) else {
                continue;
            };
            if let Some(here) = table.column(link.column) {
                ways.push(Way {
                    name: into_table(other, column),
                    to: other,
                    here,
                    there: column,
                    many: true,
                    back: from_column(column),
                });
            }
        }
    }
    // A field that the company called so comes first.
    ways.retain(|way| table.column(&way.name).is_none());
    ways
}
