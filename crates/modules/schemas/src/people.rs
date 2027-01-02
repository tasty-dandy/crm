//! What tenants keep of someone who is being anonymised: the properties that they added to
//! the contacts, and the values of the events that they made. Each field says whether it
//! tells who someone is: see [`Field::personal`].

use std::collections::HashMap;

use crm_kernel::people::{Person, texts};
use crm_kernel::{Result, TenantTx};
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use uuid::Uuid;

use crate::structure::Storage;
use crate::{Field, FieldType, Table, business, personal, store};

/// The properties of a table, archived ones included, each with whether it tells who
/// someone is. A group is emptied as a whole: one field inside it is enough.
async fn fields(tx: &mut TenantTx, table: &Table) -> Result<Vec<(Field, bool)>> {
    let Some(schema) = store::id_for_target(tx, table.target).await? else {
        return Ok(Vec::new());
    };
    let all = store::all_fields(tx).await?;
    let own = all.iter().filter(|field| field.schema_id == schema);
    Ok(own
        .map(|field| (field.clone(), personal::tells(&all, field)))
        .collect())
}

// The names of the tables and of the columns only come from the code, or were checked when
// the fields were made.
impl Table {
    fn owner_key(&self) -> &'static str {
        self.owner.as_ref().map_or("id", |owner| owner.key)
    }

    /// Empties the properties of this person that tell who they are, in the rows that are
    /// theirs, and these columns, that the table has of its own.
    pub async fn empty(&self, tx: &mut TenantTx, person: Uuid, own: &[&str]) -> Result<()> {
        self.hold(tx).await?;
        let (name, owner) = (self.name, self.owner_key());
        let mut columns: Vec<String> = own.iter().map(|one| (*one).to_owned()).collect();
        let fields = fields(tx, self).await?.into_iter();
        for (field, _) in fields.filter(|(_, personal)| *personal) {
            let Some(column) = field.column_name.clone() else {
                continue;
            };
            if Storage::of(&field) == Storage::Column {
                columns.push(column);
                continue;
            }
            let Some((module, _)) = name.split_once('.') else {
                continue;
            };
            let sql = format!(
                "DELETE FROM {module}.\"{column}\" t USING {name} r
                 WHERE r.id = t.parent_id AND r.\"{owner}\" = $1"
            );
            sqlx::query(AssertSqlSafe(sql))
                .bind(person)
                .execute(tx.conn())
                .await?;
        }
        if columns.is_empty() {
            return Ok(());
        }
        let each = |what: &str, between| {
            let all = columns.iter().map(|column| format!("\"{column}\" {what}"));
            all.collect::<Vec<_>>().join(between)
        };
        let sql = format!(
            "UPDATE {name} SET {} WHERE \"{owner}\" = $1 AND ({})",
            each("= NULL", ", "),
            each("IS NOT NULL", " OR ")
        );
        sqlx::query(AssertSqlSafe(sql))
            .bind(person)
            .execute(tx.conn())
            .await?;
        Ok(())
    }

    /// Empties the past of the rows of this person: only these columns stay, and the
    /// properties that do not tell who someone is. What nobody knows any more, such as a
    /// property deleted since, goes too. `instead`: what a column that is never empty
    /// becomes.
    pub async fn empty_past(
        &self,
        tx: &mut TenantTx,
        person: Uuid,
        own: &[&str],
        instead: &Map<String, Value>,
    ) -> Result<()> {
        let fields = fields(tx, self).await?.into_iter();
        let fields = fields.filter(|(_, personal)| !personal);
        let kept: Vec<String> = fields
            .filter_map(|(field, _)| field.column_name)
            .chain(own.iter().map(|one| (*one).to_owned()))
            .collect();
        sqlx::query("SELECT kernel.empty_past($1, $2, $3, $4, $5)")
            .bind(self.name)
            .bind(self.owner_key())
            .bind(person)
            .bind(kept)
            .bind(Json(instead))
            .execute(tx.conn())
            .await?;
        Ok(())
    }
}

/// What the rows of a record ever said of the person whom it is about.
#[derive(Debug, Default)]
pub struct Said {
    /// Every value, as a text.
    pub texts: Vec<String>,
    /// Those that could be a name.
    pub names: Vec<String>,
}

/// Longer than any name.
const LONGEST: usize = 60;

fn is_name(text: &str) -> bool {
    text.chars().any(char::is_alphabetic)
        && text.chars().count() <= LONGEST
        && !text.chars().any(|one| one.is_numeric() || one == '@')
}

impl Table {
    /// Adds what the properties that tell who someone is ever had in the rows of this record,
    /// today included, and these columns, that the table has of its own. What nobody knows any
    /// more, such as a property deleted since, could too. `never`: the other columns.
    pub async fn said(
        &self,
        tx: &mut TenantTx,
        record: Uuid,
        (own, never): (&[&str], &[&str]),
        said: &mut Said,
    ) -> Result<()> {
        let fields = fields(tx, self).await?;
        let place = match self.owner {
            None => "row_id = $1::uuid".to_owned(),
            Some(_) => format!("data ->> '{}' = $1", self.owner_key()),
        };
        let past: Vec<Json<Map<String, Value>>> = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT data FROM {}_history WHERE {place}",
            self.name
        )))
        .bind(record.to_string())
        .fetch_all(tx.conn())
        .await?;
        for (key, value) in past.iter().flat_map(|Json(row)| row) {
            let key = key.as_str();
            let mut known = fields.iter();
            let known = known.find(|(field, _)| field.column_name.as_deref() == Some(key));
            let (personal, called) = match known {
                Some((field, personal)) => (*personal, field.field_type == FieldType::Text),
                None if own.contains(&key) => (true, true),
                None => (!never.contains(&key), false),
            };
            if !personal {
                continue;
            }
            let start = said.texts.len();
            texts(value, &mut said.texts);
            if called {
                let names = said.texts[start..].iter().filter(|text| is_name(text));
                said.names.extend(names.cloned());
            }
        }
        for all in [&mut said.texts, &mut said.names] {
            all.sort();
            all.dedup();
        }
        Ok(())
    }
}

#[derive(sqlx::FromRow)]
struct Sent {
    uid: Uuid,
    kind: String,
    values: Json<Map<String, Value>>,
    /// Keys of the values that speak of the person.
    speaking: Vec<String>,
}

/// Empties the values of the events of the tenant about someone: those sent from their
/// record, that lead to it, or that have one of their e-mails or phones.
pub async fn empty_events(tx: &mut TenantTx, person: &Person) -> Result<()> {
    let found: Vec<Sent> = sqlx::query_as(
        "SELECT e.uid, e.kind, e.payload -> 'values' AS values, s.speaking
         FROM kernel.events e, LATERAL (
             SELECT COALESCE(array_agg(key), '{}') AS speaking
             FROM jsonb_each(e.payload -> 'values')
             WHERE value = to_jsonb($1::text) OR kernel.speaks_of(value, $2, $3)) s
         WHERE e.object_type = 'event' AND (e.entity_id = $1 OR s.speaking <> '{}')",
    )
    .bind(person.id)
    .bind(&person.emails)
    .bind(&person.phones)
    .fetch_all(tx.conn())
    .await?;
    if found.is_empty() {
        return Ok(());
    }
    let targets = store::fields_by_target(tx).await?.into_iter();
    let fields: HashMap<String, Vec<Field>> = targets
        .filter_map(|(target, fields)| Some((business::event_in(&target)?.to_owned(), fields)))
        .collect();
    for event in found {
        let known = business::key_of(&event.kind).and_then(|key| fields.get(key));
        let emptied = emptied(
            known.map_or(&[][..], Vec::as_slice),
            &event.values,
            &event.speaking,
            person.id,
        );
        if emptied.is_empty() {
            continue;
        }
        sqlx::query("SELECT kernel.empty_event($1, $2)")
            .bind(event.uid)
            .bind(emptied)
            .execute(tx.conn())
            .await?;
    }
    Ok(())
}

/// Keys of the values to empty. Of a field that is not there any more, nobody knows what it
/// said. One that leads to the record of the person says nothing by itself.
fn emptied(
    fields: &[Field],
    values: &Map<String, Value>,
    speaking: &[String],
    person: Uuid,
) -> Vec<String> {
    let person = person.to_string();
    let keys = values.iter().filter(|(key, value)| {
        if value.as_str() == Some(&person) {
            return false;
        }
        let field = fields.iter().find(|field| field.key == **key);
        speaking.contains(key) || field.is_none_or(|field| field.personal)
    });
    keys.map(|(key, _)| key.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crm_kernel::culture::Labels;
    use serde_json::json;

    fn field(key: &str, personal: bool) -> Field {
        Field {
            id: Uuid::nil(),
            schema_id: Uuid::nil(),
            key: key.to_owned(),
            column_name: None,
            labels: Labels::default(),
            field_type: FieldType::Text,
            format: None,
            personal,
            searchable: false,
            masked: false,
            visible_characters: 4,
            seen_by: Vec::new(),
            needs_approval: false,
            approvers: Vec::new(),
            among_team: None,
            opens_record: false,
            tells_history: false,
            only_one: false,
            always_one: false,
            multiple: false,
            required: false,
            list: None,
            target: None,
            norm: None,
            minimum: None,
            maximum: None,
            guard: None,
            search_guard: None,
            accepts: None,
            max_size: None,
            nested_schema_id: None,
            formula: None,
            numbering: None,
            position: 0,
            archived_at: None,
        }
    }

    #[test]
    fn an_event_only_keeps_what_tells_nobody() {
        let person = Uuid::max();
        let values = json!({
            "email": "julie@example.com", "amount": 12, "note": "06 12 34 56 78",
            "former": "Julie", "contact": person,
        });
        let fields = [
            field("email", true),
            field("amount", false),
            field("note", false),
            field("contact", true),
        ];
        let speaking = ["email".to_owned(), "note".to_owned(), "contact".to_owned()];
        let values = values.as_object().unwrap();
        let mut all = emptied(&fields, values, &speaking, person);
        all.sort();
        assert_eq!(all, ["email", "former", "note"]);
    }
}
