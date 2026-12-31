//! The automations that a tenant sets in its modules. Nothing runs them yet.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::{BACKUPS, go_back, join_as};
use crate::batches::open;
use crate::business_events::{fields as fields_of, path as event_path};
use crate::common::{Client, db};
use crate::copies::named;
use crate::modules::{MODULES, change, files, module, refusal, why};
use crate::objects::{id, schema_of};
use crate::removal::apply;
use crate::workflow_actions::{TICKET, constant, copy, create, labels, link, ready};
use crate::workflow_events::{DONE, done, ready as with_event};
use crate::workflow_origins::{EVENT, MAIN, ON_EVENT, call_back, support};
use crate::workflow_services::{SMS, set};

const AUTOMATIONS: &str = "/workflows/module-automations";
const SUPPORT: &str = "/workflows/module-automations/support";
const WELCOME: &str = "/workflows/module-automations/support/welcome";

fn send(key: &str, message: Value) -> Value {
    json!({ "key": key, "service": SMS, "context": {},
            "values": { "number": constant(json!("0601020304")), "message": message } })
}

/// A ticket, then a message sent again up to three times, then the ticket is marked.
fn welcome() -> Value {
    let mut ticket = create(
        "ticket",
        TICKET,
        "Appeler le client",
        json!({ "extended.folder": copy("record.extended.folder"),
                "extended.account": link("record") }),
    );
    ticket["succeeded"] = json!({ "to": "message" });
    ticket["failed"] = json!({ "to": "tell" });
    let mut message = send("message", copy("record.fields.name"));
    message["failed"] =
        json!({ "to": "message", "limit": { "max": 3, "exit": { "box": "mark" } } });
    let mark = json!({ "key": "mark", "service": "crm:fill_field",
        "context": { "object": TICKET, "field": "extended.gravity" },
        "values": { "record": link("made.ticket"), "value": constant(json!(5)) } });
    json!({ "key": "welcome", "labels": labels("Accueillir un nouveau client"),
        "object": "account",
        "definition": {
            "starts": [{ "event": "account.created", "guard": "client" }],
            "boxes": [ticket, message, send("tell", constant(json!("Raté"))), mark],
        },
        "places": { "ticket": { "x": 0, "y": 120 }, "message": { "x": 280, "y": 120 } } })
}

fn update(version: i64, automation: &Value) -> Value {
    json!({ "version": version, "labels": automation["labels"],
            "definition": automation["definition"], "places": automation["places"] })
}

async fn all(client: &Client) -> Value {
    client.ok("GET", AUTOMATIONS, Value::Null).await
}

/// What the journal tells of the automations, the latest first.
async fn told(client: &Client) -> Vec<String> {
    let page = client.ok("GET", "/events", Value::Null).await;
    let events = page.as_array().unwrap().iter();
    let kinds = events.map(|event| event["event"].as_str().unwrap().to_owned());
    kinds
        .filter(|kind| kind.starts_with("automation."))
        .collect()
}

#[sqlx::test(migrations = false)]
async fn a_module_has_automations(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette, _, _) = set(&pool, &db, false).await;
    let made = recette.ok("POST", SUPPORT, welcome()).await;
    assert_eq!(made["version"], 1);
    assert_eq!(made["definition"]["boxes"][1]["failed"]["limit"]["max"], 3);
    assert_eq!(all(&recette).await, json!([made]));

    // Moving a box is kept, and is no new version.
    let mut moved = welcome();
    moved["places"]["message"] = json!({ "x": 420, "y": 160 });
    moved["places"]["gone"] = json!({ "x": 1, "y": 1 });
    let saved = recette.ok("PUT", WELCOME, update(1, &moved)).await;
    assert_eq!(saved["version"], 1);
    let places = json!({ "ticket": { "x": 0, "y": 120 }, "message": { "x": 420, "y": 160 } });
    assert_eq!(saved["places"], places);
    assert_eq!(all(&recette).await[0]["places"], places);
    // What it does is one.
    let mut changed = moved.clone();
    changed["definition"]["boxes"][1]["failed"]["limit"]["max"] = json!(5);
    let saved = recette.ok("PUT", WELCOME, update(1, &changed)).await;
    assert_eq!(saved["version"], 2);
    let answer = recette.send("PUT", WELCOME, update(1, &moved)).await;
    assert_eq!(why(&answer), refusal(409, "-", "automation_changed"));
    assert_eq!(answer.1["error"]["by"], "Claire");
    // The same thing again is nothing.
    recette.ok("PUT", WELCOME, update(2, &changed)).await;
    assert_eq!(
        told(&recette).await,
        [
            "automation.updated",
            "automation.updated",
            "automation.created"
        ]
    );

    // A single box, that nothing starts.
    let alone = json!({ "key": "alone", "labels": labels("Prévenir"), "object": "account",
        "definition": { "boxes": [send("tell", constant(json!("Bonjour")))] } });
    let alone = recette.ok("POST", SUPPORT, alone).await;
    assert_eq!(alone["definition"]["starts"], json!([]));
    let mut same = welcome();
    let answer = recette.send("POST", SUPPORT, same.clone()).await;
    assert_eq!(why(&answer), refusal(409, "key", "automation_key_taken"));
    same["key"] = json!("other");
    let answer = recette.send("POST", SUPPORT, same).await;
    assert_eq!(why(&answer), refusal(409, "labels.fr", "automation_exists"));
    // A workflow has its own names.
    let workflows = recette.ok("GET", "/workflows", Value::Null).await;
    assert_eq!(workflows.as_array().unwrap().len(), 1);

    recette.ok("DELETE", WELCOME, Value::Null).await;
    assert_eq!(all(&recette).await.as_array().unwrap().len(), 1);
    assert_eq!(recette.status("DELETE", WELCOME, Value::Null).await, 404);
}

#[sqlx::test(migrations = false)]
async fn what_could_not_work_is_refused_with_its_box(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette, _, _) = set(&pool, &db, false).await;
    let refused = async |field: &str, reason: &str, change: &dyn Fn(&mut Value)| {
        let mut wrong = welcome();
        change(&mut wrong["definition"]);
        let answer = recette.send("POST", SUPPORT, wrong).await;
        let field = format!("definition.{field}");
        let status = if reason == "box_key_taken" { 409 } else { 422 };
        assert_eq!(why(&answer), refusal(status, &field, reason), "{field}");
    };
    // A required field of the service.
    let field = "boxes[0].values.extended.folder";
    refused(field, "required", &|d| {
        let values = d["boxes"][0]["values"].as_object_mut().unwrap();
        values.remove("extended.folder");
    })
    .await;
    // A service, or what it works on, that is not there.
    refused("boxes[1].service", "unknown_service", &|d| {
        d["boxes"][1]["service"] = json!("m_postal:nothing");
    })
    .await;
    // Nothing leads there.
    refused("boxes[2]", "box_out_of_reach", &|d| {
        d["boxes"][0]["failed"] = Value::Null;
    })
    .await;
    // A way back without a number, then without what comes next.
    refused("boxes[1].failed.limit", "return_without_limit", &|d| {
        d["boxes"][1]["failed"] = json!({ "to": "ticket" });
    })
    .await;
    refused("boxes[1].failed.limit.max", "required", &|d| {
        d["boxes"][1]["failed"]["limit"]["max"] = Value::Null;
    })
    .await;
    refused("boxes[1].failed.limit.exit", "required", &|d| {
        d["boxes"][1]["failed"]["limit"]["exit"] = Value::Null;
    })
    .await;
    // The record of a box that never comes before.
    refused("boxes[0].values.extended.account", "box_done_after", &|d| {
        d["boxes"][0]["values"]["extended.account"] = link("made.ticket");
    })
    .await;
    refused("starts[0].event", "unknown_event", &|d| {
        d["starts"][0]["event"] = json!("account.vanished");
    })
    .await;
    assert_eq!(all(&recette).await, json!([]));

    // One that may not have been made is accepted: the screen warns.
    let mut unsure = welcome();
    unsure["definition"]["boxes"][2]["succeeded"] = json!({ "to": "mark" });
    recette.ok("POST", SUPPORT, unsure).await;
}

/// The names of what is told to use something, with what they are.
fn users(answer: &(StatusCode, Value)) -> Vec<(&str, &str)> {
    let users = answer.1["error"]["used_by"].as_array().unwrap().iter();
    users
        .map(|one| {
            (
                one["object"].as_str().unwrap(),
                one["labels"]["fr"].as_str().unwrap(),
            )
        })
        .collect()
}

#[sqlx::test(migrations = false)]
async fn what_an_automation_uses_stays(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette, _, service) = set(&pool, &db, false).await;
    // Only the automation uses them from now on.
    recette
        .ok("DELETE", "/workflows/support/installation", Value::Null)
        .await;
    let event = json!({ "module": "support", "key": "signed", "labels": labels("Contrat signé") });
    let event = recette.ok("POST", "/schemas/events", event).await;
    let mut automation = welcome();
    let starts = automation["definition"]["starts"].as_array_mut().unwrap();
    starts.push(json!({ "event": "event.signed" }));
    recette.ok("POST", SUPPORT, automation).await;

    let fields = schema_of(&recette, "m_support.ticket").await;
    let schema = fields.trim_end_matches("/fields");
    let schema = recette.ok("GET", schema, Value::Null).await;
    let mut found = schema["fields"].as_array().unwrap().iter();
    let gravity = found.find(|one| one["key"] == "gravity").unwrap();

    let uses = [("automation", "Accueillir un nouveau client")];
    let guards = recette.ok("GET", "/guards", Value::Null).await;
    for path in [
        format!("/services/{}", id(&service)),
        format!("/schemas/events/{}", id(&event)),
        format!("/guards/{}", id(&guards[0])),
        format!("{fields}/{}", id(gravity)),
    ] {
        let answer = recette.send("DELETE", &path, Value::Null).await;
        assert_eq!(why(&answer), refusal(409, "-", "setting_used"), "{path}");
        assert_eq!(users(&answer), uses, "{path}");
    }
    let shown = format!("/services/{}", id(&service));
    let shown = recette.ok("GET", &shown, Value::Null).await;
    assert_eq!(shown["used_by"][0]["object"], "automation");
    // Its module has to need the one of the service.
    let support = format!("{MODULES}/support");
    let alone = change("Support", &["base"]);
    let answer = recette.send("PUT", &support, alone.clone()).await;
    assert_eq!(why(&answer), refusal(409, "needs.postal", "module_in_use"));
    let expected = json!([{ "automation": labels("Accueillir un nouveau client") }]);
    assert_eq!(answer.1["error"]["uses"], expected);

    recette.ok("DELETE", WELCOME, Value::Null).await;
    recette.ok("PUT", &support, alone).await;
    let answer = recette.send("POST", SUPPORT, welcome()).await;
    let field = "definition.boxes[1].service";
    assert_eq!(why(&answer), refusal(422, field, "workflow_out_of_reach"));
    let path = format!("/services/{}", id(&service));
    recette.ok("DELETE", &path, Value::Null).await;
}

#[sqlx::test(migrations = false)]
async fn only_who_makes_modules_sets_them_in_a_test(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, recette, _, _) = set(&pool, &db, false).await;
    recette.ok("POST", SUPPORT, welcome()).await;
    let role = json!({ "name": "Lecture", "permissions": ["accounts.read"] });
    let role = recette.ok("POST", "/roles", role).await;
    let ines = join_as(&recette, "ines", &role["id"]).await;
    // Whoever is there reads them, and changes nothing.
    assert_eq!(all(&ines).await, all(&recette).await);
    // With the names of the services, and of what they are given.
    let services = "/workflows/automation-services/support";
    let shown = ines.ok("GET", services, Value::Null).await;
    let mut offers = shown.as_array().unwrap().iter();
    assert!(offers.any(|one| one["labels"]["fr"] == "Envoyer un SMS"));
    let fields = format!("{services}/{SMS}/fields");
    let shown = ines.ok("GET", &fields, Value::Null).await;
    assert_eq!(shown[0]["labels"]["fr"], "Numéro");
    for (method, path, body) in [
        ("POST", SUPPORT, welcome()),
        ("PUT", WELCOME, update(1, &welcome())),
        ("DELETE", WELCOME, Value::Null),
    ] {
        let answer = ines.send(method, path, body.clone()).await;
        assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));
        // In production nobody does.
        let answer = norelia.client.send(method, path, body).await;
        assert_eq!(why(&answer), refusal(409, "-", "settings_locked"));
    }
    assert_eq!(all(&recette).await[0]["version"], 1);
}

#[sqlx::test(migrations = false)]
async fn it_goes_to_the_other_environments(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, recette) = ready(&db).await;
    let claire = &norelia.client;
    // Without the service: putting one in production is another subject.
    let mut welcome = welcome();
    let boxes = welcome["definition"]["boxes"].as_array_mut().unwrap();
    for one in &mut boxes[1..3] {
        let folder = json!({ "extended.folder": copy("record.extended.folder") });
        let ticket = create(one["key"].as_str().unwrap(), TICKET, "Rappeler", folder);
        for part in ["service", "context", "values"] {
            one[part] = ticket[part].clone();
        }
    }
    recette.ok("POST", SUPPORT, welcome).await;
    let shown = claire.ok("GET", "/environments", Value::Null).await;
    let copy = named(&shown, "Recette");
    apply(&norelia, &copy, &recette, "erase").await;
    let stored = files(&pool, &norelia).await;
    assert!(stored["modules/support/workflows.automations.json"].is_string());
    // The same one, drawn the same way.
    let there = all(claire).await;
    assert_eq!(there, all(&recette).await);
    assert_eq!(there[0]["places"]["message"], json!({ "x": 280, "y": 120 }));

    // Gone from there with the next version, and back with a backup.
    open(&recette).await;
    recette.ok("DELETE", WELCOME, Value::Null).await;
    apply(&norelia, &copy, &recette, "erase").await;
    assert_eq!(all(claire).await, json!([]));
    let backups = claire.ok("GET", BACKUPS, Value::Null).await;
    go_back(claire, &backups[0]).await;
    assert_eq!(all(claire).await[0]["key"], "welcome");
}

#[sqlx::test(migrations = false)]
async fn it_starts_on_an_event_of_the_company_and_knows_who_sent_it(pool: PgPool) {
    let (place, event) = support(&pool).await;
    let recette = &place.recette;
    let wished = json!({ "type": "field", "field": "extended.wished_date", "is": "filled" });
    let guard = json!({ "key": "dated", "labels": labels("Date connue"), "object": ON_EVENT,
        "definition": { "matching": "all", "conditions": [wished] } });
    recette.ok("POST", "/guards", guard).await;
    let asked = |follows: Value| {
        // A link, a copy, a text and a date counted from the event.
        let first = call_back("call");
        json!({ "key": "welcome", "labels": labels("Accueillir un nouveau client"),
            "object": "account", "definition": { "boxes": [first],
                "starts": [{ "event": EVENT, "follows": follows, "guard": "dated" }] } })
    };

    // What could not work is refused where it is.
    let on = "definition.starts[0].follows.contact";
    for (link, reason) in [
        ("record.accounts", "follows_several"),
        ("record.nothing", "unknown_source"),
        ("record", "follows_another"),
        ("", "required"),
    ] {
        let input = asked(json!({ "contact": link }));
        let answer = recette.send("POST", SUPPORT, input).await;
        assert_eq!(why(&answer), refusal(422, on, reason), "{link}");
    }
    // Without a start that says it, nobody knows of a contact.
    let answer = recette.send("POST", SUPPORT, asked(json!({}))).await;
    let (status, field, reason) = why(&answer);
    assert_eq!((status, &*reason), (422, "unknown_source"));
    assert!(field.starts_with("definition.boxes[0].values."), "{field}");
    let mut other = asked(json!({ "contact": MAIN }));
    other["definition"]["starts"][0] = json!({ "event": "account.created", "guard": "dated" });
    let answer = recette.send("POST", SUPPORT, other).await;
    assert_eq!(why(&answer).0, 422);

    let made = asked(json!({ "contact": MAIN }));
    let saved = recette.ok("POST", SUPPORT, made).await;
    let start = &saved["definition"]["starts"][0];
    assert_eq!(start["follows"], json!({ "contact": MAIN }));

    // The event, its field, the link to the record to follow and the guard stay.
    let mut paths = vec![event_path(&event)];
    let schemas = recette.ok("GET", "/schemas", Value::Null).await;
    for (schema, key) in [
        (fields_of(&event), "wished_date"),
        (schema_of(recette, "contacts").await, "main_account"),
    ] {
        let mut all = schemas.as_array().unwrap().iter();
        let whole = all.find(|one| schema.contains(id(one))).unwrap();
        let mut known = whole["fields"].as_array().unwrap().iter();
        let one = known.find(|field| field["key"] == key).unwrap();
        paths.push(format!("{schema}/{}", id(one)));
    }
    let guards = recette.ok("GET", "/guards", Value::Null).await;
    let mut guards = guards.as_array().unwrap().iter();
    let dated = guards.find(|one| one["key"] == "dated").unwrap();
    paths.push(format!("/guards/{}", id(dated)));
    for path in &paths {
        let answer = recette.send("DELETE", path, Value::Null).await;
        assert_eq!(why(&answer).2, "setting_used", "{path}");
        // The guard uses the event too.
        let ours = ("automation", "Accueillir un nouveau client");
        assert!(users(&answer).contains(&ours), "{path}");
    }
}

#[sqlx::test(migrations = false)]
async fn it_sends_an_event_and_what_waits_for_it_is_known(pool: PgPool) {
    let db = db(&pool).await;
    let (recette, event, fields) = with_event(&db).await;
    let asked = |change: &dyn Fn(&mut Value)| {
        let mut sends = done();
        change(&mut sends);
        json!({ "key": "finish", "labels": labels("Finir"), "object": "account",
            "definition": { "boxes": [sends], "starts": [{ "event": "account.created" }] } })
    };

    // Refused as for a workflow, but told by its box.
    let first = "definition.boxes[0]";
    let refused: [(&dyn Fn(&mut Value), &str, &str); 3] = [
        (
            &|one| one["values"]["record"] = link("record.parent"),
            "values.record",
            "unsuited_source",
        ),
        (
            &|one| one["context"]["event"] = json!("m_follow_up.event:gone"),
            "context.event",
            "context_unknown",
        ),
        (
            &|one| one["values"]["extended.folder"] = json!({ "mode": "constant", "value": "" }),
            "values.extended.folder",
            "required",
        ),
    ];
    for (change, on, reason) in refused {
        let answer = recette.send("POST", SUPPORT, asked(change)).await;
        let on = format!("{first}.{on}");
        assert_eq!(why(&answer), refusal(422, &on, reason), "{answer:?}");
    }
    // Its module has to need the one of the event.
    let alone = SUPPORT.replace("support", "alone");
    let input = module("alone", "Seul", &["base"]);
    recette.ok("POST", MODULES, input).await;
    let answer = recette.send("POST", &alone, asked(&|_| {})).await;
    let on = format!("{first}.context.event");
    assert_eq!(why(&answer), refusal(422, &on, "workflow_out_of_reach"));

    // One sends it, the other one waits for it.
    recette.ok("POST", SUPPORT, asked(&|_| {})).await;
    let mut waits = asked(&|_| {});
    (waits["key"], waits["labels"]) = (json!("follow"), labels("Suivre"));
    waits["definition"] = json!({
        "boxes": [create("ticket", TICKET, "Appeler", json!({ "extended.folder": constant(json!("D-1")) }))],
        "starts": [{ "event": "event.installation_done" }] });
    recette.ok("POST", SUPPORT, waits).await;
    let all = recette.ok("GET", "/schemas/events", Value::Null).await;
    let mut own = all["own"].as_array().unwrap().iter();
    let known = own.find(|one| one["key"] == "installation_done").unwrap();
    for (side, name) in [("sent_by", "Finir"), ("heard_by", "Suivre")] {
        let uses = known[side].as_array().unwrap();
        assert_eq!(uses.len(), 1, "{side}");
        assert_eq!(uses[0]["object"], "automation");
        assert_eq!(uses[0]["labels"]["fr"], name);
    }

    // It stays, with the field that is filled in, and the need of its module.
    let path = event_path(&event);
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(why(&answer).2, "setting_used", "{DONE}");
    let who = users(&answer);
    assert!(who.contains(&("automation", "Finir")) && who.contains(&("automation", "Suivre")));
    let schemas = recette.ok("GET", "/schemas", Value::Null).await;
    let mut schemas = schemas.as_array().unwrap().iter();
    let schema = schemas.find(|one| fields.contains(id(one))).unwrap();
    let mut known = schema["fields"].as_array().unwrap().iter();
    let folder = known.find(|one| one["key"] == "folder").unwrap();
    let path = format!("{fields}/{}", id(folder));
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(why(&answer).2, "setting_used");
    assert_eq!(users(&answer), [("automation", "Finir")]);
}
