//! What a workflow does when a record enters a step or leaves it.

use chrono::{Days, Utc};
use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join_as;
use crate::batches::{norelia, open};
use crate::common::{Client, db};
use crate::copies::Company;
use crate::modules::{MODULES, change, module, refusal, why};
use crate::objects::{add, close, field, id, object, schema_of};

pub const WORKFLOWS: &str = "/workflows";
pub const SUPPORT: &str = "/workflows/support";
pub const TICKET: &str = "m_support:ticket";
pub const TICKETS: &str = "/records/support/ticket";
pub const DELIVERY: &str = "m_support:delivery";
pub const DELIVERIES: &str = "/records/support/delivery";

pub fn labels(name: &str) -> Value {
    json!({ "fr": name })
}

/// Norelia, with tickets and deliveries in a copy that is being changed. A ticket needs a
/// folder.
pub async fn ready(db: &Db) -> (Company, Client) {
    let norelia = norelia(db).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    open(&recette).await;
    let made = module("support", "Support", &["base"]);
    recette.ok("POST", MODULES, made).await;
    let delivery = object("delivery", "Livraison", "Livraisons");
    add(&recette, "support", delivery).await;
    add(&recette, "support", object("ticket", "Ticket", "Tickets")).await;

    let link = |key: &str, label: &str, target: &str| {
        let mut link = field(key, label, "link");
        link["target"] = json!(target);
        link
    };
    let deliveries = schema_of(&recette, "m_support.delivery").await;
    for input in [
        field("day", "Jour", "date"),
        link("account", "Compte", "accounts"),
    ] {
        recette.ok("POST", &deliveries, input).await;
    }
    let mut folder = field("folder", "Dossier", "text");
    folder["required"] = json!(true);
    let mut gravity = field("gravity", "Gravité", "number");
    (gravity["minimum"], gravity["maximum"]) = (json!(1), json!(5));
    let tickets = schema_of(&recette, "m_support.ticket").await;
    for input in [
        folder,
        gravity,
        field("due", "Échéance", "date"),
        link("account", "Compte", "accounts"),
        link("delivery", "Livraison", "m_support.delivery"),
    ] {
        recette.ok("POST", &tickets, input).await;
    }
    let accounts = schema_of(&recette, "accounts").await;
    recette
        .ok("POST", &accounts, field("folder", "Dossier", "text"))
        .await;
    let client = json!({ "type": "field", "field": "status", "is": "is", "value": "customer" });
    let guard = json!({ "labels": labels("Client"), "object": "account",
        "definition": { "matching": "all", "conditions": [client] } });
    recette.ok("POST", "/guards", guard).await;
    (norelia, recette)
}

pub fn constant(value: Value) -> Value {
    json!({ "mode": "constant", "value": value })
}

pub fn copy(source: &str) -> Value {
    json!({ "mode": "copy", "source": source })
}

pub fn link(source: &str) -> Value {
    json!({ "mode": "link", "source": source })
}

fn days(days: u16, since: &str) -> Value {
    json!({ "mode": "date", "days": days, "since": since })
}

pub fn create(key: &str, object: &str, name: &str, others: Value) -> Value {
    let mut values = others;
    values["name"] = constant(json!(name));
    json!({ "key": key, "service": "crm:create_record", "context": { "object": object },
            "values": values })
}

fn ticket(key: &str, name: &str) -> Value {
    let values = json!({ "extended.folder": copy("record.extended.folder"),
        "extended.account": link("record"), "extended.delivery": link("made.delivery"),
        "extended.due": copy("made.delivery.extended.day") });
    create(key, TICKET, name, values)
}

fn delivery() -> Value {
    let values = json!({ "extended.account": link("record"),
                         "extended.day": days(3, "entered") });
    create("delivery", DELIVERY, "Livraison de la tireuse", values)
}

pub fn step(key: &str, name: &str, transitions: Value) -> Value {
    json!({ "key": key, "labels": labels(name), "transitions": transitions })
}

pub fn button(name: &str, to: &str) -> Value {
    json!({ "button": { "labels": labels(name) }, "to": to })
}

/// From « À préparer » to « Clôturé ». « En cours » has a delivery then three tickets, and
/// something else is done on leaving it.
fn installation() -> Value {
    let mut running = step(
        "running",
        "En cours",
        json!([
            button("Clôturer", "closed"),
            { "event": "account.updated", "guard": "client", "to": "closed" },
        ]),
    );
    running["actions"] = json!([
        delivery(),
        ticket("deliver", "Livrer la tireuse"),
        ticket("plug", "Brancher la tireuse"),
        ticket("explain", "Former l'équipe"),
    ]);
    running["exit_actions"] = json!([create(
        "review",
        TICKET,
        "Bilan",
        json!({
            "extended.folder": copy("record.extended.folder"),
            "extended.delivery": link("made.delivery"),
            "extended.due": days(1, "left"),
        })
    )]);
    let mut closed = step("closed", "Clôturé", json!([]));
    closed["actions"] = json!([create(
        "thanks",
        TICKET,
        "Remercier",
        json!({
            "extended.folder": copy("made.review.extended.folder"),
        })
    )]);
    json!({ "key": "installation", "labels": labels("Installation"), "object": "account",
        "definition": {
            "starts": [{ "event": "account.created" }],
            "steps": [step("ready", "À préparer", json!([button("Lancer", "running")])),
                      running, closed],
        } })
}

pub async fn settle(db: &Db) {
    let dispatcher = crm_app::registry().unwrap().dispatcher(db.clone());
    dispatcher.run_pending().await.unwrap();
}

pub async fn account(client: &Client, name: &str, folder: Option<&str>) -> String {
    let account = json!({ "name": name, "status": "prospect",
                          "extended": { "folder": folder } });
    let made = client.ok("POST", "/accounts", account).await;
    id(&made).to_owned()
}

pub async fn save(client: &Client, account: &str, status: &str, folder: Option<&str>) {
    let path = format!("/accounts/{account}");
    let before = client.ok("GET", &path, Value::Null).await;
    let account = json!({ "name": before["name"], "status": status,
                          "extended": { "folder": folder } });
    let body = json!({ "version": before["version"], "account": account });
    client.ok("PUT", &path, body).await;
}

pub async fn followed(client: &Client, object: &str, record: &str) -> Value {
    let path = format!("{WORKFLOWS}/records/{object}/{record}");
    client.ok("GET", &path, Value::Null).await
}

pub async fn at(client: &Client, account: &str) -> String {
    let shown = followed(client, "account", account).await;
    shown["workflows"][0]["step"]
        .as_str()
        .unwrap_or("-")
        .to_owned()
}

pub async fn press(
    client: &Client,
    account: &str,
    transition: usize,
) -> (axum::http::StatusCode, Value) {
    let shown = followed(client, "account", account).await;
    let one = &shown["workflows"][0];
    let path = format!("{WORKFLOWS}/instances/{}/press", id(one));
    let body = json!({ "step": one["step"], "entered_at": one["entered_at"],
                       "transition": transition });
    client.send("POST", &path, body).await
}

/// The records of a list, by name, the first made first.
pub async fn made(client: &Client, list: &str) -> Vec<Value> {
    let page = client.ok("GET", list, Value::Null).await;
    let mut items = page["items"].as_array().unwrap().clone();
    items.sort_by_key(|one| id(one).to_owned());
    items
}

pub fn names(records: &[Value]) -> Vec<&str> {
    let names = records.iter().map(|one| one["name"].as_str().unwrap());
    names.collect()
}

pub async fn detail(client: &Client, list: &str, record: &Value) -> Value {
    let path = format!("{list}/{}", id(record));
    client.ok("GET", &path, Value::Null).await
}

/// What the workflow did last, each time that the history of a record tells of it.
pub async fn passages(client: &Client, path: &str) -> Vec<(String, Value, String)> {
    let path = format!("{path}/history");
    let history = client.ok("GET", &path, Value::Null).await;
    let events = history.as_array().unwrap().iter();
    let events = events.filter_map(|event| {
        let kind = event["kind"].as_str()?.strip_prefix("workflow_instance.")?;
        let changes = event["changes"].as_array()?.iter();
        let mut changes = changes.filter(|change| change["table_name"] == "workflows.instances");
        let last = changes.next_back()?["after"]["last"].clone();
        let actor = event["actor"].as_str().unwrap_or("-").to_owned();
        Some((kind.to_owned(), last, actor))
    });
    events.collect()
}

fn ids(records: &[Value]) -> Vec<&str> {
    records.iter().map(id).collect()
}

#[sqlx::test(migrations = false)]
async fn entering_a_step_makes_records(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    recette.ok("POST", SUPPORT, installation()).await;
    // Hugo has a right on the accounts only.
    let role = json!({ "name": "Ventes", "permissions": ["accounts.write"] });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(&recette, "hugo", &role["id"]).await;
    close(&recette).await;

    let acme = account(&hugo, "ACME", Some("D-7")).await;
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "ready");
    assert_eq!(hugo.status("GET", TICKETS, Value::Null).await, 403);
    assert_eq!(press(&hugo, &acme, 0).await.0, 204);
    assert_eq!(at(&recette, &acme).await, "running");

    // All four are there, filled in, and linked to the account and to the delivery.
    let deliveries = made(&recette, DELIVERIES).await;
    assert_eq!(names(&deliveries), ["Livraison de la tireuse"]);
    let day = (Utc::now().date_naive() + Days::new(3)).to_string();
    let shown = detail(&recette, DELIVERIES, &deliveries[0]).await;
    assert_eq!(shown["extended"]["day"], day);
    assert_eq!(shown["extended"]["account"], acme);
    let tickets = made(&recette, TICKETS).await;
    let expected = [
        "Livrer la tireuse",
        "Brancher la tireuse",
        "Former l'équipe",
    ];
    assert_eq!(names(&tickets), expected);
    for ticket in &tickets {
        let shown = detail(&recette, TICKETS, ticket).await;
        let expected = json!({ "account": acme, "delivery": id(&deliveries[0]), "due": day,
                               "folder": "D-7" });
        for (key, value) in expected.as_object().unwrap() {
            assert_eq!(shown["extended"][key], *value, "{shown}");
        }
        assert_eq!(shown["assigned_user_id"], Value::Null);
    }

    // The history of the account names them, and theirs says where they come from.
    let path = format!("/accounts/{acme}");
    let told = passages(&recette, &path).await;
    assert_eq!(told[0].0, "advanced");
    let all = told[0].1["made"].as_array().unwrap();
    let made_ids: Vec<_> = all.iter().map(id).collect();
    assert_eq!(made_ids, [ids(&deliveries), ids(&tickets)].concat());
    assert_eq!(all[0]["labels"]["fr"], "Livraison");
    assert_eq!(told[1].1.get("made"), None);
    let path = format!("{TICKETS}/{}", id(&tickets[0]));
    let told = passages(&recette, &path).await;
    assert_eq!(told.len(), 1);
    let (kind, last, actor) = &told[0];
    assert_eq!(kind, "records_made");
    assert_eq!(last["workflow"]["fr"], "Installation");
    assert_eq!(last["to"]["fr"], "En cours");
    assert_eq!(actor, "system:workflows.advancing");
    let history = format!("{path}/history");
    let history = recette.ok("GET", &history, Value::Null).await;
    let created = history.as_array().unwrap().iter();
    let mut created = created.filter(|event| event["kind"] == format!("{TICKET}.created"));
    let created = created.next().unwrap();
    assert_eq!(created["actor"], "system:workflows.advancing");

    // Pressed again as it was shown, or handled again: nothing more.
    settle(&db).await;
    settle(&db).await;
    assert_eq!(made(&recette, TICKETS).await.len(), 3);
}

#[sqlx::test(migrations = false)]
async fn a_step_shown_before_does_nothing_twice(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    recette.ok("POST", SUPPORT, installation()).await;
    close(&recette).await;
    let acme = account(&recette, "ACME", Some("D-7")).await;
    settle(&db).await;
    let shown = followed(&recette, "account", &acme).await;
    let one = &shown["workflows"][0];
    let path = format!("{WORKFLOWS}/instances/{}/press", id(one));
    let body = json!({ "step": one["step"], "entered_at": one["entered_at"], "transition": 0 });
    let (a, b) = tokio::join!(
        recette.send("POST", &path, body.clone()),
        recette.send("POST", &path, body.clone())
    );
    let mut both = [why(&a), why(&b)];
    both.sort();
    assert_eq!(
        both,
        [refusal(204, "-", "-"), refusal(409, "-", "step_changed")]
    );
    let again = recette.send("POST", &path, body).await;
    assert_eq!(why(&again), refusal(409, "-", "step_changed"));
    for _ in 0..3 {
        followed(&recette, "account", &acme).await;
        settle(&db).await;
    }
    assert_eq!(made(&recette, TICKETS).await.len(), 3);
    assert_eq!(made(&recette, DELIVERIES).await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn leaving_a_step_comes_first_whatever_the_way(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    recette.ok("POST", SUPPORT, installation()).await;
    close(&recette).await;
    for by_event in [false, true] {
        let before = made(&recette, TICKETS).await.len();
        let name = if by_event { "Quai" } else { "ACME" };
        let account = account(&recette, name, Some("D-7")).await;
        settle(&db).await;
        assert_eq!(press(&recette, &account, 0).await.0, 204);
        if by_event {
            // It does not meet the condition, then does.
            save(&recette, &account, "prospect", Some("D-8")).await;
            settle(&db).await;
            assert_eq!(at(&recette, &account).await, "running");
            save(&recette, &account, "customer", Some("D-8")).await;
            settle(&db).await;
        } else {
            assert_eq!(press(&recette, &account, 0).await.0, 204);
        }
        assert_eq!(at(&recette, &account).await, "closed");
        settle(&db).await;
        let tickets = made(&recette, TICKETS).await.split_off(before);
        assert_eq!(names(&tickets)[3..], ["Bilan", "Remercier"], "{by_event}");
        // The delivery of the step before is still known, and so is what was just made.
        let review = detail(&recette, TICKETS, &tickets[3]).await;
        let first = detail(&recette, TICKETS, &tickets[0]).await;
        assert_eq!(
            review["extended"]["delivery"],
            first["extended"]["delivery"]
        );
        let tomorrow = (Utc::now().date_naive() + Days::new(1)).to_string();
        assert_eq!(review["extended"]["due"], tomorrow);
        let thanks = detail(&recette, TICKETS, &tickets[4]).await;
        assert_eq!(
            thanks["extended"]["folder"],
            if by_event { "D-8" } else { "D-7" }
        );
        let path = format!("/accounts/{account}");
        let told = passages(&recette, &path).await;
        let all = told[0].1["made"].as_array().unwrap();
        let all: Vec<_> = all.iter().map(id).collect();
        assert_eq!(all, ids(&tickets[3..]));
    }
}

#[sqlx::test(migrations = false)]
async fn an_action_that_fails_leaves_the_record_where_it_is(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    recette.ok("POST", SUPPORT, installation()).await;
    // Another one that starts on its own, with what lacks too.
    let mut only = step("only", "Seule", json!([]));
    only["actions"] = json!([create(
        "one",
        TICKET,
        "Rappeler",
        json!({
        "extended.folder": copy("record.extended.folder") })
    )]);
    let welcome = json!({ "key": "welcome", "labels": labels("Accueil"), "object": "account",
        "definition": { "starts": [{ "event": "account.created" }], "steps": [only] } });
    recette.ok("POST", SUPPORT, welcome).await;
    let role = json!({ "name": "Lecture", "permissions": ["accounts.read"] });
    let role = recette.ok("POST", "/roles", role).await;
    let lea = join_as(&recette, "lea", &role["id"]).await;
    close(&recette).await;

    let acme = account(&recette, "ACME", None).await;
    settle(&db).await;
    let shown = followed(&recette, "account", &acme).await;
    // The other workflow started all the same.
    assert_eq!(shown["workflows"].as_array().unwrap().len(), 1);
    assert_eq!(shown["waiting"], false);
    let failure = &shown["failures"][0];
    assert_eq!(failure["labels"]["fr"], "Accueil");
    assert_eq!(failure["by"]["object"]["fr"], "Compte");
    assert_eq!(failure["instance_id"], Value::Null);
    assert_eq!(failure["reason"]["reason"], "action_failed");
    assert_eq!(failure["reason"]["name"], "Rappeler");

    // By a button: nothing is made, and it says which record and which field.
    let refused = press(&recette, &acme, 0).await;
    assert_eq!(why(&refused), refusal(409, "-", "action_failed"));
    let error = &refused.1["error"];
    assert_eq!(error["to"]["fr"], "En cours");
    assert_eq!(error["object"]["fr"], "Ticket");
    assert_eq!(error["name"], "Livrer la tireuse");
    assert_eq!(error["on"]["fr"], "Dossier");
    assert_eq!(error["cause"]["reason"], "required");
    assert_eq!(
        (&error["rank"], &error["moment"]),
        (&json!(2), &json!("enter"))
    );
    assert_eq!(at(&recette, &acme).await, "ready");
    assert!(made(&recette, DELIVERIES).await.is_empty());
    assert!(made(&recette, TICKETS).await.is_empty());

    // Not before it is corrected.
    let retry = format!("{WORKFLOWS}/failures/{}/retry", id(failure));
    let again = recette.send("POST", &retry, Value::Null).await;
    assert_eq!(why(&again), refusal(409, "-", "action_failed"));
    save(&recette, &acme, "prospect", Some("D-9")).await;
    settle(&db).await;
    assert_eq!(lea.status("POST", &retry, Value::Null).await, 403);
    recette.ok("POST", &retry, Value::Null).await;
    assert_eq!(recette.status("POST", &retry, Value::Null).await, 404);
    let shown = followed(&recette, "account", &acme).await;
    assert_eq!(shown["failures"], json!([]));
    assert_eq!(shown["workflows"].as_array().unwrap().len(), 2);
    assert_eq!(names(&made(&recette, TICKETS).await), ["Rappeler"]);

    // On leaving, by an event: the step stays, and the failure goes once it is done.
    let quai = account(&recette, "Quai", Some("D-1")).await;
    settle(&db).await;
    let ours = |shown: &Value| {
        let mut all = shown["workflows"].as_array().unwrap().iter();
        let one = all.find(|one| one["labels"]["fr"] == "Installation");
        one.unwrap().clone()
    };
    let one = ours(&followed(&recette, "account", &quai).await);
    let path = format!("{WORKFLOWS}/instances/{}/press", id(&one));
    let body = json!({ "step": "ready", "entered_at": one["entered_at"], "transition": 0 });
    recette.ok("POST", &path, body).await;
    let before = made(&recette, TICKETS).await.len();
    save(&recette, &quai, "customer", None).await;
    settle(&db).await;
    let shown = followed(&recette, "account", &quai).await;
    assert_eq!(ours(&shown)["step"], "running");
    let failure = &shown["failures"][0];
    assert_eq!(failure["instance_id"], id(&one));
    assert_eq!(failure["reason"]["moment"], "exit");
    assert_eq!(failure["reason"]["name"], "Bilan");
    assert_eq!(made(&recette, TICKETS).await.len(), before);
    // The events that come next are still handled.
    save(&recette, &quai, "customer", Some("D-2")).await;
    settle(&db).await;
    let shown = followed(&recette, "account", &quai).await;
    assert_eq!(ours(&shown)["step"], "closed");
    assert_eq!(shown["failures"], json!([]));
}

#[sqlx::test(migrations = false)]
async fn what_changed_that_day_is_what_is_tried_again(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let mut only = step("only", "Seule", json!([]));
    let values = json!({ "extended.folder": copy("record.extended.folder") });
    only["actions"] = json!([create("one", TICKET, "Rappeler", values)]);
    let change = json!({ "field": "status", "from": "prospect", "to": "customer" });
    let start = json!({ "event": "account.updated", "change": change });
    let welcome = json!({ "key": "welcome", "labels": labels("Accueil"), "object": "account",
        "definition": { "starts": [start], "steps": [only] } });
    recette.ok("POST", SUPPORT, welcome).await;
    close(&recette).await;

    let acme = account(&recette, "ACME", None).await;
    save(&recette, &acme, "customer", None).await;
    settle(&db).await;
    let shown = followed(&recette, "account", &acme).await;
    let failure = &shown["failures"][0];
    assert_eq!(failure["reason"]["reason"], "action_failed");
    // Its status does not change again: only the folder that lacked is filled in.
    save(&recette, &acme, "customer", Some("D-1")).await;
    settle(&db).await;
    let shown = followed(&recette, "account", &acme).await;
    assert_eq!(shown["workflows"], json!([]));
    let retry = format!("{WORKFLOWS}/failures/{}/retry", id(failure));
    recette.ok("POST", &retry, Value::Null).await;
    let shown = followed(&recette, "account", &acme).await;
    assert_eq!(shown["failures"], json!([]));
    assert_eq!(shown["workflows"].as_array().unwrap().len(), 1);
    assert_eq!(names(&made(&recette, TICKETS).await), ["Rappeler"]);
}

#[sqlx::test(migrations = false)]
async fn what_an_action_uses_is_checked(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let running = |list: &str, rank: usize, change: &dyn Fn(&mut Value)| {
        let mut input = installation();
        change(&mut input["definition"]["steps"][1][list][rank]);
        input
    };
    let set = |key: &'static str, value: Value| {
        move |action: &mut Value| action["values"][key] = value.clone()
    };
    let values = "definition.steps[1].actions[1].values";
    for (key, value, reason) in [
        ("extended.folder", Value::Null, "required"),
        ("extended.folder", constant(json!("")), "required"),
        ("extended.nothing", constant(json!(1)), "unknown_field"),
        (
            "extended.gravity",
            constant(json!(9)),
            "number_out_of_range",
        ),
        (
            "extended.gravity",
            copy("record.extended.folder"),
            "unsuited_source",
        ),
        (
            "extended.gravity",
            copy("record.extended.nothing"),
            "unknown_source",
        ),
        (
            "extended.account",
            constant(json!("ACME")),
            "no_fixed_record",
        ),
        (
            "assigned_user_id",
            constant(json!("Hugo")),
            "no_fixed_record",
        ),
        ("extended.account", link("made.delivery"), "unsuited_source"),
        ("extended.account", link("made.nothing"), "unknown_source"),
        ("extended.delivery", link("record"), "unsuited_source"),
        ("extended.delivery", link("made.deliver"), "made_after"),
        ("extended.delivery", link("made.explain"), "made_after"),
        // No event leads there.
        ("extended.account", link("event.account"), "unknown_source"),
        ("extended.due", days(3, "left"), "unsuited_source"),
        ("extended.folder", days(3, "entered"), "unsuited_source"),
    ] {
        let input = running("actions", 1, &|action| {
            let values = action["values"].as_object_mut().unwrap();
            match &value {
                Value::Null => drop(values.remove(key)),
                value => drop(values.insert(key.to_owned(), value.clone())),
            }
        });
        let answer = recette.send("POST", SUPPORT, input).await;
        let expected = refusal(422, &format!("{values}.{key}"), reason);
        assert_eq!(why(&answer), expected, "{value}");
    }
    // Moved before the one that it uses: refused, and it tells which one.
    let mut moved = installation();
    let actions = moved["definition"]["steps"][1]["actions"].as_array_mut();
    actions.unwrap().swap(0, 1);
    let answer = recette.send("POST", SUPPORT, moved).await;
    let error = &answer.1["error"];
    // The first field that uses it.
    assert!(
        why(&answer)
            .1
            .starts_with("definition.steps[1].actions[0].values.extended.d")
    );
    assert_eq!(error["reason"], "made_after");
    assert_eq!(error["step"]["fr"], "En cours");
    assert_eq!(
        (&error["rank"], &error["moment"]),
        (&json!(2), &json!("enter"))
    );

    let action = "definition.steps[1].actions[1]";
    for (change, place, reason) in [
        (
            json!(["service", "crm:nothing"]),
            "service",
            "unknown_service",
        ),
        (json!(["guard", "nothing"]), "guard", "unknown_guard"),
        (json!(["key", "delivery"]), "key", "action_key_taken"),
        (
            json!(["context", { "object": "invoice" }]),
            "context.object",
            "context_unknown",
        ),
    ] {
        let input = running("actions", 1, &|action| {
            action[change[0].as_str().unwrap()] = change[1].clone();
        });
        let answer = recette.send("POST", SUPPORT, input).await;
        let (_, field, why) = why(&answer);
        assert_eq!(
            (field, why),
            (format!("{action}.{place}"), reason.to_owned())
        );
    }

    // The module has to say that it needs what its actions make.
    recette
        .ok("POST", MODULES, module("sales", "Ventes", &["base"]))
        .await;
    let answer = recette
        .send("POST", "/workflows/sales", installation())
        .await;
    let place = "definition.steps[1].actions[0].context.object";
    assert_eq!(why(&answer), refusal(422, place, "workflow_out_of_reach"));
    let needs = change("Ventes", &["base", "support"]);
    recette.ok("PUT", &format!("{MODULES}/sales"), needs).await;

    // What it uses cannot go away.
    let input = running("actions", 1, &set("extended.gravity", constant(json!(2))));
    recette.ok("POST", "/workflows/sales", input).await;
    let tickets = schema_of(&recette, "m_support.ticket").await;
    let accounts = schema_of(&recette, "accounts").await;
    for (fields, key) in [
        (&tickets, "gravity"),
        (&tickets, "delivery"),
        (&accounts, "folder"),
    ] {
        let schema = fields.trim_end_matches("/fields");
        let shown = recette.ok("GET", schema, Value::Null).await;
        let mut shown = shown["fields"].as_array().unwrap().iter();
        let one = shown.find(|one| one["key"] == key).unwrap();
        let path = format!("{fields}/{}", id(one));
        let answer = recette.send("DELETE", &path, Value::Null).await;
        assert_eq!(why(&answer), refusal(409, "-", "setting_used"), "{key}");
    }
    let path = format!("{MODULES}/support/objects/delivery");
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(answer.0, 409, "{}", answer.1);

    // What each type of record leads to, for the screens.
    let relations = recette
        .ok(
            "GET",
            &format!("{WORKFLOWS}/relations/{TICKET}"),
            Value::Null,
        )
        .await;
    let relations = relations.as_array().unwrap().iter();
    let relations: Vec<_> = relations
        .map(|one| {
            (
                one["key"].as_str().unwrap(),
                one["object"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        relations,
        [
            ("record.extended.account", "account"),
            ("record.extended.delivery", DELIVERY)
        ]
    );
}

#[sqlx::test(migrations = false)]
async fn an_action_fills_in_the_record_itself(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let tickets = |list: Value| {
        json!({ "key": "handling", "labels": labels("Traitement"), "object": TICKET,
            "definition": { "starts": [{ "event": format!("{TICKET}.created") }],
                "steps": [{ "key": "only", "labels": labels("Seule"), "transitions": [],
                            "actions": list }] } })
    };
    let fill = |key: &str, field: &str, value: Value| {
        json!({ "key": key, "service": "crm:fill_field",
            "context": { "object": TICKET, "field": field },
            "values": { "record": link("record"), "value": value } })
    };
    let mut skipped = fill("skipped", "extended.gravity", constant(json!(5)));
    skipped["guard"] = json!("grave");
    let list = json!([
        skipped,
        fill("due", "extended.due", days(0, "entered")),
        // From the record that it leads to.
        fill("folder", "extended.folder", copy("record.extended.account.extended.folder")),
        { "key": "owner", "service": "crm:assign_owner", "context": { "object": TICKET },
          "values": { "record": link("record"),
                      "user": copy("record.extended.account.fields.assigned_user_id") } },
        fill("gravity", "extended.gravity", constant(json!(4))),
    ]);
    let grave = json!({ "type": "field", "field": "extended.gravity", "is": "above", "value": 3 });
    let guard = json!({ "labels": labels("Grave"), "object": TICKET,
        "definition": { "matching": "all", "conditions": [grave] } });
    recette.ok("POST", "/guards", guard).await;
    recette.ok("POST", SUPPORT, tickets(list)).await;
    close(&recette).await;

    let me = recette.ok("GET", "/users", Value::Null).await;
    let me = me["items"].as_array().or(me.as_array()).unwrap()[0].clone();
    let account = json!({ "name": "ACME", "status": "customer", "assigned_user_id": id(&me),
                          "extended": { "folder": "D-3" } });
    let account = recette.ok("POST", "/accounts", account).await;
    let ticket = json!({ "name": "Panne", "assigned_user_id": null,
                         "extended": { "folder": "?", "account": id(&account) } });
    let ticket = recette.ok("POST", TICKETS, ticket).await;
    settle(&db).await;
    let shown = followed(&recette, TICKET, id(&ticket)).await;
    assert_eq!(shown["failures"], json!([]));
    let shown = detail(&recette, TICKETS, &ticket).await;
    assert_eq!(shown["assigned_user_id"], *id(&me));
    assert_eq!(shown["extended"]["folder"], "D-3");
    assert_eq!(shown["extended"]["gravity"], 4);
    assert_eq!(
        shown["extended"]["due"],
        Utc::now().date_naive().to_string()
    );
}

#[sqlx::test(migrations = false)]
async fn a_workflow_that_answers_itself_stops(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    // Each ticket makes another one.
    let mut only = step("only", "Seule", json!([]));
    only["actions"] = json!([create(
        "next",
        TICKET,
        "Suivant",
        json!({
        "extended.folder": copy("record.extended.folder") })
    )]);
    let endless = json!({ "key": "endless", "labels": labels("Sans fin"), "object": TICKET,
        "definition": { "starts": [{ "event": format!("{TICKET}.created") }],
                        "steps": [only] } });
    recette.ok("POST", SUPPORT, endless).await;
    close(&recette).await;
    let first = json!({ "name": "Premier", "assigned_user_id": null,
                        "extended": { "folder": "D-1" } });
    recette.ok("POST", TICKETS, first).await;
    settle(&db).await;
    let tickets = made(&recette, TICKETS).await;
    assert_eq!(
        names(&tickets),
        ["Premier", "Suivant", "Suivant", "Suivant"]
    );
    let last = followed(&recette, TICKET, id(&tickets[3])).await;
    assert_eq!(last["workflows"], json!([]));
    assert_eq!(last["failures"][0]["reason"]["reason"], "workflow_loop");
    assert_eq!(last["failures"][0]["reason"]["to"]["fr"], "Seule");
    // Someone who wants one more round has it.
    let retry = format!("{WORKFLOWS}/failures/{}/retry", id(&last["failures"][0]));
    recette.ok("POST", &retry, Value::Null).await;
    // Another one starts afresh.
    let other = json!({ "name": "Autre", "assigned_user_id": null,
                        "extended": { "folder": "D-1" } });
    let other = recette.ok("POST", TICKETS, other).await;
    settle(&db).await;
    let shown = followed(&recette, TICKET, id(&other)).await;
    assert_eq!(shown["workflows"][0]["step"], "only");
}

#[sqlx::test(migrations = false)]
async fn an_action_uses_what_the_event_is_about(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let tickets = schema_of(&recette, "m_support.ticket").await;
    let mut contact = field("contact", "Contact", "link");
    contact["target"] = json!("contacts");
    recette.ok("POST", &tickets, contact).await;
    let mut only = step("only", "Seule", json!([]));
    only["actions"] = json!([create(
        "call",
        TICKET,
        "Appeler",
        json!({
        "extended.folder": copy("event.contact.fields.last_name"),
        "extended.contact": link("event.contact") })
    )]);
    let welcome = json!({ "key": "welcome", "labels": labels("Accueil"), "object": "account",
        "definition": { "starts": [{ "event": "contact.account_added" }], "steps": [only] } });
    recette.ok("POST", SUPPORT, welcome).await;
    close(&recette).await;
    let acme = account(&recette, "ACME", None).await;
    let contact = json!({ "contact": { "first_name": "Zoé", "last_name": "Dupont" } });
    let contact = recette.ok("POST", "/contacts", contact).await;
    let links = format!("/contacts/{}/accounts", id(&contact));
    let link = json!({ "account_id": acme });
    assert_eq!(recette.status("POST", &links, link).await, 204);
    settle(&db).await;
    let all = made(&recette, TICKETS).await;
    assert_eq!(names(&all), ["Appeler"]);
    let shown = detail(&recette, TICKETS, &all[0]).await;
    assert_eq!(shown["extended"]["contact"], *id(&contact));
    assert_eq!(shown["extended"]["folder"], "Dupont");
}
