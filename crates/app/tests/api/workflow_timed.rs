//! What a step does some time after a record entered it, without having it advance.

use std::time::Duration;

use axum::http::StatusCode;
use chrono::{DateTime, TimeDelta, Utc};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::open;
use crate::common::{Client, db, inside};
use crate::copies::{count, named};
use crate::objects::{close, id};
use crate::removal::apply;
use crate::services::Trouble;
use crate::workflow_actions::{
    SUPPORT, TICKET, TICKETS, account, at, button, constant, copy, create, followed, labels, link,
    made, names, passages, press, ready, save, settle, step,
};
use crate::workflow_services::{SMS, server, set, trouble};

fn after(amount: i64, mut action: Value) -> Value {
    action["after"] = json!({ "amount": amount, "unit": "day" });
    action
}

/// A ticket with a folder of its own: nothing keeps it from being made.
fn ticket(key: &str, name: &str) -> Value {
    let folder = json!({ "extended.folder": constant(json!("D-1")) });
    create(key, TICKET, name, folder)
}

/// Refused as long as the account has no folder.
fn fragile(key: &str, name: &str) -> Value {
    let folder = json!({ "extended.folder": copy("record.extended.folder") });
    create(key, TICKET, name, folder)
}

fn fill(key: &str, object: &str, record: &str, value: Value) -> Value {
    json!({ "key": key, "service": "crm:fill_field",
            "context": { "object": object, "field": "extended.folder" },
            "values": { "record": link(record), "value": value } })
}

/// « En attente » does all this, and expires to « Fermé » if it is told when.
fn waiting(timed: Value, expires: Option<i64>, others: &[Value]) -> Value {
    let mut ways = vec![button("Reprendre", "running")];
    ways.extend_from_slice(others);
    let mut waiting = step("waiting", "En attente", json!(ways));
    waiting["timed_actions"] = timed;
    if let Some(days) = expires {
        let after = json!({ "amount": days, "unit": "day" });
        waiting["expiration"] = json!({ "after": after, "to": "closed" });
    }
    let running = step(
        "running",
        "En cours",
        json!([button("Attendre", "waiting"), button("Fermer", "closed")]),
    );
    json!({ "key": "follow_up", "labels": labels("Suivi"), "object": "account",
        "definition": { "starts": [{ "event": "account.created" }], "steps": [
            waiting, running, step("closed", "Fermé", json!([])),
        ] } })
}

/// Some days go by.
async fn pass(company: &PgPool, days: i32) {
    for table in ["kernel.reminders", "workflows.timers"] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE {table} SET due_at = due_at - make_interval(hours => $1 * 24 + 2)"
        )))
        .bind(days)
        .execute(company)
        .await
        .unwrap();
    }
}

async fn coming(client: &Client) -> Vec<Value> {
    let coming = client.ok("GET", "/events/coming", Value::Null).await;
    coming["items"].as_array().unwrap().clone()
}

/// What the record still has to come, and when.
async fn planned(client: &Client, account: &str) -> Vec<Value> {
    let shown = followed(client, "account", account).await;
    shown["workflows"][0]["planned"].as_array().unwrap().clone()
}

fn told(planned: &[Value]) -> Vec<&str> {
    let names = planned.iter().map(|one| &one["action"]["name"]);
    names.map(|name| name.as_str().unwrap_or("-")).collect()
}

async fn history(client: &Client, account: &str) -> Vec<(String, Value)> {
    let passages = passages(client, &format!("/accounts/{account}")).await;
    let all = passages.into_iter().map(|(kind, last, _)| (kind, last));
    all.collect()
}

async fn tickets(client: &Client) -> Vec<String> {
    let all = made(client, TICKETS).await;
    names(&all).into_iter().map(str::to_owned).collect()
}

#[sqlx::test(migrations = false)]
async fn a_step_does_its_actions_when_their_time_comes(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let mut call = after(5, ticket("call", "Appeler"));
    call["guard"] = json!("client");
    // Not in this order.
    let timed = json!([
        call,
        after(3, ticket("remind", "Relancer")),
        after(
            3,
            fill("note", TICKET, "made.remind", constant(json!("D-2")))
        ),
    ]);
    recette
        .ok("POST", SUPPORT, waiting(timed, Some(15), &[]))
        .await;
    close(&recette).await;
    let company = inside(&pool, "Recette").await;
    let acme = account(&recette, "ACME", None).await;
    settle(&db).await;

    // The record tells them in the order of time, and so does « À venir ».
    let shown = followed(&recette, "account", &acme).await;
    let one = &shown["workflows"][0];
    let all = planned(&recette, &acme).await;
    assert_eq!(told(&all), ["Relancer", "-", "Appeler"]);
    let day = |value: &Value| -> DateTime<Utc> { value.as_str().unwrap().parse().unwrap() };
    let days = day(&all[0]["at"]) - day(&one["entered_at"]);
    assert!((days - TimeDelta::days(3)).abs() <= TimeDelta::hours(1));
    assert_eq!(all[0]["guard"], Value::Null);
    assert_eq!(all[2]["guard"], labels("Client"));
    assert_eq!(all[0]["action"]["service"], "crm:create_record");
    assert_eq!(all[0]["action"]["target"]["fr"], "Ticket");
    assert_eq!(all[1]["action"]["target"]["fr"], "Dossier");
    let listed = coming(&recette).await;
    let events: Vec<_> = listed.iter().map(|one| &one["event"]).collect();
    let (acting, expiring) = ("workflow_instance.acting", "workflow_instance.expiring");
    assert_eq!(events, [acting, acting, acting, expiring]);
    assert_eq!(listed[0]["details"]["kind"], "action");
    assert_eq!(listed[0]["details"]["step"], labels("En attente"));
    assert_eq!(listed[0]["details"]["after"]["amount"], 3);
    assert_eq!(listed[0]["details"]["action"]["name"], "Relancer");
    assert_eq!(listed[2]["details"]["guard"], labels("Client"));

    settle(&db).await;
    assert!(tickets(&recette).await.is_empty());
    pass(&company, 3).await;
    settle(&db).await;
    settle(&db).await;
    // Once. The second one used what the first one made.
    let all = made(&recette, TICKETS).await;
    assert_eq!(names(&all), ["Relancer"]);
    let path = format!("{TICKETS}/{}", id(&all[0]));
    let ticket = recette.ok("GET", &path, Value::Null).await;
    assert_eq!(ticket["extended"]["folder"], "D-2");
    assert_eq!(at(&recette, &acme).await, "waiting");
    assert_eq!(told(&planned(&recette, &acme).await), ["Appeler"]);
    let history_then = history(&recette, &acme).await;
    let (kind, last) = &history_then[1];
    assert_eq!(kind, "acted");
    assert_eq!(last["by"]["kind"], "timed");
    assert_eq!(last["by"]["after"], json!({ "amount": 3, "unit": "day" }));
    assert_eq!(last["by"]["action"]["name"], "Relancer");
    assert_eq!(last["to"], labels("En attente"));
    assert_eq!(last["made"][0]["id"], all[0]["id"]);
    assert_eq!(history_then.len(), 3);

    // Its guard is looked at then: it is not a customer.
    pass(&company, 2).await;
    settle(&db).await;
    assert_eq!(tickets(&recette).await, ["Relancer"]);
    let (kind, last) = history(&recette, &acme).await.remove(0);
    assert_eq!(kind, "action_passed_over");
    assert_eq!(last["guard"], labels("Client"));
    assert_eq!(last["by"]["action"]["name"], "Appeler");
    assert!(planned(&recette, &acme).await.is_empty());
    let shown = followed(&recette, "account", &acme).await;
    assert_eq!(shown["failures"], json!([]));
    assert!(shown["workflows"][0]["expires"].is_object());

    // The CRM was stopped: all is done in order, and the step expires last.
    let quai = account(&recette, "Quai", None).await;
    settle(&db).await;
    save(&recette, &quai, "customer", None).await;
    settle(&db).await;
    pass(&company, 20).await;
    settle(&db).await;
    assert_eq!(tickets(&recette).await, ["Relancer", "Relancer", "Appeler"]);
    assert_eq!(at(&recette, &quai).await, "closed");
    let kinds: Vec<_> = history(&recette, &quai).await;
    let kinds: Vec<_> = kinds.iter().map(|(kind, _)| kind.as_str()).collect();
    assert_eq!(kinds, ["advanced", "acted", "acted", "acted", "started"]);
}

#[sqlx::test(migrations = false)]
async fn one_that_fails_does_not_stop_the_others(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let timed = json!([
        after(3, fragile("bill", "Facturer")),
        after(3, fill("note", TICKET, "made.bill", constant(json!("D-2")))),
        after(4, ticket("remind", "Relancer")),
    ]);
    recette
        .ok("POST", SUPPORT, waiting(timed, Some(15), &[]))
        .await;
    close(&recette).await;
    let company = inside(&pool, "Recette").await;
    let acme = account(&recette, "ACME", None).await;
    settle(&db).await;
    pass(&company, 4).await;
    settle(&db).await;
    assert_eq!(tickets(&recette).await, ["Relancer"]);
    assert_eq!(at(&recette, &acme).await, "waiting");

    // Each one says so on the record, and can be tried again while it is there.
    let shown = followed(&recette, "account", &acme).await;
    let failures = shown["failures"].as_array().unwrap();
    let mut failed: Vec<_> = failures
        .iter()
        .map(|one| one["by"]["action"]["service"].as_str().unwrap())
        .collect();
    failed.sort_unstable();
    assert_eq!(failed, ["crm:create_record", "crm:fill_field"]);
    let bill = failures
        .iter()
        .find(|one| one["by"]["action"]["name"] == "Facturer");
    let bill = bill.unwrap();
    assert_eq!(bill["reason"]["reason"], "action_failed");
    assert_eq!(bill["reason"]["moment"], "during");
    let retry = format!("/workflows/failures/{}/retry", id(bill));
    assert_eq!(recette.status("POST", &retry, Value::Null).await, 409);
    save(&recette, &acme, "prospect", Some("D-7")).await;
    assert_eq!(recette.status("POST", &retry, Value::Null).await, 204);
    assert_eq!(tickets(&recette).await, ["Relancer", "Facturer"]);
    let shown = followed(&recette, "account", &acme).await;
    assert_eq!(shown["failures"].as_array().unwrap().len(), 1);

    // The step expires all the same: nothing is left to try again there.
    pass(&company, 11).await;
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "closed");
    let shown = followed(&recette, "account", &acme).await;
    assert_eq!(shown["failures"], json!([]));
}

#[sqlx::test(migrations = false)]
async fn leaving_the_step_takes_them_away(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let timed = json!([
        after(3, ticket("remind", "Relancer")),
        after(5, ticket("call", "Appeler")),
    ]);
    recette
        .ok("POST", SUPPORT, waiting(timed, Some(15), &[]))
        .await;
    close(&recette).await;
    let company = inside(&pool, "Recette").await;
    let acme = account(&recette, "ACME", None).await;
    settle(&db).await;
    pass(&company, 3).await;
    settle(&db).await;
    // The second one is due, and someone presses the button first.
    pass(&company, 2).await;
    assert_eq!(press(&recette, &acme, 0).await.0, 204);
    settle(&db).await;
    assert_eq!(tickets(&recette).await, ["Relancer"]);
    assert!(coming(&recette).await.is_empty());
    let (kind, last) = history(&recette, &acme).await.remove(0);
    assert_eq!((kind.as_str(), &last["dropped"]), ("advanced", &json!(1)));

    // Back there, both are to come again, counted from now. What leaves no such action says
    // nothing of it.
    assert_eq!(press(&recette, &acme, 0).await.0, 204);
    settle(&db).await;
    assert_eq!(history(&recette, &acme).await[0].1.get("dropped"), None);
    let again = planned(&recette, &acme).await;
    assert_eq!(told(&again), ["Relancer", "Appeler"]);
    pass(&company, 3).await;
    settle(&db).await;
    assert_eq!(tickets(&recette).await, ["Relancer", "Relancer"]);

    // At the same time: whichever comes first, nothing is done after it left.
    for round in 0..4 {
        let name = format!("Client {round}");
        let one = account(&recette, &name, None).await;
        settle(&db).await;
        let before = tickets(&recette).await.len();
        pass(&company, 3).await;
        let (pressed, ()) = tokio::join!(press(&recette, &one, 0), settle(&db));
        assert_eq!(pressed.0, 204);
        let now = tickets(&recette).await.len();
        settle(&db).await;
        assert_eq!(tickets(&recette).await.len(), now);
        let told = history(&recette, &one).await;
        assert_eq!(told[0].0, "advanced");
        assert!(now >= before);
    }
}

#[sqlx::test(migrations = false)]
async fn one_that_has_the_record_leave_ends_the_others(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let timed = json!([
        after(3, fill("note", "account", "record", constant(json!("D-9")))),
        after(3, ticket("remind", "Relancer")),
    ]);
    let updated = json!({ "event": "account.updated", "to": "running" });
    recette
        .ok("POST", SUPPORT, waiting(timed, Some(3), &[updated]))
        .await;
    close(&recette).await;
    let company = inside(&pool, "Recette").await;
    let acme = account(&recette, "ACME", None).await;
    settle(&db).await;
    pass(&company, 4).await;
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "running");
    assert!(tickets(&recette).await.is_empty());
    let all = history(&recette, &acme).await;
    let kinds: Vec<_> = all.iter().map(|(kind, _)| kind.as_str()).collect();
    assert_eq!(kinds, ["advanced", "acted", "started"]);
    assert_eq!(all[0].1["dropped"], 1);
}

#[sqlx::test(migrations = false)]
async fn nothing_is_done_for_an_archived_record(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let timed = json!([
        after(3, ticket("remind", "Relancer")),
        after(4, ticket("insist", "Insister")),
        after(9, ticket("call", "Appeler")),
    ]);
    recette.ok("POST", SUPPORT, waiting(timed, None, &[])).await;
    close(&recette).await;
    let company = inside(&pool, "Recette").await;
    let acme = account(&recette, "ACME", None).await;
    settle(&db).await;
    let path = |what: &str| format!("/accounts/{acme}/{what}");
    recette.ok("POST", &path("archive"), Value::Null).await;
    settle(&db).await;
    pass(&company, 3).await;
    settle(&db).await;
    // The second one is due while it is archived, and only looked at once it is restored.
    pass(&company, 1).await;
    recette.ok("POST", &path("restore"), Value::Null).await;
    settle(&db).await;
    assert!(tickets(&recette).await.is_empty());
    assert_eq!(told(&planned(&recette, &acme).await), ["Appeler"]);
    // Its time comes now, once it is restored.
    for table in ["kernel.reminders", "workflows.timers"] {
        let sql = format!("UPDATE {table} SET due_at = clock_timestamp()");
        let sql = sqlx::query(sqlx::AssertSqlSafe(sql));
        sql.execute(&company).await.unwrap();
    }
    settle(&db).await;
    assert_eq!(tickets(&recette).await, ["Appeler"]);
}

#[sqlx::test(migrations = false)]
async fn a_record_keeps_those_of_its_version_until_it_is_moved(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let timed = json!([after(3, ticket("remind", "Relancer"))]);
    recette.ok("POST", SUPPORT, waiting(timed, None, &[])).await;
    close(&recette).await;
    let acme = account(&recette, "ACME", None).await;
    settle(&db).await;

    open(&recette).await;
    let timed = json!([
        after(1, ticket("call", "Appeler")),
        after(2, ticket("insist", "Insister")),
    ]);
    let mut input = waiting(timed, None, &[]);
    input["version"] = json!(1);
    for key in ["key", "object"] {
        input.as_object_mut().unwrap().remove(key);
    }
    let path = format!("{SUPPORT}/follow_up");
    recette.ok("PUT", &path, input).await;
    close(&recette).await;
    settle(&db).await;
    assert_eq!(told(&planned(&recette, &acme).await), ["Relancer"]);
    let shown = followed(&recette, "account", &acme).await;
    let one = &shown["workflows"][0];
    let path = format!("/workflows/instances/{}/move", id(one));
    let body = json!({ "step": one["step"], "entered_at": one["entered_at"], "version": 2,
                       "to": "waiting", "reason": "Plus court" });
    assert_eq!(recette.status("POST", &path, body).await, 204);
    assert_eq!(
        told(&planned(&recette, &acme).await),
        ["Appeler", "Insister"]
    );
    let (kind, last) = history(&recette, &acme).await.remove(0);
    assert_eq!((kind.as_str(), &last["dropped"]), ("moved", &json!(1)));
}

#[sqlx::test(migrations = false)]
async fn a_copy_does_nothing_of_what_waits_in_the_production(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, recette) = ready(&db).await;
    let timed = json!([after(3, ticket("remind", "Relancer"))]);
    recette.ok("POST", SUPPORT, waiting(timed, None, &[])).await;
    let shown = norelia.client.ok("GET", "/environments", Value::Null).await;
    apply(&norelia, &named(&shown, "Recette"), &recette, "erase").await;
    let quai = account(&norelia.client, "Quai", None).await;
    settle(&db).await;
    let essai = norelia.copy(norelia.input("Essai")).await;
    let essai = norelia.within(&essai);
    assert_eq!(at(&essai, &quai).await, "waiting");
    assert!(planned(&essai, &quai).await.is_empty());
    assert!(coming(&essai).await.is_empty());
}

#[sqlx::test(migrations = false)]
async fn an_outside_service_is_not_called_again_once_the_step_is_over(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette, site, _) = set(&pool, &db, true).await;
    let text = json!({ "number": constant(json!("0601020304")),
                       "message": constant(json!("Toujours là ?")) });
    let text = json!({ "key": "tell", "service": SMS, "context": {}, "values": text });
    let installation = format!("{SUPPORT}/installation");
    recette.ok("DELETE", &installation, Value::Null).await;
    let timed = json!([after(3, text)]);
    recette.ok("POST", SUPPORT, waiting(timed, None, &[])).await;
    close(&recette).await;
    let company = inside(&pool, "Recette").await;
    let run = async || server(&db).run_pending().await.unwrap();
    let calls = async || count(&company, "workflows.waiting_calls").await;

    // It did not answer, and waits to be called again: leaving ends this.
    trouble(
        &site,
        Some(Trouble::Refuses(StatusCode::SERVICE_UNAVAILABLE)),
    );
    let acme = account(&recette, "ACME", None).await;
    run().await;
    pass(&company, 3).await;
    run().await;
    assert_eq!((site.calls(), calls().await), (1, 1));
    let shown = followed(&recette, "account", &acme).await;
    assert_eq!(shown["calls"][0]["moment"], "during");
    assert_eq!(press(&recette, &acme, 0).await.0, 204);
    assert_eq!(calls().await, 0);
    assert_eq!(history(&recette, &acme).await[0].1["dropped"], 1);

    // It is being called: this ends, what comes of it is told, and it is over.
    trouble(&site, Some(Trouble::Silent));
    let quai = account(&recette, "Quai", None).await;
    run().await;
    pass(&company, 3).await;
    let calling = tokio::spawn({
        let server = server(&db);
        async move { server.run_pending().await }
    });
    while site.calls() == 1 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(press(&recette, &quai, 0).await.0, 204);
    assert_eq!(history(&recette, &quai).await[0].1.get("dropped"), None);
    let shown = followed(&recette, "account", &quai).await;
    assert_eq!(shown["calls"], json!([]));
    calling.await.unwrap().unwrap();
    assert_eq!((site.calls(), calls().await), (2, 0));
    let path = format!("/accounts/{quai}/history");
    let events = recette.ok("GET", &path, Value::Null).await;
    let events = events.as_array().unwrap().iter();
    let failed = events.filter(|event| event["kind"] == "workflow_call.failed");
    assert_eq!(failed.count(), 1);
    run().await;
    assert_eq!(site.calls(), 2);
}
