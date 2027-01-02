//! What is shown of a record before it is opened: its first fields that have something, as the
//! head of its page and its list have them. Nobody has to choose them.

use chrono::{DateTime, Utc};
use crm_kernel::views::{self, Asked, Column, Kind, Page};
use crm_kernel::{Error, Result, TenantTx};
use crm_schemas::{AskedRecords, record_fields, records_seen};
use crm_views::{Teller, Words};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

/// How many fields are told.
const TOLD: usize = 8;

/// A record that is not opened yet.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Preview {
    pub object: String,
    /// Name of its type.
    pub of_type: String,
    pub id: Uuid,
    pub name: String,
    pub fields: Vec<PreviewField>,
    pub updated_at: DateTime<Utc>,
    pub archived: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct PreviewField {
    pub label: String,
    pub kind: PreviewKind,
    /// At least one.
    pub values: Vec<String>,
}

/// How the values are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PreviewKind {
    Text,
    Number,
    Date,
    Moment,
    /// « true » or « false ».
    Boolean,
}

fn kind_of(kind: &Kind) -> PreviewKind {
    match kind {
        Kind::Number | Kind::Duration => PreviewKind::Number,
        Kind::Date => PreviewKind::Date,
        Kind::Moment => PreviewKind::Moment,
        Kind::Boolean => PreviewKind::Boolean,
        _ => PreviewKind::Text,
    }
}

/// A value as the teller gives it. None if it has no name for whoever asks.
fn text_of(value: &Value) -> Option<String> {
    let text = match value {
        Value::String(text) => text.trim().to_owned(),
        Value::Number(_) | Value::Bool(_) => value.to_string(),
        Value::Object(named) => {
            let name = named.get("text").or_else(|| named.get("name"));
            name?.as_str()?.to_owned()
        }
        Value::Null | Value::Array(_) => return None,
    };
    (!text.is_empty()).then_some(text)
}

/// What is told of a column, if it has something.
fn field(label: String, column: &Column, value: &Value) -> Option<PreviewField> {
    let text = |value: &Value| match &column.kind {
        Kind::Raw => None,
        // « Dupont SA, Buyer ».
        Kind::Group(columns) => {
            let parts = columns
                .iter()
                .filter_map(|one| text_of(value.get(&one.key)?));
            let parts: Vec<String> = parts.collect();
            (!parts.is_empty()).then(|| parts.join(", "))
        }
        _ => text_of(value),
    };
    let values: Vec<String> = match value {
        Value::Array(values) => values.iter().filter_map(text).collect(),
        one => text(one).into_iter().collect(),
    };
    (!values.is_empty()).then(|| PreviewField {
        label,
        kind: kind_of(&column.kind),
        values,
    })
}

/// Not found if whoever asks does not see the record.
pub async fn of(tx: &mut TenantTx, words: Words, object: &str, id: Uuid) -> Result<Preview> {
    let record = views::record(tx, object).await?;
    let seen = records_seen(tx, &record, AskedRecords::Ids(&[id])).await?;
    let archived = seen.first().ok_or(Error::NotFound)?.archived;
    let sheet = views::sheet(tx, object, id).await?;
    let listing = views::listing(tx, object).await?;
    let asked = Asked {
        only: Some(id),
        archived,
        page: Page {
            limit: 1,
            offset: 0,
        },
        ..Asked::default()
    };
    let mut values = sheet.values;
    for line in views::lines(tx, object, &asked).await?.lines {
        values.extend(line.values);
    }
    // First what its page begins with, then what its list shows, then what the company added.
    let mut columns = listing.head;
    let mut add = |more: Vec<Column>| {
        for column in more {
            if !columns.iter().any(|one| one.key == column.key) {
                columns.push(column);
            }
        }
    };
    add(listing.columns);
    let (_, definition) = record_fields(tx, &record).await?;
    let own = record.own();
    add(crm_schemas::columns(tx, definition.as_ref(), &own).await?);
    let (added, _) = crm_schemas::values_with_masked(tx, &record, id).await?;
    values.extend(crm_schemas::named_values(&own, added));
    // These are told apart.
    columns.retain(|one| !["name", "created_at", "updated_at"].contains(&one.key.as_str()));

    let language = words.language;
    let mut teller = Teller::new(words, &[]);
    let known = columns.iter();
    let known: Vec<_> = known
        .filter_map(|column| Some((column, values.get(&column.key)?)))
        .collect();
    teller.learn(tx, &known).await?;
    let fields = known.iter().filter_map(|(column, value)| {
        let told = field(teller.title(column), column, &teller.tell(column, value))?;
        // Its name is above.
        (told.values != [sheet.name.as_str()]).then_some(told)
    });
    let fields = fields.take(TOLD).collect();
    Ok(Preview {
        object: object.to_owned(),
        of_type: record.object.names.get(language).to_owned(),
        id,
        name: sheet.name,
        fields,
        updated_at: sheet.updated_at,
        archived,
    })
}

#[cfg(test)]
mod tests {
    use crm_kernel::culture::Names;
    use serde_json::json;

    use super::*;

    const NAME: Names = Names::new("Nom", "Name", "Nombre", "Name", "Nome");

    fn values(kind: Kind, value: &Value) -> Option<Vec<String>> {
        let column = Column::new("name", NAME, kind);
        field("Name".to_owned(), &column, value).map(|one| one.values)
    }

    #[test]
    fn only_what_has_something_is_told() {
        assert_eq!(
            values(Kind::Text, &json!("Lyon")),
            Some(vec!["Lyon".into()])
        );
        assert_eq!(values(Kind::Text, &json!("  ")), None);
        assert_eq!(values(Kind::Text, &Value::Null), None);
        let hidden = json!({ "key": "1", "name": null, "view": null });
        assert_eq!(values(Kind::Record("account".into()), &hidden), None);
        let of_each = Kind::Group(vec![
            Column::new("account_id", NAME, Kind::Record("account".into())),
            Column::new("job_title", NAME, Kind::Text),
        ]);
        let accounts = json!([{ "account_id": { "key": "1", "name": "Quai" }, "job_title": "Buyer" },
            { "account_id": null, "job_title": null }]);
        assert_eq!(values(of_each, &accounts), Some(vec!["Quai, Buyer".into()]));
        let steps = json!([{ "key": "new", "text": "New" }, { "key": "won", "text": "Won" }]);
        let told = values(Kind::List("steps".into()), &steps);
        assert_eq!(told, Some(vec!["New".into(), "Won".into()]));
    }
}
