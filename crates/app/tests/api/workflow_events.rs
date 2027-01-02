//! The events of the tenant that the steps of a workflow send, and what comes of them.

use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::open;
use crate::common::{Client, db};
use crate::modules::{MODULES, change, module, refusal, why};
use crate::objects::{close, field, id};
use crate::workflow_actions::{
    SUPPORT, TICKET, TICKETS, WORKFLOWS, account, at, button, constant, copy, create, followed,
    labels, link, made, passages, press, ready as with_tickets, save, settle, step,
};

const EVENTS: &str = "/schemas/events";
pub const DONE: &str = "m_follow_up.event:follow_up.installation_done";
const VALUES: &str = "definition.steps[1].actions[0].values";

/// An event of a module. Gives where its fields are.
pub async fn event(client: &Client, module: &str, key: &str, name: &str) -> (Value, String) {
    let input = json!({ "module": module, "key": key, "labels": labels(name) });
    let made = client.ok("POST", EVENTS, input).await;
    let fields = format!("/schemas/{}/fields", made["schema_id"].as_str().unwrap());
    (made, fields)
}

/// « Support » needs « Suivi », that has the event « Installation terminée » with a folder,
/// that it asks for, a day, a mark and a title. Gives the event, and where its fields are.
pub async fn ready(db: &Db) -> (Client, Value, String) {
    let (_, recette) = with_tickets(db).await;
    let follow_up = module("follow_up", "Suivi", &["base"]);
    recette.ok("POST", MODULES, follow_up).await;
    needs(&recette, &["base", "follow_up"]).await;
    let (done, fields) = event(
        &recette,
        "follow_up",
        "installation_done",
        "Installation terminée",
    )
    .await;
    let mut folder = field("folder", "Dossier", "text");
    folder["required"] = json!(true);
    let mut mark = field("mark", "Note", "number");
    (mark["minimum"], mark["maximum"]) = (json!(1), json!(5));
    for input in [
        folder,
        field("day", "Jour", "date"),
        mark,
        field("title", "Titre", "text"),
    ] {
        recette.ok("POST", &fields, input).await;
    }
    (recette, done, fields)
}

async fn needs(client: &Client, needed: &[&str]) {
    let path = format!("{MODULES}/support");
    client.ok("PUT", &path, change("Support", needed)).await;
}

pub fn sends(key: &str, event: &str, others: Value) -> Value {
    let mut values = others;
    values["record"] = link("record");
    json!({ "key": key, "service": "crm:send_event", "values": values,
            "context": { "object": "account", "event": event } })
}

/// The event « Installation terminée », with something in each of its fields.
pub fn done() -> Value {
    let title = json!({ "mode": "text", "text": [
        { "text": "Chez " }, { "hole": { "source": "record.fields.name", "look": "uppercase" } } ] });
    let values = json!({ "extended.folder": copy("record.extended.folder"),
        "extended.day": { "mode": "date", "days": 0, "since": "entered" },
        "extended.mark": constant(json!(4)), "extended.title": title });
    sends("done", DONE, values)
}

/// « Installation », whose last step does this.
fn installation(actions: Value) -> Value {
    let mut closed = step("closed", "Terminée", json!([]));
    closed["actions"] = actions;
    let first = step("ready", "À préparer", json!([button("Terminer", "closed")]));
    json!({ "key": "installation", "labels": labels("Installation"), "object": "account",
        "definition": { "starts": [{ "event": "account.created" }], "steps": [first, closed] } })
}

/// A workflow with a single step, that these events start.
pub fn single(key: &str, name: &str, starts: &[&str], actions: Value) -> Value {
    let starts: Vec<_> = starts.iter().map(|one| json!({ "event": one })).collect();
    let mut only = step("only", &format!("Étape de {name}"), json!([]));
    only["actions"] = actions;
    json!({ "key": key, "labels": labels(name), "object": "account",
        "definition": { "multiple": true, "starts": starts, "steps": [only] } })
}

fn customer() -> Value {
    single(
        "customer",
        "Suivi client",
        &["event.follow_up.installation_done"],
        json!([]),
    )
}

/// What the history of an account says of this event, each time that it was sent from it.
async fn sent(client: &Client, account: &str, key: &str) -> Vec<Value> {
    let path = format!("/accounts/{account}/history");
    let history = client.ok("GET", &path, Value::Null).await;
    let events = history.as_array().unwrap().iter();
    let kind = format!("event.{key}");
    events.filter(|one| one["kind"] == *kind).cloned().collect()
}

#[sqlx::test(migrations = false)]
async fn the_end_of_a_workflow_starts_another_one(pool: PgPool) {
    let db = db(&pool).await;
    let (recette, _, _) = ready(&db).await;
    let input = installation(json!([done()]));
    recette.ok("POST", SUPPORT, input).await;
    recette.ok("POST", "/workflows/follow_up", customer()).await;
    // The event knows both of them.
    let all = recette.ok("GET", EVENTS, Value::Null).await;
    let own = &all["own"][0];
    assert_eq!(own["sent_by"][0]["labels"]["fr"], "Installation");
    assert_eq!(own["heard_by"][0]["labels"]["fr"], "Suivi client");
    close(&recette).await;

    let acme = account(&recette, "Acme", Some("D-7")).await;
    let other = account(&recette, "Quai", Some("D-8")).await;
    settle(&db).await;
    assert_eq!(press(&recette, &acme, 0).await.0, 204);
    settle(&db).await;
    let names = async |account: &str| {
        let shown = followed(&recette, "account", account).await;
        let shown = shown["workflows"].as_array().unwrap().iter();
        let mut names: Vec<_> = shown
            .map(|one| one["labels"]["fr"].as_str().unwrap().to_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(names(&acme).await, ["Installation", "Suivi client"]);
    assert_eq!(names(&other).await, ["Installation"]);

    // The history links them, both ways.
    let told = passages(&recette, &format!("/accounts/{acme}")).await;
    let (kind, started, _) = &told[0];
    assert_eq!(kind, "started");
    assert_eq!(started["workflow"]["fr"], "Suivi client");
    assert_eq!(started["by"]["labels"]["fr"], "Installation terminée");
    let from = json!({ "workflow": labels("Installation"), "to": labels("Terminée") });
    assert_eq!(started["by"]["from"], from);
    let (kind, advanced, _) = &told[1];
    assert_eq!(kind, "advanced");
    assert_eq!(
        advanced["sent_events"][0]["labels"]["fr"],
        "Installation terminée"
    );
    // Nothing sent the creation of the account.
    assert_eq!(told[2].1["by"]["from"], Value::Null);

    // The event has what it was given, and who sent it.
    let sent = sent(&recette, &acme, "follow_up.installation_done").await;
    assert_eq!(sent.len(), 1);
    let path = format!(
        "/events/{}",
        advanced["sent_events"][0]["id"].as_str().unwrap()
    );
    let kept = recette.ok("GET", &path, Value::Null).await.to_string();
    for value in ["D-7", "Chez ACME", "\"mark\":4", "Support"] {
        assert!(kept.contains(value), "{value}: {kept}");
    }
}

#[sqlx::test(migrations = false)]
async fn an_empty_field_stops_everything(pool: PgPool) {
    let db = db(&pool).await;
    let (recette, _, _) = ready(&db).await;
    let mut ticket = create(
        "ticket",
        TICKET,
        "Bilan",
        json!({ "extended.folder": constant(json!("D-1")) }),
    );
    ticket["key"] = json!("ticket");
    let input = installation(json!([ticket, done()]));
    recette.ok("POST", SUPPORT, input).await;
    recette.ok("POST", "/workflows/follow_up", customer()).await;
    close(&recette).await;
    let acme = account(&recette, "Acme", None).await;
    settle(&db).await;
    let answer = press(&recette, &acme, 0).await;
    assert_eq!(why(&answer), refusal(409, "-", "action_failed"));
    let error = &answer.1["error"];
    assert_eq!(error["on"]["fr"], "Dossier");
    assert_eq!(error["service"]["fr"], "Déclencher un évènement");
    assert_eq!(error["cause"]["reason"], "required");
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "ready");
    assert_eq!(made(&recette, TICKETS).await.len(), 0);
    assert!(
        sent(&recette, &acme, "follow_up.installation_done")
            .await
            .is_empty()
    );
    save(&recette, &acme, "prospect", Some("D-7")).await;
    settle(&db).await;
    assert_eq!(press(&recette, &acme, 0).await.0, 204);
    assert_eq!(
        sent(&recette, &acme, "follow_up.installation_done")
            .await
            .len(),
        1
    );
}

#[sqlx::test(migrations = false)]
async fn what_it_gives_is_checked_at_once(pool: PgPool) {
    let db = db(&pool).await;
    let (recette, ..) = ready(&db).await;
    let refused = async |change: &dyn Fn(&mut Value), field: &str, reason: &str| {
        let mut action = done();
        change(&mut action);
        let input = installation(json!([action]));
        let answer = recette.send("POST", SUPPORT, input).await;
        assert_eq!(why(&answer), refusal(422, field, reason));
    };
    let value = |key: &str| format!("{VALUES}.{key}");
    let folder = value("extended.folder");
    let given = |key: &'static str, value: Value| {
        move |action: &mut Value| action["values"][key] = value.clone()
    };
    let empty = given("extended.folder", constant(Value::Null));
    refused(&empty, &folder, "required").await;
    let far = given("extended.mark", constant(json!(9)));
    refused(&far, &value("extended.mark"), "number_out_of_range").await;
    let unknown = given("extended.nothing", constant(json!("a")));
    refused(&unknown, &value("extended.nothing"), "unknown_field").await;
    let date = given("extended.day", copy("record.fields.name"));
    refused(&date, &value("extended.day"), "unsuited_source").await;
    // It leaves from the record of the workflow, whatever is said.
    let fixed = given("record", constant(json!("a")));
    refused(&fixed, &value("record"), "unsuited_source").await;
    let context = "definition.steps[1].actions[0].context";
    let of = |key: &'static str, value: &'static str| {
        move |action: &mut Value| action["context"][key] = json!(value)
    };
    let event = format!("{context}.event");
    let gone = of("event", "m_follow_up.event:follow_up.nothing");
    refused(&gone, &event, "context_unknown").await;
    refused(&of("event", ""), &event, "context_missing").await;
    refused(&of("event", "accounts"), &event, "context_unknown").await;

    // The module has to say that it needs the one of the event.
    needs(&recette, &["base"]).await;
    refused(&|_| {}, &event, "workflow_out_of_reach").await;
    needs(&recette, &["base", "follow_up"]).await;
    recette
        .ok("POST", SUPPORT, installation(json!([done()])))
        .await;
}

#[sqlx::test(migrations = false)]
async fn an_event_that_nobody_hears_leaves_all_the_same(pool: PgPool) {
    let db = db(&pool).await;
    let (recette, ..) = ready(&db).await;
    recette
        .ok("POST", SUPPORT, installation(json!([done()])))
        .await;
    let all = recette.ok("GET", EVENTS, Value::Null).await;
    assert_eq!(all["own"][0]["heard_by"], json!([]));
    close(&recette).await;
    let acme = account(&recette, "Acme", Some("D-7")).await;
    settle(&db).await;
    assert_eq!(press(&recette, &acme, 0).await.0, 204);
    settle(&db).await;
    assert_eq!(at(&recette, &acme).await, "closed");
    assert_eq!(
        sent(&recette, &acme, "follow_up.installation_done")
            .await
            .len(),
        1
    );
}

#[sqlx::test(migrations = false)]
async fn two_workflows_that_answer_each_other_stop(pool: PgPool) {
    let db = db(&pool).await;
    let (recette, ..) = ready(&db).await;
    event(&recette, "support", "ping", "Aller").await;
    event(&recette, "support", "pong", "Retour").await;
    let sends = |event: &str| {
        let target = format!("m_support.event:support.{event}");
        json!([sends("next", &target, json!({}))])
    };
    let starts = ["account.created", "event.support.ping"];
    let first = single("first", "Premier", &starts, sends("pong"));
    recette.ok("POST", SUPPORT, first).await;
    let second = single("second", "Second", &["event.support.pong"], sends("ping"));
    recette.ok("POST", SUPPORT, second).await;
    close(&recette).await;
    let acme = account(&recette, "Acme", None).await;
    settle(&db).await;
    let count = async |key: &str| sent(&recette, &acme, key).await.len();
    assert_eq!(
        (count("support.pong").await, count("support.ping").await),
        (3, 3)
    );
    let shown = followed(&recette, "account", &acme).await;
    let failures = shown["failures"].as_array().unwrap();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0]["labels"]["fr"], "Premier");
    let reason = &failures[0]["reason"];
    assert_eq!(reason["reason"], "workflow_loop");
    assert_eq!(reason["to"]["fr"], "Étape de Premier");
    assert_eq!(reason["with"], json!([labels("Second")]));
    assert_eq!(shown["waiting"], false);
}

/// Too many of them for one to come back often enough: what an action sends would be the
/// event too many, that nothing would answer without a word.
#[sqlx::test(migrations = false)]
async fn a_long_round_is_told_on_the_record_too(pool: PgPool) {
    let db = db(&pool).await;
    let (recette, ..) = ready(&db).await;
    for rank in 0..4 {
        event(&recette, "support", &format!("turn_{rank}"), "Tour").await;
    }
    for rank in 0..4 {
        let own = format!("event.support.turn_{rank}");
        let mut starts = vec![own.as_str()];
        starts.extend((rank == 0).then_some("account.created"));
        let next = format!("m_support.event:support.turn_{}", (rank + 1) % 4);
        let actions = json!([sends("next", &next, json!({}))]);
        let name = format!("Tour {rank}");
        let input = single(&format!("turn_{rank}"), &name, &starts, actions);
        recette.ok("POST", SUPPORT, input).await;
    }
    close(&recette).await;
    let acme = account(&recette, "Acme", None).await;
    settle(&db).await;
    let shown = followed(&recette, "account", &acme).await;
    let failures = shown["failures"].as_array().unwrap();
    assert_eq!(failures.len(), 1);
    let reason = &failures[0]["reason"];
    assert_eq!(reason["reason"], "action_failed");
    assert_eq!(reason["cause"]["reason"], "chain_too_long");
    // Nothing is left for the administrators to sort out.
    let aside = recette.ok("GET", "/events/failures", Value::Null).await;
    assert_eq!(aside, json!([]));
}

#[sqlx::test(migrations = false)]
async fn a_step_done_again_sends_nothing_twice(pool: PgPool) {
    let db = db(&pool).await;
    let (recette, ..) = ready(&db).await;
    let waits = |key: &str, name: &str, event: &str| {
        let ticket = create(
            "ticket",
            TICKET,
            "Bilan",
            json!({ "extended.folder": copy("record.extended.folder") }),
        );
        let mut send = done();
        send["values"]["extended.folder"] = constant(json!("D-1"));
        // The one that can fail comes after it.
        single(key, name, &[event], json!([send, ticket]))
    };
    let by_event = waits("by_event", "Tout seul", "account.created");
    recette.ok("POST", SUPPORT, by_event).await;
    recette
        .ok("POST", SUPPORT, installation(json!([done()])))
        .await;
    close(&recette).await;
    let acme = account(&recette, "Acme", None).await;
    settle(&db).await;
    let count = async || {
        sent(&recette, &acme, "follow_up.installation_done")
            .await
            .len()
    };
    // Its ticket has no folder: the event did not leave either.
    let shown = followed(&recette, "account", &acme).await;
    let failure = &shown["failures"][0];
    assert_eq!(failure["reason"]["reason"], "action_failed");
    assert_eq!(count().await, 0);
    save(&recette, &acme, "prospect", Some("D-7")).await;
    let retry = format!("{WORKFLOWS}/failures/{}/retry", id(failure));
    recette.ok("POST", &retry, Value::Null).await;
    assert_eq!(count().await, 1);
    assert_eq!(
        recette.send("POST", &retry, Value::Null).await.0,
        404,
        "it is done"
    );
    settle(&db).await;
    assert_eq!(count().await, 1);

    // Two clicks on the same button, as it was shown.
    let shown = followed(&recette, "account", &acme).await;
    let all = shown["workflows"].as_array().unwrap();
    let one = all
        .iter()
        .find(|one| one["labels"]["fr"] == "Installation")
        .unwrap();
    let path = format!("{WORKFLOWS}/instances/{}/press", id(one));
    let body = json!({ "step": one["step"], "entered_at": one["entered_at"], "transition": 0 });
    let twice = tokio::join!(
        recette.send("POST", &path, body.clone()),
        recette.send("POST", &path, body.clone())
    );
    let mut codes = [twice.0.0.as_u16(), twice.1.0.as_u16()];
    codes.sort_unstable();
    assert_eq!(codes[0], 204);
    assert!(codes[1] >= 400, "{codes:?}");
    settle(&db).await;
    assert_eq!(count().await, 2);
}

#[sqlx::test(migrations = false)]
async fn what_a_version_sends_stays(pool: PgPool) {
    let db = db(&pool).await;
    let (recette, event, fields) = ready(&db).await;
    let mut lean = done();
    let values = lean["values"].as_object_mut().unwrap();
    values.remove("extended.title");
    recette
        .ok("POST", SUPPORT, installation(json!([lean])))
        .await;
    let event = format!("{EVENTS}/{}", id(&event));
    let schema = fields.strip_suffix("/fields").unwrap().to_owned();
    let of = async |key: &str| {
        let schema = recette.ok("GET", &schema, Value::Null).await;
        let all = schema["fields"].as_array().unwrap().iter();
        let field = all.clone().find(|one| one["key"] == key).unwrap().clone();
        (format!("{fields}/{}", id(&field)), field)
    };
    let ((mark, _), (title, asked)) = (of("mark").await, of("title").await);
    let refused = async |method: &str, path: &str, reason: &str| {
        let answer = recette.send(method, path, Value::Null).await;
        assert_eq!(why(&answer), refusal(409, "-", reason), "{path}");
        let used_by = &answer.1["error"]["used_by"];
        assert_eq!(used_by[0]["labels"]["fr"], "Installation");
    };
    refused("DELETE", &event, "setting_used").await;
    refused("DELETE", &mark, "setting_used").await;
    // Nor does the module of the event go away without naming the workflow.
    let path = format!("{MODULES}/support");
    let alone = change("Support", &["base"]);
    let answer = recette.send("PUT", &path, alone).await;
    assert_eq!(
        why(&answer),
        refusal(409, "needs.follow_up", "module_in_use")
    );
    // The workflow leaves the title empty: it cannot be asked for.
    let asked = json!({ "labels": asked["labels"], "multiple": false, "required": true,
                        "position": asked["position"] });
    let answer = recette.send("PUT", &title, asked).await;
    assert_eq!(why(&answer), refusal(409, "required", "event_not_filled"));

    close(&recette).await;
    // A record that still follows a version relies on it too.
    let acme = account(&recette, "Acme", Some("D-7")).await;
    settle(&db).await;
    open(&recette).await;
    let path = format!("{SUPPORT}/installation");
    recette.ok("DELETE", &path, Value::Null).await;
    refused("DELETE", &event, "setting_used").await;
    refused("DELETE", &mark, "setting_used").await;
    assert_eq!(
        recette.send("DELETE", &title, Value::Null).await.0,
        204,
        "nothing uses it"
    );
    close(&recette).await;
    assert_eq!(press(&recette, &acme, 0).await.0, 204);
    settle(&db).await;
    open(&recette).await;
    recette.ok("DELETE", &event, Value::Null).await;
}
