//! The way from the record of a screen to those of a widget, and its SQL.
//!
//! At each step, the person needs the permission to see that type of record, and
//! only goes on from the records that they see: whatever is behind a hidden one
//! stays hidden. A record found in several ways is there once.

use crm_guards::{Catalogue, Link, Via};
use crm_kernel::records::Way;
use crm_kernel::{Context, Error, Permission};
use uuid::Uuid;

use crate::Reason;

pub const MAX_RELATIONS: usize = 3;

pub struct Path<'a> {
    catalogue: &'a Catalogue,
    /// Table that it starts from, and the permission to see it.
    start: (&'static str, Permission),
    steps: Vec<Step>,
    /// Type of record that it leads to.
    pub object: &'static str,
    /// The way back to the same type of record can end where it started.
    comes_back: bool,
    many: bool,
}

struct Step {
    table: &'static str,
    read: Permission,
    way: Way,
}

impl<'a> Path<'a> {
    /// `from` is a type of record.
    pub fn new(catalogue: &'a Catalogue, from: &str, relations: &[String]) -> Result<Self, Error> {
        if relations.len() > MAX_RELATIONS {
            let max = MAX_RELATIONS;
            return Err(Error::invalid(Reason::PathTooLong { max }));
        }
        let start = catalogue.record(from).map_err(Error::invalid)?;
        let mut object = start.object.name;
        let mut steps = Vec::with_capacity(relations.len());
        let mut many = false;
        for key in relations {
            let link: &Link = catalogue.link(object, key).map_err(Error::invalid)?;
            let Via::Records {
                object: to,
                table,
                read,
                way,
            } = link.via
            else {
                let key = key.clone();
                return Err(Error::invalid(crm_guards::Reason::UnknownRelation { key }));
            };
            steps.push(Step { table, read, way });
            many |= link.many;
            object = to;
        }
        Ok(Self {
            catalogue,
            start: (start.object.table, crm_guards::read(start)),
            comes_back: !steps.is_empty() && object == start.object.name,
            steps,
            object,
            many,
        })
    }

    /// Whether it can lead to several records from a single one.
    pub fn is_many(&self) -> bool {
        self.many
    }

    /// Everything that the person needs to follow it.
    pub fn permissions(&self) -> impl Iterator<Item = Permission> {
        [self.start.1]
            .into_iter()
            .chain(self.steps.iter().map(|step| step.read))
    }

    pub fn is_seen(&self, ctx: &Context) -> bool {
        self.permissions().all(|read| ctx.allows(read))
    }

    pub fn table(&self) -> &'static str {
        self.steps.last().map_or(self.start.0, |step| step.table)
    }

    /// The condition for the rows `t` of [`Path::table`] to be at the end. `from` is
    /// the record of the screen: the path starts from all of them without it.
    pub fn records(&self, from: Option<Uuid>) -> String {
        self.walk(from).0
    }

    /// The condition for the rows `i` of a table that links records to be the links
    /// that the path goes through last. `None` if it does not end with this table.
    pub fn links(&self, table: &str, from: Option<Uuid>) -> Option<String> {
        let (_, last) = self.walk(from);
        match self.steps.last()?.way {
            Way::Table { name, from, .. } if name == table => {
                Some(format!("i.\"{from}\" IN {last}"))
            }
            _ => None,
        }
    }

    /// The condition of [`Path::records`], and the ids of the records one step before.
    fn walk(&self, from: Option<Uuid>) -> (String, String) {
        let seen = |table: &str, row: &str| {
            let seen = self.catalogue.seen(table, row);
            seen.map_or_else(String::new, |seen| format!(" AND {seen}"))
        };
        let row = |i: usize| match i == self.steps.len() {
            true => "t".to_owned(),
            false => format!("p{i}"),
        };
        let (mut table, mut before) = (self.start.0, row(0));
        // The record of the screen is shown even when it is archived.
        let mut found = match from {
            Some(id) => format!("{before}.id = '{id}'"),
            None => format!("{before}.archived_at IS NULL"),
        };
        found += &seen(table, &before);
        let mut last = String::new();
        // One inside the other: whatever leads to a record, it goes on once.
        for (i, step) in self.steps.iter().enumerate() {
            let here = row(i + 1);
            let those = |column: &str| {
                format!("(SELECT {before}.\"{column}\" FROM {table} {before} WHERE {found})")
            };
            let there = match step.way {
                Way::Column(column) => format!("{here}.id IN {}", those(column)),
                Way::Back(column) => format!("{here}.\"{column}\" IN {}", those("id")),
                Way::Table { name, from, to } => format!(
                    "{here}.id IN (SELECT l{i}.\"{to}\" FROM {name} l{i}
                                   WHERE l{i}.\"{from}\" IN {})",
                    those("id")
                ),
            };
            last = those("id");
            let seen = seen(step.table, &here);
            found = format!("{there} AND {here}.archived_at IS NULL{seen}");
            (table, before) = (step.table, here);
        }
        if let (Some(id), true) = (from, self.comes_back) {
            found += &format!(" AND t.id <> '{id}'");
        }
        (found, last)
    }
}
