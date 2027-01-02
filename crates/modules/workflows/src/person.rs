//! The person who makes a passage: presses the button, moves the card, or does what has the
//! record advance. An action can be given them, or what is known of them, as it is given a
//! field of a record: `person.fields.id`.
//!
//! Nobody does when time is over, when another program asks, or once the person left. Then
//! a field keeps its value, and a text has what is written for an empty hole.

use std::sync::LazyLock;

use crm_guards::{Information, Kind, Place};
use crm_kernel::culture::Names;
use crm_kernel::{Result, TenantTx, auth, events};
use crm_presets::Fill;
use crm_services::{Field, FieldKind};
use serde_json::Value;
use uuid::Uuid;

use crate::composing::holes;
use crate::model::copied;
use crate::objects::{INSTANCE, RUN};

/// The place, among those of a value.
pub const PERSON: &str = "person";

/// Each with the kind of field that it goes in, then that of the hole that shows it.
const FACTS: [(&str, Names, FieldKind, Kind); 5] = [
    (
        "id",
        Names::new(
            "Cette personne",
            "This person",
            "Esta persona",
            "Diese Person",
            "Questa persona",
        ),
        FieldKind::Member,
        Kind::Person,
    ),
    (
        "name",
        Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
        FieldKind::Text,
        Kind::Text,
    ),
    (
        "email",
        Names::new("E-mail", "Email", "Correo electrónico", "E-Mail", "E-mail"),
        FieldKind::Text,
        Kind::Text,
    ),
    (
        "team",
        Names::new(
            "Nom de son équipe",
            "Name of their team",
            "Nombre de su equipo",
            "Name ihres Teams",
            "Nome del suo team",
        ),
        FieldKind::Text,
        Kind::Text,
    ),
    (
        "team_id",
        Names::new(
            "Son équipe",
            "Their team",
            "Su equipo",
            "Ihr Team",
            "Il suo team",
        ),
        FieldKind::Team,
        Kind::Team,
    ),
];

static INFORMATION: LazyLock<Vec<Information>> = LazyLock::new(|| {
    let facts = FACTS.into_iter();
    let all = facts.map(|(key, names, _, kind)| Information {
        key: key.to_owned(),
        labels: names.into(),
        kind,
        list: None,
        choices: crm_kernel::structure::Choices::NONE,
        archived: false,
        property: None,
        of_link: false,
        place: Place::Column(key.to_owned()),
    });
    all.collect()
});

/// What a hole can show of them. A team is told by its name.
pub fn information(key: &str) -> Option<&'static Information> {
    let mut all = INFORMATION.iter().filter(|one| one.kind != Kind::Team);
    all.find(|one| one.key == key)
}

/// What a field can be given, as a record has its own.
pub fn fields() -> Vec<Field> {
    let facts = FACTS.into_iter();
    facts
        .map(|(key, names, kind, _)| Field::new(key, names, kind))
        .collect()
}

/// Whether a value comes from them.
pub fn is_read(fill: &Fill) -> bool {
    let reads = |source: &str| copied(source).is_some_and(|(place, _)| place == PERSON);
    match fill {
        Fill::Copy { source } => reads(source),
        _ => holes(fill).any(|(_, hole)| reads(&hole.source)),
    }
}

/// What is known of them now.
pub async fn told(tx: &mut TenantTx, person: Uuid, key: &str) -> Result<Option<Value>> {
    let Some(known) = auth::member(tx, person).await? else {
        return Ok(None);
    };
    Ok(match key {
        "id" => Some(known.id.to_string()),
        "name" => Some(known.name),
        "email" => Some(known.email),
        "team" => known.team,
        "team_id" => known.team_id.map(|id| id.to_string()),
        _ => None,
    }
    .map(Value::from))
}

/// Who is behind an event: whoever did it, or whoever made the passage that it comes from.
pub async fn behind(tx: &mut TenantTx, event: Uuid) -> Result<Option<Uuid>> {
    for one in events::lineage(tx, event).await? {
        if !one.reacts {
            return Ok(one.person);
        }
        // Time may have done it, whoever was there before: only the passage knows.
        let history = match one.kind.split_once('.') {
            Some((INSTANCE, _)) => "workflows.instances_history",
            Some((RUN, _)) => "workflows.runs_history",
            _ => continue,
        };
        let sql = format!(
            "SELECT (data ->> 'person_id')::uuid FROM {history}
             WHERE row_id = $1 AND tracking_id <= $2 ORDER BY tracking_id DESC LIMIT 1"
        );
        let person: Option<Option<Uuid>> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .bind(one.object_id)
            .bind(one.tracking_id)
            .fetch_optional(tx.conn())
            .await?;
        return Ok(person.flatten());
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hole_shows_the_person_by_their_name_and_a_field_takes_them() {
        assert_eq!(information("id").map(|one| one.kind), Some(Kind::Person));
        assert_eq!(information("team").map(|one| one.kind), Some(Kind::Text));
        // The id of a team says nothing to anyone.
        assert!(information("team_id").is_none());
        assert!(information("password").is_none());
        let kinds: Vec<_> = fields()
            .into_iter()
            .map(|one| (one.key, one.kind))
            .collect();
        assert!(kinds.contains(&("id".to_owned(), FieldKind::Member)));
        assert!(kinds.contains(&("team_id".to_owned(), FieldKind::Team)));
    }
}
