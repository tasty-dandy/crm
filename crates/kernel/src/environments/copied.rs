//! What a module lets go into a copy of a tenant.

use std::collections::HashSet;

/// Records copied from one table. Those of the other tables stay out.
///
/// A row whose parents stay out does too, without having to say so, as long as
/// a foreign key leads to them.
#[derive(Debug)]
pub struct CopiedTable {
    /// The full one.
    pub(super) name: String,
    pub(super) condition: Option<String>,
    /// A query for the ids of some of its rows, which are records.
    records: Option<String>,
    /// The column that has the record that a row belongs to, and its table.
    owner: Option<(String, String)>,
    /// The columns that lead to records, each with their table.
    leads: Vec<(String, String)>,
    /// The columns with the type of each record that a row follows, and its id.
    follows: Vec<(&'static str, &'static str)>,
    pub(super) masks: Vec<Mask>,
}

impl CopiedTable {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            condition: None,
            records: None,
            owner: None,
            leads: Vec::new(),
            follows: Vec::new(),
            masks: Vec::new(),
        }
    }

    /// Only the rows for which this SQL condition holds. It names columns with
    /// their table, and its schema.
    pub fn only(mut self, condition: String) -> Self {
        self.condition = Some(condition);
        self
    }

    /// The records with the ids that this query gives, and those that others in
    /// the copy lead to.
    pub fn records(mut self, query: impl Into<String>) -> Self {
        self.records = Some(query.into());
        self
    }

    /// Each row belongs to a record of this table, and goes with it.
    pub fn part_of(mut self, column: impl Into<String>, table: impl Into<String>) -> Self {
        self.owner = Some((column.into(), table.into()));
        self
    }

    /// This column leads to a record of that table: the copy has it too, however
    /// far from the ones that it starts with. Its table tells its
    /// [`CopiedTable::records`].
    pub fn leads(mut self, column: impl Into<String>, table: impl Into<String>) -> Self {
        self.leads.push((column.into(), table.into()));
        self
    }

    /// Each row follows a record of any type, and goes with it: see
    /// [`crate::Follower`]. These columns tell this type, and its id. A row that follows
    /// several is there with all of them, those that are empty aside.
    pub fn following(mut self, object: &'static str, record: &'static str) -> Self {
        self.follows.push((object, record));
        self
    }

    /// What another module adds to the same table: see
    /// [`crate::Module::copied_links`].
    fn with(&mut self, other: Self) {
        if self.owner.is_none() {
            self.owner = other.owner;
        }
        self.leads.extend(other.leads);
        self.masks.extend(other.masks);
    }

    pub fn mask(mut self, mask: Mask) -> Self {
        self.masks.push(mask);
        self
    }
}

/// Puts what these tell with the tables of the same name.
pub(super) fn complete(tables: &mut [CopiedTable], links: Vec<CopiedTable>) {
    for link in links {
        if let Some(table) = tables.iter_mut().find(|table| table.name == link.name) {
            table.with(link);
        }
    }
}

/// Has each table of followers take those of the records that are copied. `objects`:
/// the types of record of the program, each with its table. After [`follow`].
pub(super) fn with_followers(tables: &mut [CopiedTable], objects: &[(&str, &str)]) {
    let of_tables = tables.iter().filter(|table| table.records.is_some());
    let taken: Vec<(String, String, Option<String>)> = of_tables
        .filter_map(|table| {
            let name = &table.name;
            let known = objects.iter().find(|(_, table)| table == name);
            let object = match known {
                Some((object, _)) => (*object).to_owned(),
                // Those of the tenant are named after their table.
                None if name.starts_with(crate::OWN_PREFIX) => name.replacen('.', ":", 1),
                None => return None,
            };
            Some((object, name.clone(), table.condition.clone()))
        })
        .collect();
    for table in tables {
        let name = &table.name;
        let mut all = Vec::new();
        all.extend(
            table
                .condition
                .clone()
                .filter(|_| !table.follows.is_empty()),
        );
        for (object, record) in &table.follows {
            let taken = taken.iter().map(|(of, records, condition)| {
                let condition = condition.as_deref().unwrap_or("true");
                format!(
                    "({name}.{object} = '{of}' AND {name}.{record} IN
                         (SELECT {records}.id FROM {records} WHERE {condition}))"
                )
            });
            let mut any = vec![format!("{name}.{record} IS NULL")];
            any.extend(taken);
            all.push(format!("({})", any.join(" OR ")));
        }
        if !all.is_empty() {
            table.condition = Some(all.join(" AND "));
        }
    }
}

/// Has each table of records take those that the others lead to.
pub(super) fn follow(tables: &mut [CopiedTable]) {
    let starts = tables.iter().filter_map(|table| {
        let (name, records) = (&table.name, table.records.as_ref()?);
        Some(format!("SELECT '{name}', s.id FROM ({records}) s (id)"))
    });
    let starts: Vec<_> = starts.collect();
    let is_known = |name: &String| {
        let mut tables = tables.iter();
        tables.any(|table| table.name == *name && table.records.is_some())
    };
    let steps = tables.iter().flat_map(|table| {
        // From the record that has it, for a row that belongs to one.
        let (id, from) = match &table.owner {
            Some((column, owner)) => (column.as_str(), owner),
            None => ("id", &table.name),
        };
        let leads = table.leads.iter().filter(|(_, to)| is_known(to));
        leads.map(move |(column, to)| {
            format!(
                "SELECT '{to}', r.\"{column}\" FROM {} r WHERE t.place = '{from}' AND r.{id} = t.id",
                table.name
            )
        })
    });
    let steps: Vec<_> = steps.collect();
    let reached: HashSet<String> = (tables.iter().flat_map(|table| &table.leads))
        .map(|(_, to)| to.clone())
        .collect();
    let all = format!(
        "WITH RECURSIVE taken (place, id) AS (
             SELECT * FROM ({}) starts
             UNION
             SELECT l.place, l.id
             FROM taken t, LATERAL ({}) l (place, id) WHERE l.id IS NOT NULL
         ) SELECT id FROM taken",
        starts.join(" UNION ALL "),
        steps.join(" UNION ALL ")
    );
    for table in tables {
        let Some(records) = &table.records else {
            continue;
        };
        let name = &table.name;
        let ids = match reached.contains(name) {
            true => format!("{all} WHERE place = '{name}'"),
            false => records.clone(),
        };
        let taken = format!("{name}.id IN ({ids})");
        table.condition = Some(match &table.condition {
            Some(condition) => format!("{taken} AND {condition}"),
            None => taken,
        });
    }
}

/// Makes a column say nothing of a real person.
#[derive(Debug)]
pub enum Mask {
    /// Left without a value.
    Empty(String),
    /// A text made up, for a column that must have one.
    Text(&'static str),
    /// Names made up. No first name stays so.
    Person {
        first_name: &'static str,
        last_name: &'static str,
    },
    /// Addresses that cannot receive anything.
    Email(&'static str),
    Phone(&'static str),
}
