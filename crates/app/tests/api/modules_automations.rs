//! Programs build automations: all at once, or one thing at a time.

use axum::http::StatusCode;
use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::automations::WELCOME;
use crate::batches::open;
use crate::common::{Client, db};
use crate::copies::Company;
use crate::modules_building::{asked, names, parameter};
use crate::modules_fields;
use crate::modules_lists::{act, wrongs};
use crate::modules_menus::menu;
use crate::modules_pages::confirmation;
use crate::modules_view::{column, found, opened, section, value};
use crate::objects::close;
use crate::services::Site;
use crate::views::program;
use crate::workflow_actions::TICKET;
use crate::workflow_services::{SMS, set, settle};

const ALL: &str = "/workflows/module-automations";
const RIGHTS: [&str; 6] = [
    "schemas.write",
    "schemas.create_modules",
    "accounts.read",
    "accounts.write",
    "m_support:ticket.read",
    "m_support:ticket.write",
];

async fn done(client: &Client, on: &Value, action: &str, values: Value) -> Value {
    let (status, made) = act(client, on, action, values).await;
    assert_eq!(status, StatusCode::OK, "{action}: {made}");
    made
}

/// A message; when it fails, an hour goes by and it is sent again, three times at most. Then
/// a ticket is made.
fn welcome() -> Value {
    json!({
        "labels.fr": "Accueillir un nouveau client", "labels.en": "Welcome",
        "object": "account",
        "starts": [{ "event": "account.created", "guard": "client" }],
        "boxes": [
            { "key": "message", "service": SMS },
            { "service": "crm:wait" },
            { "service": "crm:create_record", "object": TICKET },
        ],
        "arrows": [
            { "box": "message", "when": "failed", "to": "box_1", "max": 3, "then": "box_2" },
            { "box": "box_1", "when": "succeeded", "to": "message" },
        ],
        "values": [
            { "box": "message", "field": "number", "value": "0601020304" },
            { "box": "message", "field": "message", "text": "Bonjour {record.fields.name}" },
            { "box": "box_1", "field": "amount", "value": "1" },
            { "box": "box_1", "field": "unit", "value": "hours" },
            { "box": "box_2", "field": "name", "value": "Appeler le client" },
            { "box": "box_2", "field": "extended.folder", "source": "record.extended.folder" },
            { "box": "box_2", "field": "extended.account", "source": "record" },
        ],
    })
}

async fn saved(client: &Client) -> Value {
    client.ok("GET", ALL, Value::Null).await[0].clone()
}

struct Built {
    recette: Client,
    claude: Client,
    support: Value,
    made: Value,
    _site: (Company, Site),
}

async fn built(pool: &PgPool, db: &Db) -> Built {
    let (norelia, recette, site, _) = set(pool, db, false).await;
    let claude = program(&recette, &RIGHTS).await;
    let support = found(&claude, "", "Support").await["key"].clone();
    let made = done(&claude, &support, "add_automation", welcome()).await;
    Built {
        recette,
        claude,
        support,
        made,
        _site: (norelia, site),
    }
}

async fn inside(client: &Client, automation: &Value, table: &str, key: &str) -> Value {
    let automation = opened(client, automation).await;
    let lines = section(&automation, table)["lines"].as_array().unwrap();
    let line = lines.iter().find(|line| line["values"]["key"] == key);
    line.unwrap_or_else(|| panic!("no {key} in {automation}"))["key"].clone()
}

fn note(made: &Value) -> &str {
    made["note"].as_str().unwrap()
}

fn sorted(answer: &(StatusCode, Value)) -> Vec<(String, String)> {
    let mut all = wrongs(answer);
    all.sort();
    all
}

fn told(field: &str, reason: &str) -> (String, String) {
    (field.to_owned(), reason.to_owned())
}

#[sqlx::test(migrations = false)]
async fn a_program_makes_a_whole_automation_at_once(pool: PgPool) {
    let Built {
        recette,
        claude,
        support,
        made,
        ..
    } = built(&pool, &db(&pool).await).await;
    assert!(note(&made).contains("version 1 de l'automatisme"), "{made}");
    // What the screen says to check stops nothing.
    let silent = "personne ne réagira : Attendre (box_1), ";
    assert!(note(&made).contains(silent), "{made}");
    assert_eq!(made["parts"]["added"].as_array().unwrap().len(), 6);

    let automation = saved(&recette).await;
    let boxes = &automation["definition"]["boxes"];
    assert_eq!(names(boxes, "key"), ["message", "box_1", "box_2"]);
    assert_eq!(
        boxes[0]["failed"],
        json!({ "to": "box_1", "limit": { "max": 3, "exit": { "box": "box_2" } } })
    );
    assert_eq!(boxes[2]["values"]["extended.account"]["mode"], "link");
    assert_eq!(automation["places"], json!({}));

    // Everything inside opens, with what can be done.
    let told_whole = opened(&claude, &made).await;
    assert_eq!(
        menu(&told_whole),
        ["arrange", "update", "add_start", "add_box", "delete"]
    );
    assert_eq!(
        column(section(&told_whole, "arrows"), "key"),
        "message/failed box_1/succeeded"
    );
    let second = inside(&claude, &made, "boxes", "box_1").await;
    let second = opened(&claude, &json!({ "key": second })).await;
    assert_eq!(menu(&second), ["link", "update", "start_here", "delete"]);
    assert_eq!(value(&second, "service"), "crm:wait");
    assert_eq!(column(section(&second, "values"), "field"), "amount unit");
    let arrow = section(&second, "arrows")["lines"][0].clone();
    let arrow = opened(&claude, &arrow).await;
    assert_eq!(menu(&arrow), ["update", "remove"]);

    // Everything that is wrong is told at once, and nothing is saved.
    let named = |mut automation: Value| {
        automation["labels.fr"] = json!("Autre");
        automation["labels.en"] = json!("Other");
        automation
    };
    let mut broken = named(welcome());
    broken["arrows"][0]["max"] = Value::Null;
    let nowhere = json!({ "box": "box_2", "when": "failed", "to": "nowhere" });
    broken["arrows"].as_array_mut().unwrap().push(nowhere);
    broken["values"][5]["field"] = json!("nothing");
    let answer = act(&claude, &support, "add_automation", broken).await;
    let all = sorted(&answer);
    for one in [
        told("arrows[0].max", "required"),
        told("arrows[2].to", "no_such_box"),
        told("values[5].field", "unknown_field"),
        told("values.box_2.extended.folder", "required"),
    ] {
        assert!(all.contains(&one), "{one:?} in {all:?}");
    }

    // An arrow goes back without a number of times.
    let mut endless = named(welcome());
    endless["arrows"][0] = json!({ "box": "message", "when": "failed", "to": "box_1" });
    endless["boxes"][2] = json!({ "key": "box_1" });
    endless["boxes"].as_array_mut().unwrap().remove(2);
    endless["values"].as_array_mut().unwrap().truncate(4);
    let answer = act(&claude, &support, "add_automation", endless).await;
    let all = wrongs(&answer);
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0].1, "return_without_limit");
    // Nothing leads to a box: it is named.
    let mut lost = named(welcome());
    lost["arrows"][0]["then"] = json!("end");
    let answer = act(&claude, &support, "add_automation", lost).await;
    assert_eq!(wrongs(&answer), [told("boxes[2].key", "box_out_of_reach")]);
    assert_eq!(answer.1["error"]["errors"][0]["key"], "box_2");
    let all = recette.ok("GET", ALL, Value::Null).await;
    assert_eq!(all.as_array().unwrap().len(), 1);
}

#[sqlx::test(migrations = false)]
async fn a_program_changes_one_thing_at_a_time(pool: PgPool) {
    let db = db(&pool).await;
    let Built {
        recette,
        claude,
        made,
        ..
    } = built(&pool, &db).await;
    let key = &made["key"];
    // The boxes that someone placed stay there.
    let mut placed = saved(&recette).await;
    let places = json!({ "message": { "x": 40, "y": 80 } });
    placed["places"] = places.clone();
    let input = crate::automations::update(1, &placed);
    recette.ok("PUT", WELCOME, input).await;

    // One more box, after the message. Each of its fields tells how it can be filled in.
    let given = json!({ "after": "message/succeeded", "service": "crm:create_record",
                        "object": TICKET });
    let form = modules_fields::given(&claude, key, "add_box", given.clone()).await;
    let after = parameter(&form, "after")["values"].as_array().unwrap();
    assert!(
        after.iter().any(|one| one["key"] == "message/succeeded"),
        "{form}"
    );
    let help = parameter(&form, "values")["help"].as_str().unwrap();
    for told in ["extended.folder", "obligatoire", "record.extended.folder"] {
        assert!(help.contains(told), "{told} in {help}");
    }
    let answer = act(&claude, key, "add_box", given.clone()).await;
    assert_eq!(
        sorted(&answer),
        [
            told("values.box_3.extended.folder", "required"),
            told("values.box_3.name", "required"),
        ]
    );
    let mut values = given;
    values["values"] = json!([
        { "field": "name", "text": "Suite de {record.fields.name}" },
        { "field": "extended.folder", "value": "D1" },
    ]);
    let third = done(&claude, key, "add_box", values).await;
    assert!(note(&third).contains("version 2"), "{third}");
    let now = saved(&recette).await;
    let boxes = &now["definition"]["boxes"];
    assert_eq!(boxes[0]["succeeded"]["to"], "box_3");
    assert_eq!(now["places"], places);
    let third = opened(&claude, &third).await;
    assert_eq!(value(&third, "object"), TICKET);

    // Another one uses what it made: this one may not have been made.
    let boxes = json!({
        "boxes": [{ "key": "mark", "service": "crm:fill_field", "object": TICKET,
                    "field": "extended.gravity" }],
        "arrows": [{ "box": "box_2", "when": "succeeded", "to": "mark" },
                   { "box": "box_3", "when": "succeeded", "to": "mark" }],
        "values": [{ "box": "mark", "field": "record", "source": "made.box_3" },
                   { "box": "mark", "field": "value", "value": "5" }],
    });
    let marked = done(&claude, key, "arrange", boxes).await;
    assert!(note(&marked).contains("version 3"), "{marked}");
    let unsure = "(mark) » se sert du résultat de";
    assert!(note(&marked).contains(unsure), "{marked}");
    assert!(note(&marked).contains("Toujours là"), "{marked}");
    assert_eq!(
        marked["parts"]["added"],
        json!([
            "arrows.box_2/succeeded",
            "arrows.box_3/succeeded",
            "boxes.mark"
        ])
    );

    // What an arrow says changes alone. Linking again takes the place of the one before.
    let back = inside(&claude, &made, "arrows", "message/failed").await;
    let answer = act(&claude, &back, "update", json!({ "max": 1000 })).await;
    assert_eq!(wrongs(&answer), [told("max", "out_of_range")]);
    done(&claude, &back, "update", json!({ "max": 5 })).await;
    let limit =
        |automation: &Value| automation["definition"]["boxes"][0]["failed"]["limit"].clone();
    let expected = json!({ "max": 5, "exit": { "box": "box_2" } });
    assert_eq!(limit(&saved(&recette).await), expected);
    let first = inside(&claude, &made, "boxes", "message").await;
    let values = json!({ "when": "failed", "to": "box_1" });
    let answer = act(&claude, &first, "link", values).await;
    let all = wrongs(&answer);
    assert_eq!(all[0].1, "return_without_limit", "{all:?}");
    let values = json!({ "when": "failed", "to": "box_1", "max": 2, "then": "box_2" });
    let linked = done(&claude, &first, "link", values).await;
    assert_eq!(value(&opened(&claude, &linked).await, "max"), 2);

    // A box goes with the arrows that lead to it, once this is confirmed.
    let mark = inside(&claude, &made, "boxes", "mark").await;
    let question = confirmation(&claude, &mark, "delete").await;
    assert!(
        question.contains("(box_2)") && question.contains("(box_3)"),
        "{question}"
    );
    let answer = act(&claude, &mark, "delete", json!({})).await;
    assert_eq!(wrongs(&answer), [told("confirmed", "required")]);
    done(&claude, &mark, "delete", json!({ "confirmed": true })).await;
    let now = saved(&recette).await;
    let boxes = &now["definition"]["boxes"];
    assert_eq!(names(boxes, "key"), ["message", "box_1", "box_2", "box_3"]);
    assert_eq!(boxes[3]["succeeded"], Value::Null);

    // It starts with the wait.
    let wait = inside(&claude, &made, "boxes", "box_1").await;
    done(&claude, &wait, "start_here", json!({})).await;
    let now = saved(&recette).await;
    assert_eq!(now["definition"]["boxes"][0]["key"], "box_1");

    // Without its start, something else has to run it.
    let start = inside(&claude, &made, "starts", "start_1").await;
    let alone = done(&claude, &start, "remove", json!({})).await;
    let who = "que si un workflow ou un autre automatisme le lance";
    assert!(note(&alone).contains(who), "{alone}");
    let values = json!({ "event": "account.updated" });
    let started = done(&claude, key, "add_start", values).await;
    assert!(!note(&started).contains(who), "{started}");
    let told = opened(&claude, &started).await;
    assert_eq!(value(&told, "event"), "account.updated");
}

#[sqlx::test(migrations = false)]
async fn a_program_deletes_an_automation_that_nothing_starts(pool: PgPool) {
    let db = db(&pool).await;
    let Built {
        recette,
        claude,
        made,
        ..
    } = built(&pool, &db).await;
    // The buttons of the screen say the same as the actions of a program.
    let path = format!("{ALL}/actions");
    let told = recette.ok("GET", &path, Value::Null).await;
    assert_eq!(told[2]["names"]["fr"], "Supprimer l'automatisme");
    assert_eq!(told[2]["off"], Value::Null);

    // A workflow starts it.
    let installation = recette.ok("GET", "/workflows", Value::Null).await;
    let name = installation[0]["labels"]["fr"].as_str().unwrap();
    let support = opened(&claude, &found(&claude, "", "Support").await).await;
    let workflow = crate::modules_view::line(section(&support, "workflow"), name)["key"].clone();
    let step = installation[0]["definition"]["steps"][0]["key"].clone();
    let values = json!({
        "actions": [{ "key": "greet", "step": step, "moment": "exit",
                      "service": "crm:start_automation",
                      "automation": "m_support.automation:welcome" }],
        "values": [{ "action": "greet", "field": "record", "source": "record" }],
    });
    done(&claude, &workflow, "arrange", values).await;
    let confirmed = json!({ "confirmed": true });
    let answer = act(&claude, &made["key"], "delete", confirmed.clone()).await;
    assert_eq!(answer.0, 409, "{answer:?}");
    assert_eq!(answer.1["error"]["reason"], "setting_used");
    assert!(answer.1.to_string().contains(name), "{answer:?}");
    let values = json!({ "actions": [{ "key": "greet", "service": "crm:create_record" }] });
    let answer = act(&claude, &workflow, "arrange", values).await;
    assert_eq!(answer.0, 422);
    let greet = opened(&claude, &json!({ "key": workflow })).await;
    let lines = section(&greet, "actions")["lines"].as_array().unwrap();
    let greet = lines.iter().find(|one| one["values"]["key"] == "greet");
    done(&claude, &greet.unwrap()["key"], "remove", json!({})).await;

    // One that runs, here because it waits first, finishes on its version, and the answer says so.
    let wait = inside(&claude, &made, "boxes", "box_1").await;
    done(&claude, &wait, "start_here", json!({})).await;
    close(&recette).await;
    let input = json!({ "name": "ACME", "status": "customer", "extended": { "folder": "D-1" } });
    recette.ok("POST", "/accounts", input).await;
    settle(&db).await;
    open(&recette).await;
    let form = asked(&claude, Some(&made["key"]), "update").await;
    assert_eq!(form["unavailable"], Value::Null, "{form}");
    let values = json!({ "labels.fr": "Accueillir" });
    let changed = done(&claude, &made["key"], "update", values).await;
    let running = "finissent sur une version d'avant : 1.";
    assert!(note(&changed).contains(running), "{changed}");
    let question = confirmation(&claude, &made["key"], "delete").await;
    assert!(question.contains("En cours : 1."), "{question}");
    done(&claude, &made["key"], "delete", confirmed).await;
    let all = recette.ok("GET", ALL, Value::Null).await;
    assert_eq!(all, json!([]));
}
