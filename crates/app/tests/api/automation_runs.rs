//! What an automation does on a record once something had it start.

use std::time::Duration;

use axum::http::StatusCode;
use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::automations::{SUPPORT, WELCOME, send, update, users};
use crate::backups::join_as;
use crate::batches::open;
use crate::common::{Client, db, inside};
use crate::copies::{Company, count, named};
use crate::modules::{refusal, why};
use crate::objects::{close, id};
use crate::removal::apply;
use crate::services::{KEY, Site, Trouble};
use crate::workflow_actions::{
    TICKET, TICKETS, constant, copy, create, detail, labels, link, made, names, ready,
};
use crate::workflow_events::{event, ready as with_event, sends, single};
use crate::workflow_origins::{EVENT, MAIN, call_back, contact, send as send_from, support};
use crate::workflow_services::{bodies, ids, server, set, settle, trouble};

const WAIT: &str = "crm:wait";
const START: &str = "crm:start_automation";
const WORKFLOWS: &str = "/workflows/support";

fn wait(key: &str, amount: i64, unit: &str) -> Value {
    json!({ "key": key, "service": WAIT, "context": {},
            "values": { "amount": constant(json!(amount)), "unit": constant(json!(unit)) } })
}

fn starts(key: &str, automation: &str, record: &str) -> Value {
    json!({ "key": key, "service": START,
            "context": { "automation": format!("m_support.automation:{automation}") },
            "values": { "record": link(record) } })
}

fn ticket(key: &str, name: &str) -> Value {
    let others = json!({ "extended.folder": copy("record.extended.folder"),
                         "extended.account": link("record") });
    create(key, TICKET, name, others)
}

fn to(mut one: Value, way: &str, next: &str) -> Value {
    one[way] = json!({ "to": next });
    one
}

fn automation(key: &str, name: &str, starts: Value, boxes: Value) -> Value {
    json!({ "key": key, "labels": labels(name), "object": "account",
            "definition": { "starts": starts, "boxes": boxes }, "places": {} })
}

/// A ticket, then a message. If it does not leave, an hour goes by and it is sent again,
/// three times at most: the ticket is then marked.
fn welcome() -> Value {
    let mut message = send("message", copy("record.fields.name"));
    message["failed"] = json!({ "to": "pause", "limit": { "max": 3, "exit": { "box": "mark" } } });
    let mark = json!({ "key": "mark", "service": "crm:fill_field",
        "context": { "object": TICKET, "field": "extended.gravity" },
        "values": { "record": link("made.ticket"), "value": constant(json!(5)) } });
    let boxes = json!([
        to(
            ticket("ticket", "Appeler le client"),
            "succeeded",
            "message"
        ),
        message,
        to(wait("pause", 1, "hours"), "succeeded", "message"),
        mark
    ]);
    let start = json!([{ "event": "account.created", "guard": "client" }]);
    automation("welcome", "Accueillir un nouveau client", start, boxes)
}

async fn customer(client: &Client, name: &str) -> String {
    let input = json!({ "name": name, "status": "customer", "extended": { "folder": "D-1" } });
    id(&client.ok("POST", "/accounts", input).await).to_owned()
}

/// What the automations did on an account.
async fn shown(client: &Client, account: &str) -> Value {
    let path = format!("/workflows/automation-runs/account/{account}");
    client.ok("GET", &path, Value::Null).await
}

async fn only(client: &Client, account: &str) -> Value {
    let shown = shown(client, account).await;
    let runs = shown["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 1, "{shown}");
    runs[0].clone()
}

/// The boxes that a run did: the service, how many times, and how it went.
fn passages(run: &Value) -> Vec<(&str, i64, &str)> {
    let all = run["passages"].as_array().unwrap().iter();
    let told = all.map(|one| {
        let service = one["service"]["fr"].as_str().unwrap();
        let turn = one["turn"].as_i64().unwrap();
        (service, turn, one["outcome"].as_str().unwrap_or("-"))
    });
    told.collect()
}

/// What the history of an account tells of its automations, the first one first.
async fn told(client: &Client, account: &str) -> Vec<String> {
    let path = format!("/accounts/{account}/history");
    let history = client.ok("GET", &path, Value::Null).await;
    let events = history.as_array().unwrap().iter().rev();
    let kinds = events.map(|event| event["kind"].as_str().unwrap());
    let ours = kinds.filter_map(|kind| kind.strip_prefix("automation_run."));
    ours.map(str::to_owned).collect()
}

/// All that waits is due.
async fn later(company: &PgPool) {
    sqlx::query("UPDATE kernel.reminders SET due_at = now()")
        .execute(company)
        .await
        .unwrap();
}

async fn set_up(pool: &PgPool, db: &Db, input: Value) -> (Company, Client, Site) {
    let (norelia, recette, site, _) = set(pool, db, true).await;
    // Only the automation answers.
    let path = "/workflows/support/installation";
    recette.ok("DELETE", path, Value::Null).await;
    recette.ok("POST", SUPPORT, input).await;
    close(&recette).await;
    (norelia, recette, site)
}

#[sqlx::test(migrations = false)]
async fn a_new_client_is_welcomed(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette, site) = set_up(&pool, &db, welcome()).await;
    // Not a client: nothing starts, without a word.
    let other = json!({ "name": "Autre", "status": "prospect", "extended": { "folder": "D-1" } });
    let other = recette.ok("POST", "/accounts", other).await;
    settle(&db).await;
    assert_eq!(shown(&recette, id(&other)).await["runs"], json!([]));

    let acme = customer(&recette, "ACME").await;
    assert_eq!(shown(&recette, &acme).await["waiting"], true);
    settle(&db).await;
    let run = only(&recette, &acme).await;
    assert_eq!(run["labels"]["fr"], "Accueillir un nouveau client");
    assert_eq!(
        (&run["outcome"], &run["reason"]),
        (&json!("done"), &Value::Null)
    );
    assert_eq!(
        passages(&run),
        [
            ("Créer une fiche", 1, "succeeded"),
            ("Envoyer un SMS", 1, "succeeded")
        ]
    );
    // Who did what had it start, and the record that it made: without its name.
    assert_eq!(run["origin"]["name"], "Claire");
    assert_eq!(
        (&run["by"]["kind"], &run["by"]["labels"]["fr"]),
        (&json!("event"), &json!("Création"))
    );
    let tickets = made(&recette, TICKETS).await;
    assert_eq!(names(&tickets), ["Appeler le client"]);
    let made = json!({ "object": TICKET, "id": id(&tickets[0]) });
    let first = &run["passages"][0];
    assert_eq!(first["made"]["id"], made["id"]);
    assert_eq!(bodies(&site).len(), 1);
    assert_eq!(told(&recette, &acme).await, ["started", "ended"]);
    // The ticket says where it comes from.
    let path = format!("{TICKETS}/{}/history", id(&tickets[0]));
    let history = recette.ok("GET", &path, Value::Null).await;
    let kinds = history.as_array().unwrap().iter();
    let mut kinds = kinds.filter(|one| one["kind"] == "automation_run.record_made");
    let from = kinds.next().unwrap();
    assert_eq!(
        from["changes"][0]["after"]["labels"]["fr"],
        "Accueillir un nouveau client"
    );
    // Neither the key of the service nor what was sent is told.
    let everything = shown(&recette, &acme).await.to_string();
    assert!(!everything.contains(KEY) && !everything.contains("0601020304"));
}

#[sqlx::test(migrations = false)]
async fn a_message_that_fails_is_sent_again_after_an_hour(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette, site) = set_up(&pool, &db, welcome()).await;
    let company = inside(&pool, "Recette").await;
    trouble(&site, Some(Trouble::Refuses(StatusCode::BAD_GATEWAY)));
    let acme = customer(&recette, "ACME").await;
    settle(&db).await;
    let run = only(&recette, &acme).await;
    assert_eq!(run["outcome"], Value::Null);
    let last = &run["passages"][2];
    assert_eq!(last["service"]["fr"], "Attendre");
    let hour: bool = sqlx::query_scalar(
        "SELECT due_at BETWEEN now() + interval '59 minutes' AND now() + interval '61 minutes'
         FROM kernel.reminders WHERE rule_id = $1::uuid",
    )
    .bind(id(last))
    .fetch_one(&company)
    .await
    .unwrap();
    assert!(hour && last["due_at"].is_string());
    // It is among what will happen by itself, with the reasons.
    let coming = "/events/coming?object=account";
    let coming = recette.ok("GET", coming, Value::Null).await;
    let one = &coming["items"][0];
    assert_eq!(one["title"], "ACME", "{coming}");
    assert_eq!(one["labels"]["fr"], "Accueillir un nouveau client");
    assert_eq!(one["timezone"], "Europe/Paris");
    assert_eq!(one["module"]["labels"]["fr"], "Support");
    let details = &one["details"];
    assert_eq!(details["service"]["fr"], "Attendre");
    assert_eq!(
        (&details["amount"], &details["unit"]),
        (&json!(1), &json!("hour"))
    );
    assert_eq!(details["since"]["outcome"], "failed");
    assert_eq!(details["since"]["service"]["fr"], "Envoyer un SMS");
    assert_eq!(details["next"]["fr"], "Envoyer un SMS");
    // An error is not tried again by itself.
    settle(&db).await;
    assert_eq!(ids(&site).len(), 1);

    // It works the second time.
    trouble(&site, None);
    later(&company).await;
    settle(&db).await;
    let run = only(&recette, &acme).await;
    assert_eq!(run["outcome"], "done");
    assert_eq!(
        passages(&run),
        [
            ("Créer une fiche", 1, "succeeded"),
            ("Envoyer un SMS", 1, "failed"),
            ("Attendre", 1, "succeeded"),
            ("Envoyer un SMS", 2, "succeeded")
        ]
    );
    assert!(run["passages"][1]["reason"]["reason"].is_string());
    // The service can tell that it is the same one.
    let same = ids(&site);
    assert_eq!((same.len(), &same[0]), (2, &same[1]));

    // Without end, the way out comes after three times.
    trouble(&site, Some(Trouble::Refuses(StatusCode::BAD_GATEWAY)));
    let other = customer(&recette, "Autre").await;
    for _ in 0..6 {
        settle(&db).await;
        later(&company).await;
    }
    let run = only(&recette, &other).await;
    assert_eq!(run["outcome"], "done");
    let done = passages(&run);
    let waits = done.iter().filter(|(name, ..)| *name == "Attendre").count();
    assert_eq!(waits, 3);
    assert_eq!(done.last().unwrap(), &("Remplir un champ", 1, "succeeded"));
    let tickets = made(&recette, TICKETS).await;
    let marked = detail(&recette, TICKETS, &tickets[1]).await;
    assert_eq!(marked["extended"]["gravity"], json!(5));
}

#[sqlx::test(migrations = false)]
async fn what_leaves_at_once_does_not_wait_for_the_answer(pool: PgPool) {
    let db = db(&pool).await;
    let boxes = json!([
        to(
            send("message", constant(json!("Bonjour"))),
            "started",
            "ticket"
        ),
        ticket("ticket", "Pendant ce temps"),
    ]);
    let start = json!([{ "event": "account.created" }]);
    let both = automation("both", "En même temps", start, boxes);
    let (_, recette, site) = set_up(&pool, &db, both).await;
    let acme = customer(&recette, "ACME").await;
    // Nothing calls the services: the message is still to be sent.
    crate::workflow_actions::settle(&db).await;
    assert_eq!(names(&made(&recette, TICKETS).await), ["Pendant ce temps"]);
    let run = only(&recette, &acme).await;
    assert_eq!(run["outcome"], Value::Null);
    let expected = [
        ("Envoyer un SMS", 1, "-"),
        ("Créer une fiche", 1, "succeeded"),
    ];
    assert_eq!(passages(&run), expected);

    // It fails, and nothing says what to do then: the run failed, what is done stays.
    trouble(&site, Some(Trouble::Refuses(StatusCode::BAD_GATEWAY)));
    settle(&db).await;
    let run = only(&recette, &acme).await;
    assert_eq!(run["outcome"], "failed");
    assert_eq!(run["reason"]["reason"], "box_failed");
    assert_eq!(run["reason"]["service"]["fr"], "Envoyer un SMS");
    assert_eq!(made(&recette, TICKETS).await.len(), 1);
    assert_eq!(told(&recette, &acme).await.last().unwrap(), "failed");
}

#[sqlx::test(migrations = false)]
async fn it_goes_on_after_a_restart(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette, site) = set_up(&pool, &db, welcome()).await;
    let company = inside(&pool, "Recette").await;
    let acme = customer(&recette, "ACME").await;
    // The ticket is made, then the program stops.
    crate::workflow_actions::settle(&db).await;
    assert_eq!(made(&recette, TICKETS).await.len(), 1);
    // The next one stops while the service is called.
    trouble(&site, Some(Trouble::Silent));
    let first = server(&db);
    let cut = tokio::time::timeout(Duration::from_secs(3), first.run_pending());
    assert!(cut.await.is_err());
    assert_eq!(ids(&site).len(), 1);
    trouble(&site, None);
    // As long as the claim lasts, someone may be calling.
    settle(&db).await;
    assert_eq!(ids(&site).len(), 1);
    sqlx::query("UPDATE workflows.pending SET claimed_until = now() WHERE claim IS NOT NULL")
        .execute(&company)
        .await
        .unwrap();
    settle(&db).await;
    // Unknown, and not called again by itself.
    let run = only(&recette, &acme).await;
    let expected = [
        ("Créer une fiche", 1, "succeeded"),
        ("Envoyer un SMS", 1, "failed"),
        ("Attendre", 1, "-"),
    ];
    assert_eq!(passages(&run), expected);
    let reason = &run["passages"][1]["reason"]["reason"];
    assert_eq!(reason, "service_result_unknown");
    assert_eq!(ids(&site).len(), 1);

    later(&company).await;
    settle(&db).await;
    let same = ids(&site);
    assert_eq!((same.len(), &same[0]), (2, &same[1]));
    assert_eq!(only(&recette, &acme).await["outcome"], "done");
    assert_eq!(made(&recette, TICKETS).await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn an_event_handed_twice_starts_once(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette, site) = set_up(&pool, &db, welcome()).await;
    let company = inside(&pool, "Recette").await;
    let acme = customer(&recette, "ACME").await;
    settle(&db).await;
    let again = sqlx::query(
        "INSERT INTO kernel.deliveries (listener, event_id, object_id)
         SELECT 'workflows.advancing', id, entity_id FROM kernel.events
         WHERE kind = 'account.created' AND entity_id = $1::uuid",
    )
    .bind(&acme)
    .execute(&company)
    .await
    .unwrap();
    assert_eq!(again.rows_affected(), 1);
    settle(&db).await;
    only(&recette, &acme).await;
    assert_eq!(bodies(&site).len(), 1);
    assert_eq!(made(&recette, TICKETS).await.len(), 1);
}

/// The reason of the last run of an account, that was stopped.
async fn stopped(client: &Client, account: &str) -> Value {
    let shown = shown(client, account).await;
    let run = &shown["runs"][0];
    assert!(run["outcome"] != "done", "{run}");
    assert_eq!(shown["waiting"], false);
    run["reason"].clone()
}

#[sqlx::test(migrations = false)]
async fn automations_that_start_each_other_stop(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let started = json!([{ "event": "account.created" }]);
    let second = automation(
        "second",
        "Second",
        json!([]),
        json!([ticket("next", "Tour")]),
    );
    recette.ok("POST", SUPPORT, second.clone()).await;
    let first = json!([starts("next", "second", "record")]);
    let first = automation("first", "Premier", started, first);
    recette.ok("POST", SUPPORT, first).await;
    let mut second = second;
    second["definition"]["boxes"] = json!([
        to(ticket("next", "Tour"), "succeeded", "again"),
        starts("again", "first", "record")
    ]);
    let path = format!("{SUPPORT}/second");
    recette.ok("PUT", &path, update(1, &second)).await;
    // What starts another one keeps it.
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
    assert_eq!(users(&answer), [("automation", "Premier")]);

    close(&recette).await;
    let acme = customer(&recette, "ACME").await;
    settle(&db).await;
    let reason = stopped(&recette, &acme).await;
    assert_eq!(reason["reason"], "box_failed");
    assert_eq!(reason["cause"]["reason"], "automation_loop");
    assert_eq!(reason["cause"]["with"], json!([labels("Second")]));
    assert_eq!(made(&recette, TICKETS).await.len(), 3);
}

#[sqlx::test(migrations = false)]
async fn automations_and_workflows_that_answer_each_other_stop(pool: PgPool) {
    let db = db(&pool).await;
    let (recette, ..) = with_event(&db).await;
    event(&recette, "support", "ping", "Aller").await;
    event(&recette, "support", "pong", "Retour").await;
    let next = |event: &str| {
        sends(
            "next",
            &format!("m_support.event:support.{event}"),
            json!({}),
        )
    };
    let on = json!([{ "event": "account.created" }, { "event": "event.support.ping" }]);
    let first = automation("first", "Premier", on, json!([next("pong")]));
    recette.ok("POST", SUPPORT, first).await;
    let second = single(
        "second",
        "Second",
        &["event.support.pong"],
        json!([next("ping")]),
    );
    recette.ok("POST", WORKFLOWS, second).await;
    close(&recette).await;
    let acme = customer(&recette, "ACME").await;
    settle(&db).await;
    let shown = shown(&recette, &acme).await;
    assert_eq!(shown["runs"].as_array().unwrap().len(), 4);
    let last = &shown["runs"][0];
    assert_eq!(
        (&last["outcome"], &last["passages"]),
        (&json!("stopped"), &json!([]))
    );
    assert_eq!(last["reason"]["reason"], "automation_loop");
    assert_eq!(last["reason"]["with"], json!([labels("Second")]));
    assert_eq!(told(&recette, &acme).await.last().unwrap(), "stopped");
    // The workflow knows that an automation sent it its event.
    let company = inside(&pool, "Recette").await;
    let sent = "workflows.instances WHERE last -> 'by' -> 'from' = '{\"workflow\": {\"fr\": \"Premier\"}, \"to\": null}'";
    assert_eq!(count(&company, sent).await, 3);
}

#[sqlx::test(migrations = false)]
async fn a_workflow_starts_one_and_does_not_wait(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let boxes = json!([ticket("ticket", "Depuis l'automatisme")]);
    recette
        .ok(
            "POST",
            SUPPORT,
            automation("help", "Aider", json!([]), boxes),
        )
        .await;
    let actions = json!([starts("start", "help", "record")]);
    let flow = single("flow", "Suivi", &["account.created"], actions);
    // A step has its own delays.
    let mut waits = flow.clone();
    waits["definition"]["steps"][0]["actions"] = json!([wait("pause", 1, "days")]);
    let answer = recette.send("POST", WORKFLOWS, waits).await;
    let on = "definition.steps[0].actions[0].service";
    assert_eq!(why(&answer), refusal(422, on, "only_in_automations"));
    recette.ok("POST", WORKFLOWS, flow).await;
    let path = format!("{SUPPORT}/help");
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(users(&answer), [("workflow", "Suivi")]);
    close(&recette).await;
    let acme = customer(&recette, "ACME").await;
    settle(&db).await;
    let run = only(&recette, &acme).await;
    assert_eq!(run["outcome"], "done");
    assert_eq!(run["by"]["workflow"]["fr"], "Suivi");
    assert_eq!(
        names(&made(&recette, TICKETS).await),
        ["Depuis l'automatisme"]
    );
}

#[sqlx::test(migrations = false)]
async fn a_box_that_fails_leaves_nothing_and_takes_its_way(pool: PgPool) {
    let db = db(&pool).await;
    // The folder of the ticket is required, and the account has none.
    let boxes = json!([
        to(ticket("ticket", "Sans dossier"), "failed", "tell"),
        send("tell", constant(json!("Raté"))),
    ]);
    let start = json!([{ "event": "account.created" }]);
    let input = automation("welcome", "Accueillir", start, boxes);
    let (_, recette, site) = set_up(&pool, &db, input).await;
    let acme = json!({ "name": "ACME", "status": "customer" });
    let acme = recette.ok("POST", "/accounts", acme).await;
    settle(&db).await;
    let run = only(&recette, id(&acme)).await;
    assert_eq!(run["outcome"], "done");
    let first = &run["passages"][0];
    assert_eq!(
        (&first["outcome"], &first["made"]),
        (&json!("failed"), &Value::Null)
    );
    assert_eq!(first["field"]["fr"], "Dossier");
    assert_eq!(made(&recette, TICKETS).await.len(), 0);
    assert_eq!(bodies(&site).len(), 1);
}

#[sqlx::test(migrations = false)]
async fn an_administrator_stops_one(pool: PgPool) {
    let db = db(&pool).await;
    let boxes = json!([
        to(wait("pause", 2, "days"), "succeeded", "ticket"),
        ticket("ticket", "Trop tard"),
    ]);
    let start = json!([{ "event": "account.created" }]);
    let input = automation("welcome", "Accueillir", start, boxes);
    let (_, recette, _) = set_up(&pool, &db, input).await;
    let company = inside(&pool, "Recette").await;
    let acme = customer(&recette, "ACME").await;
    settle(&db).await;
    let run = only(&recette, &acme).await;
    open(&recette).await;
    let role = json!({ "name": "Lecture", "permissions": ["accounts.read"] });
    let role = recette.ok("POST", "/roles", role).await;
    let ines = join_as(&recette, "ines", &role["id"]).await;
    close(&recette).await;
    let stop = format!("/workflows/automation-runs/{}/stop", id(&run));
    let answer = ines.send("POST", &stop, Value::Null).await;
    assert_eq!(why(&answer).0, 403);
    assert_eq!(only(&ines, &acme).await["stop"], Value::Null);
    assert_eq!(run["stop"]["names"]["fr"], "Arrêter « Accueillir »");

    recette.ok("POST", &stop, Value::Null).await;
    let run = only(&recette, &acme).await;
    assert_eq!(
        (&run["outcome"], &run["reason"]),
        (&json!("stopped"), &Value::Null)
    );
    assert_eq!(passages(&run), [("Attendre", 1, "stopped")]);
    assert_eq!(
        count(&company, "kernel.reminders WHERE rule_id IS NOT NULL").await,
        0
    );
    let answer = recette.send("POST", &stop, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "run_ended"));
    settle(&db).await;
    assert_eq!(made(&recette, TICKETS).await.len(), 0);
    assert_eq!(told(&recette, &acme).await, ["started", "stopped"]);
}

#[sqlx::test(migrations = false)]
async fn one_in_progress_ends_on_its_version(pool: PgPool) {
    let db = db(&pool).await;
    let boxes = json!([
        to(wait("pause", 1, "days"), "succeeded", "ticket"),
        ticket("ticket", "Avant"),
    ]);
    let start = json!([{ "event": "account.created", "guard": "client" }]);
    let input = automation("welcome", "Accueillir", start, boxes);
    let (_, recette, _) = set_up(&pool, &db, input.clone()).await;
    let company = inside(&pool, "Recette").await;
    let acme = customer(&recette, "ACME").await;
    settle(&db).await;

    open(&recette).await;
    let mut changed = input;
    changed["definition"]["boxes"][1] = ticket("ticket", "Après");
    recette.ok("PUT", WELCOME, update(1, &changed)).await;
    recette.ok("DELETE", WELCOME, Value::Null).await;
    // It goes on while the settings change.
    later(&company).await;
    settle(&db).await;
    assert_eq!(names(&made(&recette, TICKETS).await), ["Avant"]);
    assert_eq!(only(&recette, &acme).await["outcome"], "done");
}

#[sqlx::test(migrations = false)]
async fn an_archived_record_stops_it(pool: PgPool) {
    let db = db(&pool).await;
    let boxes = json!([
        to(wait("pause", 1, "days"), "succeeded", "ticket"),
        ticket("ticket", "Trop tard"),
    ]);
    let start = json!([{ "event": "account.created" }]);
    let input = automation("welcome", "Accueillir", start, boxes);
    let (_, recette, _) = set_up(&pool, &db, input).await;
    let company = inside(&pool, "Recette").await;
    let acme = customer(&recette, "ACME").await;
    settle(&db).await;
    let path = format!("/accounts/{acme}/archive");
    recette.ok("POST", &path, Value::Null).await;
    later(&company).await;
    settle(&db).await;
    let run = only(&recette, &acme).await;
    assert_eq!(
        (&run["outcome"], &run["reason"]["reason"]),
        (&json!("stopped"), &json!("run_archived"))
    );
    assert_eq!(made(&recette, TICKETS).await.len(), 0);
}

#[sqlx::test(migrations = false)]
async fn a_test_sends_nothing_by_surprise(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette, site, _) = set(&pool, &db, false).await;
    recette.ok("POST", SUPPORT, welcome()).await;
    close(&recette).await;
    let acme = customer(&recette, "ACME").await;
    settle(&db).await;
    let run = only(&recette, &acme).await;
    let last = &run["passages"][1];
    assert_eq!(
        (&last["outcome"], &last["example"]),
        (&json!("succeeded"), &json!(true))
    );
    assert_eq!(bodies(&site).len(), 0);
}

#[sqlx::test(migrations = false)]
async fn a_copy_goes_on_with_nothing(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, recette) = ready(&db).await;
    let boxes = json!([
        to(wait("pause", 1, "days"), "succeeded", "ticket"),
        ticket("ticket", "Une seule fois"),
    ]);
    let start = json!([{ "event": "account.created" }]);
    let input = automation("welcome", "Accueillir", start, boxes);
    recette.ok("POST", SUPPORT, input).await;
    let shown_there = norelia.client.ok("GET", "/environments", Value::Null).await;
    apply(&norelia, &named(&shown_there, "Recette"), &recette, "erase").await;
    let acme = customer(&norelia.client, "ACME").await;
    settle(&db).await;
    only(&norelia.client, &acme).await;
    let copy = norelia.copy(norelia.input("Essai")).await;
    let essai = norelia.within(&copy);
    let company = inside(&pool, "Essai").await;
    for table in ["workflows.runs", "workflows.pending", "workflows.passages"] {
        assert_eq!(count(&company, table).await, 0, "{table}");
    }
    let waits = "kernel.reminders WHERE rule_id IS NOT NULL";
    assert_eq!(count(&company, waits).await, 0);
    let coming = async |client: &Client| {
        let coming = client.ok("GET", "/events/coming", Value::Null).await;
        coming["items"].as_array().unwrap().len()
    };
    assert_eq!(
        (coming(&norelia.client).await, coming(&essai).await),
        (1, 0)
    );
    later(&inside(&pool, "Norélia").await).await;
    settle(&db).await;
    assert_eq!(made(&norelia.client, TICKETS).await.len(), 1);
    assert_eq!(made(&essai, TICKETS).await.len(), 0);
}

#[sqlx::test(migrations = false)]
async fn a_wait_that_could_not_be_is_refused(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    for (amount, unit) in [(0, "hours"), (366, "days")] {
        let boxes = json!([wait("pause", amount, unit)]);
        let input = automation("welcome", "Accueillir", json!([]), boxes);
        let answer = recette.send("POST", SUPPORT, input).await;
        let (status, on, _) = why(&answer);
        assert_eq!((status, &*on), (422, "definition.boxes[0].values.amount"));
    }
    let gone = automation(
        "welcome",
        "Accueillir",
        json!([]),
        json!([starts("next", "nobody", "record")]),
    );
    let answer = recette.send("POST", SUPPORT, gone).await;
    let on = "definition.boxes[0].context.automation";
    assert_eq!(why(&answer), refusal(422, on, "context_unknown"));
}

#[sqlx::test(migrations = false)]
async fn an_event_of_the_company_starts_one_on_the_linked_record(pool: PgPool) {
    let (place, _) = support(&pool).await;
    let recette = &place.recette;
    let start = json!([{ "event": EVENT, "follows": { "contact": MAIN } }]);
    let input = automation("welcome", "Accueillir", start, json!([call_back("call")]));
    recette.ok("POST", SUPPORT, input).await;
    close(recette).await;
    let acme = recette.create("ACME", None).await;
    let louise = contact(recette, "Louise", "Martin", Some(&acme)).await;
    let alone = contact(recette, "Paul", "Seul", None).await;
    for one in [&louise, &alone] {
        send_from(recette, Some(("contact", one))).await;
    }
    settle(&place.db).await;
    // What the event said was used, and it is about the account.
    let run = only(recette, &acme).await;
    assert_eq!(passages(&run), [("Créer une fiche", 1, "succeeded")]);
    assert_eq!(run["outcome"], "done");
    // Nothing to follow from the other one: its history says so.
    let path = format!("/contacts/{alone}/history");
    let history = recette.ok("GET", &path, Value::Null).await;
    let mut events = history.as_array().unwrap().iter();
    let refused = events.find(|one| one["kind"] == "workflow_refusal.automation");
    let after = &refused.unwrap()["changes"][0]["after"];
    assert_eq!(after["labels"]["fr"], "Accueillir");
    assert_eq!(after["why"]["reason"], "no_linked");
}
