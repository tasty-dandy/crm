//! Every table that could be read, made from what the modules tell of their records: nothing
//! is written here for a type of record. A new one, a new field and a new linked table are
//! there at once.
//!
//! The names never change: they come from those of the types of record and the keys of the
//! fields, never from the tables of the database nor from what people call them.

use std::collections::{HashMap, HashSet};

use crm_kernel::culture::{Labels, Language, Names};
use crm_kernel::events::{Column as Told, Links, Part};
use crm_kernel::measures::{self, Measure};
use crm_kernel::people::MEMBER;
use crm_kernel::records::RecordType;
use crm_kernel::structure::{FieldKind, PartLook, Shown};
use crm_kernel::{Named, Permission, Result, TenantTx, masks};
use crm_schemas::{Field, FieldType, Personal, Stored, StoredFields, StoredIn};
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Between the parts of a name. A key never starts with an underscore.
pub const BETWEEN: &str = "__";
/// Longest name that the standard allows.
const MAX_NAME: usize = 128;

/// Type of record of the people of the company, whom the others only name.
pub const PEOPLE: &str = "user";
const PEOPLE_TABLE: &str = "people";
const PEOPLE_NAMES: Names = Names::new(
    "Personnes de l'entreprise",
    "People of the company",
    "Personas de la empresa",
    "Personen des Unternehmens",
    "Persone dell'azienda",
);

const ID: Names = Names::new(
    "Identifiant",
    "Identifier",
    "Identificador",
    "Kennung",
    "Identificativo",
);
const NAME: Names = Names::new("Nom", "Name", "Nombre", "Name", "Nome");
const ACTIVE: Names = Names::new("Actif", "Active", "Activo", "Aktiv", "Attivo");
const CREATED: Names = Names::new(
    "Créé le",
    "Created on",
    "Creado el",
    "Erstellt am",
    "Creato il",
);
const UPDATED: Names = Names::new(
    "Modifié le",
    "Changed on",
    "Modificado el",
    "Geändert am",
    "Modificato il",
);
const ARCHIVED: Names = Names::new(
    "Archivé le",
    "Archived on",
    "Archivado el",
    "Archiviert am",
    "Archiviato il",
);
const KEY: Names = Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave");
const PARENT_VALUE: Names = Names::new(
    "Valeur au-dessus",
    "Value above",
    "Valor superior",
    "Übergeordneter Wert",
    "Valore superiore",
);
const RANK: Names = Names::new("Rang", "Rank", "Orden", "Rang", "Ordine");
const VALUE: Names = Names::new("Valeur", "Value", "Valor", "Wert", "Valore");

/// What a column holds, for the programs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Text,
    Number,
    Integer,
    Boolean,
    Date,
    Moment,
    Id,
}

/// The table that a column leads to, and the column that has the same value there.
#[derive(Clone, Debug)]
pub struct Link {
    pub table: String,
    pub column: &'static str,
    /// The row is a part of the one that it leads to.
    pub inside: bool,
}

/// In the SQL, `#r` is the row, `#o` is its record, and any other `#` starts a name of the
/// table alone.
#[derive(Clone, Debug)]
pub struct Column {
    pub name: String,
    pub sql: String,
    pub kind: Type,
    pub labels: Labels,
    /// It tells who someone is.
    pub personal: bool,
    /// What is chosen for it to be read: `account.name`. None for an identifier, that
    /// always is.
    pub choice: Option<String>,
    /// The fields that the company added for it: itself, and the groups around it.
    pub added: Vec<Uuid>,
    /// Otherwise, the full name of its table and its key there.
    pub supplied: Option<(String, &'static str)>,
    /// Its key, if the modules work it out: see [`crm_kernel::measures`].
    pub measured: Option<String>,
    pub link: Option<Link>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Record,
    /// What a record has any number of, or one at most.
    Linked,
    /// Which records are linked to which others.
    Relation,
    /// The values of one of its fields.
    Values,
    /// A list to choose from.
    List,
    /// Prepared by an administrator: see [`crate::views`].
    View,
}

#[derive(Clone, Debug)]
pub struct Table {
    /// For the programs.
    pub name: String,
    /// Several of its rows.
    pub labels: Labels,
    pub kind: Kind,
    /// Type of the record that the rows belong to: what is chosen for them to be read. None
    /// for a list, that is read with what leads to it.
    pub object: Option<String>,
    /// To see them.
    pub read: Permission,
    pub from: String,
    /// Full name of the table of the record, if someone may only see some of them.
    pub record: Option<&'static str>,
    /// How its record is called in the SQL.
    pub record_row: &'static str,
    /// The first ones are its key.
    pub columns: Vec<Column>,
    pub keys: usize,
    /// For the values of a field: what is chosen for them to be read.
    pub choice: Option<(String, Labels)>,
    /// For a view: key of the guard that its records meet.
    pub guard: Option<String>,
}

impl Table {
    pub fn column(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|column| column.name == name)
    }

    pub fn key(&self) -> &[Column] {
        &self.columns[..self.keys]
    }
}

/// A name made of several, that no others make.
pub fn joined(steps: &[&str]) -> String {
    let name = steps.join(BETWEEN);
    let unsure = steps.iter().any(|step| step.contains(BETWEEN));
    if !unsure && name.len() <= MAX_NAME {
        return name;
    }
    let mark = Sha256::digest(steps.join("."));
    let mark: String = mark[..4].iter().map(|byte| format!("{byte:02x}")).collect();
    let start = name.len().min(MAX_NAME - mark.len() - 1);
    format!("{}_{mark}", &name[..start])
}

/// That of a type of record: `account`, or `m_sales__deal` for one of the company.
pub fn name_of(object: &str) -> String {
    let steps: Vec<_> = object.split(':').collect();
    joined(&steps)
}

fn list_name(list: &str) -> String {
    let steps: Vec<_> = ["list"].into_iter().chain(list.split('.')).collect();
    joined(&steps)
}

fn plain(name: &str, sql: impl Into<String>, kind: Type, names: Names) -> Column {
    Column {
        name: name.to_owned(),
        sql: sql.into(),
        kind,
        labels: names.into(),
        personal: false,
        choice: None,
        added: Vec::new(),
        supplied: None,
        measured: None,
        link: None,
    }
}

impl Column {
    fn to(mut self, table: impl Into<String>, column: &'static str) -> Self {
        self.link = Some(Link {
            table: table.into(),
            column,
            inside: false,
        });
        self
    }

    fn inside(self, table: impl Into<String>) -> Self {
        let mut column = self.to(table, "id");
        if let Some(link) = &mut column.link {
            link.inside = true;
        }
        column
    }
}

/// Those of every record. Its rows in other tables have them too: they change with it.
fn dates(object: &str, row: &str) -> [Column; 3] {
    [
        ("created_at", CREATED),
        ("updated_at", UPDATED),
        ("archived_at", ARCHIVED),
    ]
    .map(|(key, names)| Column {
        choice: Some(format!("{}.{key}", name_of(object))),
        ..plain(key, format!("{row}.\"{key}\""), Type::Moment, names)
    })
}

/// What the modules work out about a record: where it is in a workflow, and for how long, in
/// days, or what its zone says.
fn measured(table: &str, measure: &Measure) -> Column {
    let steps: Vec<_> = measure.key.split('.').collect();
    let name = joined(&steps);
    Column {
        choice: Some(format!("{table}.{name}")),
        name,
        sql: measures::of(&measure.sql, "#r.\"id\""),
        kind: match measure.kind {
            measures::Kind::Step(_) | measures::Kind::Text => Type::Text,
            measures::Kind::Duration | measures::Kind::Number => Type::Number,
            measures::Kind::Flag => Type::Boolean,
        },
        labels: measure.labels.clone(),
        personal: false,
        added: Vec::new(),
        supplied: None,
        measured: Some(measure.key.clone()),
        link: None,
    }
}

/// What the tables are made from.
struct Maker<'a> {
    records: &'a [RecordType],
    stored: StoredFields,
    personal: Personal,
    /// Names of the lists of the company and of the modules, and whether each is a tree.
    lists: HashMap<String, (Labels, bool)>,
    /// What the modules work out, by type of record.
    measures: HashMap<String, Vec<Measure>>,
    made: Vec<Table>,
}

/// The rows that fields are added to.
#[derive(Clone, Copy)]
struct Holder<'a> {
    record: &'a RecordType,
    /// Steps of the name of the table.
    steps: &'a [&'a str],
    /// The table, with those up to the record.
    from: &'a str,
    record_row: &'static str,
    labels: &'a Labels,
    around: &'a [Uuid],
}

/// Every one of them, whoever asks and whatever is exposed.
pub async fn all(tx: &mut TenantTx) -> Result<Vec<Table>> {
    let records = tx.records().await?;
    let lists: Vec<(String, sqlx::types::Json<Labels>, bool)> =
        sqlx::query_as("SELECT key, labels, tree FROM schemas.lists ORDER BY key")
            .fetch_all(tx.conn())
            .await?;
    let mut maker = Maker {
        records: &records,
        stored: StoredFields::read(tx).await?,
        personal: Personal::read(tx).await?,
        lists: lists
            .into_iter()
            .map(|(key, labels, tree)| (key, (labels.0, tree)))
            .collect(),
        measures: measures::all(tx).await?,
        made: Vec::new(),
    };
    for record in records.iter() {
        maker.record(record);
    }
    for relation in crm_relations::types(tx).await? {
        maker.relation(&relation);
    }
    maker.people();
    maker.list_tables();
    let mut tables = maker.made;
    // A link to what is not there is only an identifier.
    let names: HashSet<String> = tables.iter().map(|table| table.name.clone()).collect();
    for column in tables.iter_mut().flat_map(|table| &mut table.columns) {
        if (column.link.as_ref()).is_some_and(|link| !names.contains(&link.table)) {
            column.link = None;
        }
    }
    Ok(tables)
}

impl Maker<'_> {
    fn record(&mut self, record: &RecordType) {
        let object = record.object;
        let name = name_of(object.name);
        let steps: Vec<_> = object.name.split(':').collect();
        let from = format!("{} #r", object.table);
        let labels = record.table.names.into();
        let mut columns = vec![plain("id", "#r.\"id\"", Type::Id, ID)];
        columns.extend(self.supplied(
            record,
            &name,
            object.table,
            record.table.fields,
            object.fields,
            object.links,
        ));
        let holder = Holder {
            record,
            steps: &steps,
            from: &from,
            record_row: "#r",
            labels: &labels,
            around: &[],
        };
        let mut taken: HashSet<String> = columns.iter().map(|one| one.name.clone()).collect();
        taken.extend(dates(object.name, "#r").map(|date| date.name));
        if let Some(properties) = &object.properties {
            let stored = self.stored.of(properties.target, object.table);
            columns.extend(self.added(&holder, &stored, &taken));
        }
        for date in dates(object.name, "#r") {
            if !columns.iter().any(|column| column.name == date.name) {
                columns.push(date);
            }
        }
        let measures = self.measures.get(object.name).into_iter().flatten();
        columns.extend(measures.map(|measure| measured(&name, measure)));
        self.made.push(Table {
            name,
            labels: labels.clone(),
            kind: Kind::Record,
            object: Some(object.name.to_owned()),
            read: record.table.read,
            from: from.clone(),
            record: Some(object.table),
            record_row: "#r",
            columns,
            keys: 1,
            choice: None,
            guard: None,
        });
        for described in record.table.parts {
            let mut parts = object.parts.iter();
            if let Some(part) = parts.find(|part| part.field == described.field) {
                self.part(record, part, described.fields, described.look);
            }
        }
    }

    fn part(&mut self, record: &RecordType, part: &Part, shown: &[Shown], look: PartLook) {
        let object = record.object;
        let steps: Vec<_> = object.name.split(':').chain([part.field]).collect();
        let name = joined(&steps);
        let from = format!(
            "{} #r JOIN {} #o ON #o.\"{}\" = #r.\"{}\"",
            part.table, object.table, object.id, part.owner
        );
        let owner = format!("#r.\"{}\"", part.owner);
        let owner = plain(part.owner, owner, Type::Id, object.names);
        let mut columns = vec![
            plain("id", "#r.\"id\"", Type::Id, ID),
            owner.inside(name_of(object.name)),
        ];
        if let PartLook::Relation { to, .. } = look {
            let other = [Shown::link(to)];
            let mut linked =
                self.supplied(record, &name, part.table, &other, part.columns, part.links);
            // Without it, the row says nothing.
            for column in linked.iter_mut().filter(|column| !column.personal) {
                column.choice = None;
            }
            columns.extend(linked);
        }
        if let PartLook::RowSpecialization { host, column, .. } = look {
            let is = |part: &&Part| part.properties.is_some_and(|one| one.target == host);
            if let Some(host) = object.parts.iter().find(is) {
                let steps: Vec<_> = object.name.split(':').chain([host.field]).collect();
                let row = plain(column, format!("#r.\"{column}\""), Type::Id, host.names);
                columns.push(row.inside(joined(&steps)));
            }
        }
        let shown = shown.iter().filter(|one| {
            let known = columns.iter().any(|column| column.name == one.key);
            !known
        });
        let shown: Vec<_> = shown.copied().collect();
        columns.extend(self.supplied(record, &name, part.table, &shown, part.columns, part.links));
        let labels = look.names().into();
        let holder = Holder {
            record,
            steps: &steps,
            from: &from,
            record_row: "#o",
            labels: &labels,
            around: &[],
        };
        let of_record = dates(object.name, "#o");
        let mut taken: HashSet<String> = columns.iter().map(|one| one.name.clone()).collect();
        taken.extend(of_record.iter().map(|date| date.name.clone()));
        if let Some(properties) = &part.properties {
            let stored = self.stored.of(properties.target, part.table);
            columns.extend(self.added(&holder, &stored, &taken));
        }
        columns.extend(of_record);
        self.made.push(Table {
            name,
            labels: labels.clone(),
            kind: match look {
                PartLook::Relation { .. } => Kind::Relation,
                _ => Kind::Linked,
            },
            object: Some(object.name.to_owned()),
            read: record.table.read,
            from: from.clone(),
            record: Some(object.table),
            record_row: "#o",
            columns,
            keys: 1,
            choice: None,
            guard: None,
        });
    }

    /// The fields that the program gives to the rows of a table.
    fn supplied(
        &self,
        record: &RecordType,
        name: &str,
        table: &str,
        shown: &[Shown],
        told: &[Told],
        links: Links,
    ) -> Vec<Column> {
        let columns = shown.iter().map(|one| {
            let names = told.iter().find(|column| column.key == one.key);
            let labels = names.map_or_else(
                || Labels::in_every_language(one.key),
                |column| column.names.into(),
            );
            let mut sql = format!("#r.\"{}\"", one.key);
            let mut lists = record.lists.iter();
            let list = lists.find(|(of, column, _)| *of == table && *column == one.key);
            let mut link = None;
            let kind = match one.kind {
                FieldKind::Number => Type::Number,
                FieldKind::Boolean => Type::Boolean,
                FieldKind::Date => {
                    sql = format!("({sql})::date");
                    Type::Date
                }
                _ if list.is_some() => {
                    link = list.map(|(_, _, list)| (list_name(list), "key"));
                    Type::Text
                }
                FieldKind::Object => {
                    let mut links = links.iter();
                    let to = links.find(|(column, _)| *column == one.key);
                    link = to.map(|(_, object)| (self.table_of(object), "id"));
                    Type::Id
                }
                _ => Type::Text,
            };
            Column {
                name: one.key.to_owned(),
                sql,
                kind,
                labels,
                personal: self.personal.has(table, one.key),
                choice: Some(format!("{name}.{}", one.key)),
                added: Vec::new(),
                supplied: Some((table.to_owned(), one.key)),
                measured: None,
                link: link.map(|(table, column)| Link {
                    table,
                    column,
                    inside: false,
                }),
            }
        });
        columns.collect()
    }

    fn table_of(&self, object: &str) -> String {
        match object {
            PEOPLE => PEOPLE_TABLE.to_owned(),
            _ => name_of(object),
        }
    }

    /// The fields that the company added to the rows of a table. Those with several values
    /// make tables of their own.
    fn added(
        &mut self,
        holder: &Holder<'_>,
        stored: &[Stored],
        taken: &HashSet<String>,
    ) -> Vec<Column> {
        let table = joined(holder.steps);
        let mut columns = Vec::new();
        for Stored { field, place } in stored {
            let name = match taken.contains(&field.key) {
                true => joined(&["extended", &field.key]),
                false => field.key.clone(),
            };
            let choice = format!("{table}.{name}");
            let added = [holder.around, &[field.id]].concat();
            match place {
                StoredIn::Column(column) => {
                    let sql = format!("#r.\"{column}\"");
                    // Everywhere: a filter or an order would tell the whole value too.
                    let sql = match field.shown() {
                        Some(shown) => masks::mask_sql(&sql, shown),
                        None => sql,
                    };
                    columns.push(self.field(field, name, sql, choice, added));
                }
                StoredIn::Values(inner) => {
                    let steps = [holder.steps, &[&name, "values"]].concat();
                    let (from, above) = self.inner(holder, inner);
                    let mut value = self.field(
                        field,
                        "value".to_owned(),
                        "#r.\"value\"".into(),
                        choice.clone(),
                        added,
                    );
                    value.labels = VALUE.into();
                    let mut found = vec![
                        above,
                        plain("position", "#r.\"position\"", Type::Integer, RANK),
                        value,
                    ];
                    found.extend(dates(holder.record.object.name, "#o"));
                    self.made.push(Table {
                        name: joined(&steps),
                        labels: within(holder.labels, &field.labels),
                        kind: Kind::Values,
                        object: Some(holder.record.object.name.to_owned()),
                        read: holder.record.table.read,
                        from,
                        record: Some(holder.record.object.table),
                        record_row: "#o",
                        columns: found,
                        keys: 2,
                        choice: Some((choice, field.labels.clone())),
                        guard: None,
                    });
                }
                StoredIn::Group(inner, fields) => {
                    let steps = [holder.steps, &[&name, "group"]].concat();
                    let (from, above) = self.inner(holder, inner);
                    let labels = within(holder.labels, &field.labels);
                    let of_record = dates(holder.record.object.name, "#o");
                    let mut found = vec![
                        plain("id", "#r.\"id\"", Type::Id, ID),
                        above,
                        plain("position", "#r.\"position\"", Type::Integer, RANK),
                    ];
                    let taken = found.iter().chain(&of_record);
                    let taken = taken.map(|column| column.name.clone()).collect();
                    let inside = Holder {
                        steps: &steps,
                        from: &from,
                        record_row: "#o",
                        labels: &labels,
                        around: &added,
                        ..*holder
                    };
                    found.extend(self.added(&inside, fields, &taken));
                    found.extend(of_record);
                    self.made.push(Table {
                        name: joined(&steps),
                        labels: labels.clone(),
                        kind: Kind::Linked,
                        object: Some(holder.record.object.name.to_owned()),
                        read: holder.record.table.read,
                        from: from.clone(),
                        record: Some(holder.record.object.table),
                        record_row: "#o",
                        columns: found,
                        keys: 1,
                        choice: None,
                        guard: None,
                    });
                }
            }
        }
        columns
    }

    /// A table whose rows belong to those of another: where it is read from, and the column
    /// that leads there.
    fn inner(&self, holder: &Holder<'_>, table: &str) -> (String, Column) {
        let Holder { record, steps, .. } = holder;
        let depth = steps.len();
        // That of the record keeps its name.
        let above = match holder.record_row {
            "#r" => "#o".to_owned(),
            _ => format!("#p{depth}"),
        };
        let around = holder.from.replace("#r", &above);
        let on = format!("ON {above}.\"id\" = #r.\"parent_id\"");
        // `a JOIN b ON …` becomes `t JOIN a ON … JOIN b ON …`.
        let from = match around.split_once(" JOIN ") {
            None => format!("{table} #r JOIN {around} {on}"),
            Some((first, others)) => format!("{table} #r JOIN {first} {on} JOIN {others}"),
        };
        let one = match holder.record_row {
            "#r" => record.object.names.into(),
            _ => holder.labels.clone(),
        };
        let mut column = plain("parent_id", "#r.\"parent_id\"", Type::Id, ID);
        column.labels = one;
        (from, column.inside(joined(steps)))
    }

    fn field(
        &self,
        field: &Field,
        name: String,
        sql: String,
        choice: String,
        added: Vec<Uuid>,
    ) -> Column {
        let mut link = None;
        // The teams have no table of their own here: only their name is of any use.
        let is_team = field.names() == Some(Named::Team);
        let sql = match field.field_type {
            _ if is_team => format!("(SELECT g.name FROM kernel.teams g WHERE g.id = {sql})"),
            // What it holds stays here.
            FieldType::File => format!("(SELECT f.name FROM kernel.files f WHERE f.id = {sql})"),
            _ => sql,
        };
        let kind = match field.field_type {
            FieldType::Number => Type::Number,
            FieldType::Boolean => Type::Boolean,
            FieldType::Date => Type::Date,
            FieldType::Link if is_team => Type::Text,
            FieldType::Link if field.names().is_some() => {
                link = Some((PEOPLE_TABLE.to_owned(), "id"));
                Type::Id
            }
            FieldType::Link => {
                let target = field.target.as_deref();
                let mut records = self.records.iter();
                let to = records.find(|record| {
                    let properties = record.object.properties.as_ref();
                    properties.map(|properties| properties.target) == target
                });
                link = to.map(|record| (name_of(record.object.name), "id"));
                Type::Id
            }
            FieldType::List => {
                link = (field.list.as_deref()).map(|list| (list_name(list), "key"));
                Type::Text
            }
            FieldType::Text | FieldType::File | FieldType::Object => Type::Text,
        };
        Column {
            name,
            sql,
            kind,
            labels: field.labels.clone(),
            personal: self.personal.has_added(field.id),
            choice: Some(choice),
            added,
            supplied: None,
            measured: None,
            link: link.map(|(table, column)| Link {
                table,
                column,
                inside: false,
            }),
        }
    }

    /// One that the company made between two types of record: read with the first one.
    fn relation(&mut self, relation: &crm_relations::Type) {
        let object = |name: &str| self.records.iter().find(|one| one.object.name == name);
        let (Some(source), Some(target)) = (object(&relation.source), object(&relation.target))
        else {
            return;
        };
        let middle = relation.middle.as_deref().and_then(object);
        let mut columns = vec![plain("id", "#r.\"id\"", Type::Id, ID)];
        let ends = [
            ("source_id", Some(source)),
            ("target_id", Some(target)),
            ("middle_id", middle),
        ];
        for (key, record) in ends {
            if let Some(record) = record {
                let column = plain(key, format!("#r.\"{key}\""), Type::Id, record.object.names);
                columns.push(column.to(name_of(record.object.name), "id"));
            }
        }
        let [created, updated, _] = dates(source.object.name, "#r");
        columns.extend([created, updated]);
        self.made.push(Table {
            name: joined(&["relation", &relation.module, &relation.key]),
            labels: relation.labels.clone(),
            kind: Kind::Relation,
            object: Some(source.object.name.to_owned()),
            read: source.table.read,
            from: format!(
                "relations.relations #r JOIN {} #o ON #o.\"id\" = #r.\"source_id\"
                 AND #r.\"type_id\" = '{}'",
                source.object.table, relation.id
            ),
            record: Some(source.object.table),
            record_row: "#o",
            columns,
            keys: 1,
            choice: None,
            guard: None,
        });
    }

    fn people(&mut self) {
        let (table, key) = MEMBER[0];
        let choice = |key: &str| Some(format!("{PEOPLE_TABLE}.{key}"));
        let columns = vec![
            plain("id", "#r.\"user_id\"", Type::Id, ID),
            Column {
                personal: self.personal.has(table, key),
                supplied: Some((table.to_owned(), key)),
                measured: None,
                choice: choice("name"),
                ..plain("name", "#r.\"name\"", Type::Text, NAME)
            },
            Column {
                choice: choice("active"),
                ..plain("active", "#r.\"active\"", Type::Boolean, ACTIVE)
            },
            Column {
                choice: choice("created_at"),
                ..plain("created_at", "#r.\"created_at\"", Type::Moment, CREATED)
            },
        ];
        self.made.push(Table {
            name: PEOPLE_TABLE.to_owned(),
            labels: PEOPLE_NAMES.into(),
            kind: Kind::Record,
            object: Some(PEOPLE.to_owned()),
            read: Permission::Member,
            from: "kernel.members #r".to_owned(),
            record: None,
            record_row: "#r",
            columns,
            keys: 1,
            choice: None,
            guard: None,
        });
    }

    /// The lists, whose values the other tables only have the key of.
    fn list_tables(&mut self) {
        let mut lists: Vec<_> = self.lists.iter().collect();
        lists.sort_by_key(|(key, _)| *key);
        for (key, (labels, tree)) in lists {
            let name = list_name(key);
            let mut columns = vec![plain("key", "#r.\"key\"", Type::Text, KEY)];
            for language in Language::ALL {
                let code = language.code();
                let mut column = plain(
                    &format!("name_{code}"),
                    format!("(#r.\"labels\" ->> '{code}')"),
                    Type::Text,
                    NAME,
                );
                column.labels = Labels::in_each(|shown| {
                    format!("{} ({})", NAME.get(shown), language.names().get(shown))
                });
                columns.push(column);
            }
            if *tree {
                let above = "(SELECT #a.\"key\" FROM schemas.list_values #a
                              WHERE #a.\"id\" = #r.\"parent_id\")";
                let above = plain("parent_key", above, Type::Text, PARENT_VALUE);
                columns.push(above.to(&name, "key"));
            }
            columns.push(plain("position", "#r.\"position\"", Type::Integer, RANK));
            let archived = "#r.\"archived_at\"";
            columns.push(plain("archived_at", archived, Type::Moment, ARCHIVED));
            self.made.push(Table {
                name,
                labels: labels.clone(),
                kind: Kind::List,
                object: None,
                read: Permission::Member,
                from: format!(
                    "(SELECT * FROM schemas.list_values WHERE list = '{}') #r",
                    key.replace('\'', "''")
                ),
                record: None,
                record_row: "#r",
                columns,
                keys: 1,
                choice: None,
                guard: None,
            });
        }
    }
}

/// « Comptes › Tags », in every language that one of them has.
pub fn within(table: &Labels, field: &Labels) -> Labels {
    Labels::in_each(|language| {
        let of = |labels: &Labels| {
            let any = labels.iter().next().map_or("", |(_, name)| name);
            labels.get(language).unwrap_or(any).to_owned()
        };
        format!("{} › {}", of(table), of(field))
    })
}

/// One to write queries for. It has no column `secret`, that is not exposed.
#[cfg(test)]
pub fn sample() -> Table {
    let column = |name: &str, kind| plain(name, format!("#r.\"{name}\""), kind, NAME);
    Table {
        name: "account".to_owned(),
        labels: NAME.into(),
        kind: Kind::Record,
        object: Some("account".to_owned()),
        read: Permission::Member,
        from: "accounts.accounts #r".to_owned(),
        record: None,
        record_row: "#r",
        columns: vec![
            column("id", Type::Id),
            column("name", Type::Text),
            column("size", Type::Number),
            column("updated_at", Type::Moment),
            column("group_id", Type::Id).to("account", "id"),
        ],
        keys: 1,
        choice: None,
        guard: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_ways_never_make_the_same_name() {
        assert_eq!(name_of("account"), "account");
        assert_eq!(name_of("m_sales:deal"), "m_sales__deal");
        assert_eq!(
            list_name("accounts.industries"),
            "list__accounts__industries"
        );
        let (a, b) = (joined(&["m_a__b", "c"]), joined(&["m_a", "b__c"]));
        assert_ne!(a, b);
        assert!(a.starts_with("m_a__b__c_") && b.starts_with("m_a__b__c_"));
        let long = "x".repeat(60);
        let (a, b) = ([long.as_str(), &long, "a"], [long.as_str(), &long, "b"]);
        assert!(joined(&a).len() <= MAX_NAME && joined(&a) != joined(&b));
    }
}
