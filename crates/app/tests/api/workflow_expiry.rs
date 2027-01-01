//! A record that stays too long at a step leaves it by itself.

use chrono::{DateTime, TimeDelta, Utc};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::open;
use crate::common::{Client, db, inside};
use crate::copies::named;
use crate::objects::{close, id};
use crate::removal::apply;
use crate::workflow_actions::{
    SUPPORT, TICKET, TICKETS, account, at, button, copy, create, followed, labels, made, names,
    passages, press, ready, save, settle, step,
};

const INSTALLATION: &str = "/workflows/support/installation";

fn expiring(days: i64, to: &str) -> Value {
    json!({ "after": { "amount": days, "unit": "day" }, "to": to })
}

/// « En attente » expires to « Fermé », where a ticket is made.
fn waiting(days: i64) -> Value {
    let mut waiting = step(
        "waiting",
        "En attente",
        json!([button("Reprendre", "running")]),
    );
    waiting["expiration"] = expiring(days, "closed");
    let mut closed = step("closed", "Fermé", json!([]));
    let folder = json!({ "extended.folder": copy("record.extended.folder") });
    closed["actions"] = json!([create("bill", TICKET, "Classer", folder)]);
    json!({ "key": "installation", "labels": labels("Installation"), "object": "account",
        "definition": { "starts": [{ "event": "account.created" }], "steps": [
            waiting,
            step("running", "En cours", json!([button("Attendre", "waiting")])),
            closed,
        ] } })
}

/// All that is to come is due.
async fn later(company: &PgPool) {
    for table in ["kernel.reminders", "workflows.timers"] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE {table} SET due_at = now()"
        )))
        .execute(company)
        .await
        .unwrap();
    }
}

async fn coming(client: &Client) -> Vec<Value> {
    let coming = client.ok("GET", "/events/coming", Value::Null).await;
    coming["items"].as_array().unwrap().clone()
}

async fn kinds(client: &Client, account: &str) -> Vec<String> {
    let passages = passages(client, &format!("/accounts/{account}")).await;
    passages.into_iter().map(|(kind, ..)| kind).collect()
}

#[sqlx::test(migrations = false)]
async fn a_record_leaves_a_step_that_expires(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    recette.ok("POST", SUPPORT, waiting(15)).await;
    close(&recette).await;
    let acme = account(&recette, "ACME", Some("D-7")).await;
    settle(&db).await;

    // When, and where to: on the record, and among all that is to come.
    let shown = followed(&recette, "account", &acme).await;
    let one = &shown["workflows"][0];
    assert_eq!(one["ended_at"], Value::Null);
    assert_eq!(one["expires"]["to"], labels("Fermé"));
    let day = |value: &Value| -> DateTime<Utc> { value.as_str().unwrap().parse().unwrap() };
    let after = day(&one["expires"]["at"]) - day(&one["entered_at"]);
    // An hour more or less if the clocks change meanwhile.
    assert!((after - TimeDelta::days(15)).abs() <= TimeDelta::hours(1));
    let planned = coming(&recette).await;
    assert_eq!(planned.len(), 1);
    assert_eq!(planned[0]["event"], "workflow_instance.expiring");
    assert_eq!(planned[0]["object_id"], *acme);
    assert_eq!(planned[0]["setting"], "workflow");
    assert_eq!(planned[0]["labels"], labels("Installation"));
    let details = json!({ "kind": "expiration", "step": labels("En attente"), "to": labels("Fermé"),
                          "after": { "amount": 15, "unit": "day" } });
    assert_eq!(planned[0]["details"], details);

    let company = inside(&pool, "Recette").await;
    later(&company).await;
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "closed");
    assert_eq!(names(&made(&recette, TICKETS).await), ["Classer"]);
    let (kind, last, _) = passages(&recette, &format!("/accounts/{acme}"))
        .await
        .into_iter()
        .find(|(kind, ..)| kind == "advanced")
        .unwrap();
    assert_eq!(kind, "advanced");
    let by = json!({ "kind": "expired", "after": { "amount": 15, "unit": "day" } });
    assert_eq!(last["by"], by);
    assert!(coming(&recette).await.is_empty());
}

#[sqlx::test(migrations = false)]
async fn leaving_it_before_takes_this_away(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    recette.ok("POST", SUPPORT, waiting(15)).await;
    close(&recette).await;
    let company = inside(&pool, "Recette").await;
    let acme = account(&recette, "ACME", Some("D-7")).await;
    settle(&db).await;

    // It is due, and someone presses the button first.
    later(&company).await;
    assert_eq!(press(&recette, &acme, 0).await.0, 204);
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "running");
    let shown = followed(&recette, "account", &acme).await;
    assert_eq!(shown["workflows"][0]["expires"], Value::Null);
    assert!(coming(&recette).await.is_empty());

    // Back there, it counts again from then. Then the time comes first.
    assert_eq!(press(&recette, &acme, 0).await.0, 204);
    settle(&db).await;
    assert_eq!(coming(&recette).await.len(), 1);
    let before = followed(&recette, "account", &acme).await;
    later(&company).await;
    settle(&db).await;
    let one = &before["workflows"][0];
    let path = format!("/workflows/instances/{}/press", id(one));
    let body = json!({ "step": one["step"], "entered_at": one["entered_at"], "transition": 0 });
    assert_eq!(recette.status("POST", &path, body).await, 409);
    assert_eq!(at(&recette, &acme).await, "closed");
    let advanced = kinds(&recette, &acme).await;
    let advanced = advanced.iter().filter(|kind| *kind == "advanced");
    assert_eq!(advanced.count(), 3);
}

#[sqlx::test(migrations = false)]
async fn an_action_that_refuses_keeps_it_there_until_someone_tries_again(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    recette.ok("POST", SUPPORT, waiting(15)).await;
    close(&recette).await;
    // A ticket needs a folder.
    let acme = account(&recette, "ACME", None).await;
    settle(&db).await;
    later(&inside(&pool, "Recette").await).await;
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "waiting");
    let shown = followed(&recette, "account", &acme).await;
    let failure = &shown["failures"][0];
    assert_eq!(failure["by"]["kind"], "expired");
    assert_eq!(failure["reason"]["reason"], "action_failed");
    assert_eq!(shown["workflows"][0]["expires"], Value::Null);

    let retry = format!("/workflows/failures/{}/retry", id(failure));
    assert_eq!(recette.status("POST", &retry, Value::Null).await, 409);
    save(&recette, &acme, "prospect", Some("D-7")).await;
    assert_eq!(recette.status("POST", &retry, Value::Null).await, 204);
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "closed");
    let shown = followed(&recette, "account", &acme).await;
    assert_eq!(shown["failures"], json!([]));
}

#[sqlx::test(migrations = false)]
async fn an_archived_record_stays_until_it_is_restored(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    recette.ok("POST", SUPPORT, waiting(15)).await;
    close(&recette).await;
    let acme = account(&recette, "ACME", Some("D-7")).await;
    settle(&db).await;
    let company = inside(&pool, "Recette").await;
    let (archive, restore) = (
        format!("/accounts/{acme}/archive"),
        format!("/accounts/{acme}/restore"),
    );
    // Restored before its time, nothing changes.
    recette.ok("POST", &archive, Value::Null).await;
    settle(&db).await;
    recette.ok("POST", &restore, Value::Null).await;
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "waiting");
    assert_eq!(coming(&recette).await.len(), 1);

    recette.ok("POST", &archive, Value::Null).await;
    later(&company).await;
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "waiting");
    recette.ok("POST", &restore, Value::Null).await;
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "closed");
}

#[sqlx::test(migrations = false)]
async fn a_record_keeps_the_time_of_its_version_until_it_is_moved(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    recette.ok("POST", SUPPORT, waiting(15)).await;
    close(&recette).await;
    let acme = account(&recette, "ACME", Some("D-7")).await;
    settle(&db).await;
    let before = coming(&recette).await;

    open(&recette).await;
    let mut input = waiting(2);
    input["version"] = json!(1);
    for key in ["key", "object"] {
        input.as_object_mut().unwrap().remove(key);
    }
    recette.ok("PUT", INSTALLATION, input).await;
    close(&recette).await;
    settle(&db).await;
    assert_eq!(coming(&recette).await, before);

    let shown = followed(&recette, "account", &acme).await;
    let one = &shown["workflows"][0];
    let path = format!("/workflows/instances/{}/move", id(one));
    let choices = recette.ok("GET", &path, Value::Null).await;
    let expires = &choices["steps"][0]["expires_at"];
    assert!(expires.as_str().unwrap() < before[0]["due_at"].as_str().unwrap());
    assert_eq!(choices["steps"][1]["expires_at"], Value::Null);
    let body = json!({ "step": one["step"], "entered_at": one["entered_at"], "version": 2,
                       "to": "waiting", "reason": "Plus court" });
    assert_eq!(recette.status("POST", &path, body).await, 204);
    let moved = coming(&recette).await;
    assert_eq!(moved.len(), 1);
    assert_eq!(moved[0]["details"]["after"]["amount"], 2);
    assert!(moved[0]["due_at"].as_str() < before[0]["due_at"].as_str());
}

#[sqlx::test(migrations = false)]
async fn a_copy_does_not_do_what_waits_in_the_production(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, recette) = ready(&db).await;
    recette.ok("POST", SUPPORT, waiting(15)).await;
    let shown_there = norelia.client.ok("GET", "/environments", Value::Null).await;
    apply(&norelia, &named(&shown_there, "Recette"), &recette, "erase").await;
    let acme = account(&norelia.client, "ACME", Some("D-7")).await;
    settle(&db).await;
    let essai = norelia.copy(norelia.input("Essai")).await;
    let essai = norelia.within(&essai);
    assert_eq!(at(&essai, &acme).await, "waiting");
    let shown = followed(&essai, "account", &acme).await;
    assert_eq!(shown["workflows"][0]["expires"], Value::Null);
    assert!(coming(&essai).await.is_empty());
    later(&inside(&pool, "Norélia").await).await;
    settle(&db).await;
    assert_eq!(at(&norelia.client, &acme).await, "closed");
    assert_eq!(at(&essai, &acme).await, "waiting");
}
