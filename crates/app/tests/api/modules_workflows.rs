//! Programs build workflows: all at once, or one thing at a time.

use axum::http::StatusCode;
use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::api_keys::{key, profile};
use crate::batches::{hold, open, release};
use crate::common::{Client, db};
use crate::modules::{MODULES, module, refusal, why};
use crate::modules_building::{asked, at, names, parameter};
use crate::modules_fields;
use crate::modules_lists::{act, wrongs};
use crate::modules_menus::menu;
use crate::modules_pages::confirmation;
use crate::modules_view::{column, found, opened, section, value};
use crate::objects::{add, close, object};
use crate::views::program;
use crate::workflow_actions::{DELIVERY, TICKET, TICKETS, WORKFLOWS, account, link, ready, settle};

const RIGHTS: [&str; 6] = [
    "schemas.write",
    "schemas.create_modules",
    "accounts.read",
    "accounts.write",
    "m_support:ticket.read",
    "m_support:delivery.read",
];

async fn done(client: &Client, on: &Value, action: &str, values: Value) -> Value {
    let (status, made) = act(client, on, action, values).await;
    assert_eq!(status, StatusCode::OK, "{action}: {made}");
    made
}

/// « Urgent » on a ticket, and « Planned » on a delivery.
async fn guards(recette: &Client) {
    let grave = json!({ "type": "field", "field": "extended.gravity", "is": "above", "value": 3 });
    let planned = json!({ "type": "field", "field": "extended.day", "is": "filled" });
    for (name, object, condition) in [("Urgent", TICKET, grave), ("Planned", DELIVERY, planned)] {
        let guard = json!({ "labels": { "fr": name }, "object": object,
            "definition": { "matching": "all", "conditions": [condition] } });
        recette.ok("POST", "/guards", guard).await;
    }
}

const TAKEN: &str = "m_support:ticket.restored";
const CLOSED: &str = "m_support:ticket.archived";

/// « Résolution d'un ticket »: three steps, an event with two cases, two others and an action.
fn resolution() -> Value {
    json!({
        "labels.fr": "Résolution d'un ticket", "labels.en": "Ticket resolution",
        "object": TICKET,
        "starts": [{ "event": "m_support:ticket.created" }],
        "steps": [
            { "labels.fr": "À trier", "labels.en": "To sort" },
            { "labels.fr": "En cours", "labels.en": "Running",
              "expires_after": 3, "expires_unit": "day", "expires_to": "closed" },
            { "labels.fr": "Clôturé", "labels.en": "Closed" },
        ],
        "ways": [
            { "step": "to_sort", "event": TAKEN, "to": "running" },
            { "step": "to_sort", "event": "m_support:ticket.updated",
              "change_field": "extended.gravity", "change_to": "5", "to": "running" },
            { "step": "running", "event": CLOSED, "guard": "urgent", "to": "to_sort" },
            { "step": "running", "event": CLOSED, "to": "closed" },
        ],
        "actions": [
            { "key": "delivery", "step": "running", "moment": "enter",
              "service": "crm:create_record", "object": DELIVERY },
        ],
        "values": [
            { "action": "delivery", "field": "name", "text": "Pour {record.fields.name}" },
            { "action": "delivery", "field": "extended.account",
              "source": "record.extended.account" },
            { "action": "delivery", "field": "extended.day", "days": 3 },
        ],
    })
}

async fn saved(client: &Client) -> Value {
    client.ok("GET", WORKFLOWS, Value::Null).await[0].clone()
}

async fn built(db: &Db) -> (Client, Client, Value, Value) {
    let (_, recette) = ready(db).await;
    guards(&recette).await;
    let claude = program(&recette, &RIGHTS).await;
    let support = found(&claude, "", "Support").await["key"].clone();
    let made = done(&claude, &support, "add_workflow", resolution()).await;
    (recette, claude, support, made)
}

/// The key of a line of the workflow.
async fn inside(client: &Client, workflow: &Value, table: &str, key: &str) -> Value {
    let workflow = opened(client, workflow).await;
    let lines = section(&workflow, table)["lines"].as_array().unwrap();
    let mut lines = lines.iter();
    let line = lines.find(|line| line["values"]["key"] == key);
    line.unwrap_or_else(|| panic!("no {key} in {workflow}"))["key"].clone()
}

fn note(made: &Value) -> &str {
    made["note"].as_str().unwrap()
}

#[sqlx::test(migrations = false)]
async fn a_program_makes_a_whole_workflow_at_once(pool: PgPool) {
    let (recette, claude, support, made) = built(&db(&pool).await).await;
    assert!(note(&made).contains("version 1"), "{made}");
    assert_eq!(
        made["parts"]["added"].as_array().unwrap().len(),
        9,
        "{made}"
    );

    // The same as what a screen would have saved.
    let workflow = saved(&recette).await;
    assert_eq!(workflow["key"], "ticket_resolution");
    let steps = &workflow["definition"]["steps"];
    assert_eq!(names(steps, "key"), ["to_sort", "running", "closed"]);
    assert_eq!(steps[0]["transitions"][1]["change"]["to"], 5);
    let ways = &steps[1]["transitions"];
    assert_eq!(
        (&ways[0]["event"], &ways[1]["event"]),
        (&json!(CLOSED), &json!(CLOSED))
    );
    assert_eq!(
        (&ways[0]["guard"], &ways[0]["to"]),
        (&json!("urgent"), &json!("to_sort"))
    );
    assert_eq!(
        (&ways[1]["guard"], &ways[1]["to"]),
        (&Value::Null, &json!("closed"))
    );
    assert_eq!(
        steps[1]["expiration"],
        json!({ "after": { "amount": 3, "unit": "day" }, "to": "closed" })
    );
    let values = &steps[1]["actions"][0]["values"];
    assert_eq!(values["extended.account"], link("record.extended.account"));
    assert_eq!(values["extended.day"]["since"], "entered");

    // Opened, with a key for each thing.
    let told = opened(&claude, &made).await;
    assert_eq!(
        menu(&told),
        ["arrange", "update", "add_start", "add_step", "delete"]
    );
    assert_eq!(value(&told, "version"), 1);
    assert_eq!(value(&told, "object")["text"], "Ticket");
    assert_eq!(
        column(section(&told, "steps"), "key"),
        "to_sort running closed"
    );
    let ways = section(&told, "ways");
    assert_eq!(
        column(ways, "key"),
        format!(
            "to_sort/{TAKEN}/1 to_sort/m_support:ticket.updated/1 running/{CLOSED}/1 running/{CLOSED}/2"
        )
    );
    assert_eq!(
        column(section(&told, "values"), "action"),
        "delivery delivery delivery"
    );
    let step = inside(&claude, &made, "steps", "running").await;
    let step = opened(&claude, &json!({ "key": step })).await;
    assert_eq!(menu(&step), ["add_event", "add_action", "update", "delete"]);
    assert_eq!(value(&step, "expires_to"), "closed");
    assert_eq!(column(section(&step, "ways"), "to"), "to_sort closed");
    let case = section(&step, "ways")["lines"][0].clone();
    let case = opened(&claude, &case).await;
    assert_eq!(menu(&case), ["update", "move", "remove"]);

    // Everything that is wrong is told at once, and nothing is saved.
    let mut broken = resolution();
    broken["labels.fr"] = json!("Autre");
    broken["labels.en"] = json!("Other");
    broken["steps"][1]["expires_to"] = json!("nowhere");
    broken["ways"][0]["to"] = Value::Null;
    broken["ways"][2]["guard"] = json!("client");
    broken["actions"][0]["object"] = json!(TICKET);
    broken["values"] = json!([{ "action": "delivery", "field": "nothing", "value": "x" }]);
    let answer = act(&claude, &support, "add_workflow", broken).await;
    let mut all = wrongs(&answer);
    all.sort();
    let told: Vec<_> = all.iter().map(|(field, _)| field.as_str()).collect();
    assert_eq!(
        told,
        [
            "steps[1].expires_to",
            "values.delivery.extended.folder",
            "values.delivery.name",
            "values[0].field",
            "ways[0].to",
            "ways[2].guard",
        ],
        "{all:?}"
    );
    // A button is one of the page, that sends the event: a workflow without any has no such column.
    let mut clicked = resolution();
    clicked["labels.fr"] = json!("Autre");
    clicked["labels.en"] = json!("Other");
    clicked["ways"][0] = json!({ "step": "to_sort", "labels.fr": "Prendre", "to": "running" });
    let answer = act(&claude, &support, "add_workflow", clicked).await;
    assert_eq!(
        wrongs(&answer),
        [("ways[0].labels.fr".into(), "unknown_parameter".into())]
    );
    let mut lost = resolution();
    lost["labels.en"] = json!("Other");
    lost["labels.fr"] = json!("Autre");
    lost["steps"][2] = json!({ "labels.fr": "Perdue", "labels.en": "Lost" });
    lost["steps"][1]["expires_to"] = json!("to_sort");
    lost["ways"][3]["to"] = json!("to_sort");
    let answer = act(&claude, &support, "add_workflow", lost).await;
    assert_eq!(
        wrongs(&answer),
        [("steps[2].key".into(), "step_out_of_reach".into())]
    );
    assert!(answer.1.to_string().contains("Perdue"), "{answer:?}");
    let all = recette.ok("GET", WORKFLOWS, Value::Null).await;
    assert_eq!(all.as_array().unwrap().len(), 1);
}

#[sqlx::test(migrations = false)]
async fn a_program_changes_a_workflow_in_one_version(pool: PgPool) {
    let (recette, claude, _, made) = built(&db(&pool).await).await;
    let key = &made["key"];

    // One more case, before the one that is always met.
    let close = inside(&claude, &made, "events", &format!("running/{CLOSED}")).await;
    let values = json!({ "awaits": DELIVERY, "awaits_quantity": "none", "awaits_guard": "nothing", "to": "closed" });
    let answer = act(&claude, &close, "add_case", values).await;
    assert_eq!(wrongs(&answer)[0].0, "awaits_guard");
    let values = json!({ "change_field": null, "guard": "urgent", "awaits": DELIVERY,
                         "total_field": "extended.day", "total_value": 2, "to": "closed" });
    let answer = act(&claude, &close, "add_case", values).await;
    assert_eq!(wrongs(&answer)[0].0, "total_field");
    let values = json!({ "awaits": DELIVERY, "awaits_quantity": "all",
                         "awaits_guard": "planned", "to": "closed" });
    let case = done(&claude, &close, "add_case", values).await;
    assert!(note(&case).contains("version 2"), "{case}");
    let ways = saved(&recette).await["definition"]["steps"][1]["transitions"].clone();
    assert_eq!(names(&ways, "to"), ["to_sort", "closed", "closed"]);
    assert_eq!(ways[1]["records"]["object"], DELIVERY);
    let told = opened(&claude, &case).await;
    assert_eq!(value(&told, "awaits"), DELIVERY);
    done(&claude, &case["key"], "move", json!({ "position": 1 })).await;
    let ways = saved(&recette).await["definition"]["steps"][1]["transitions"].clone();
    assert_eq!(ways[0]["records"]["object"], DELIVERY);

    // One more step, and where two others lead: a single version.
    let values = json!({
        "steps": [{ "key": "to_sort" }, { "labels.fr": "En attente", "labels.en": "On hold" }],
        "ways": [
            { "key": format!("to_sort/{TAKEN}/1"), "to": "on_hold" },
            { "step": "on_hold", "event": TAKEN, "to": "running" },
        ],
    });
    let all = done(&claude, key, "arrange", values).await;
    assert!(note(&all).contains("version 4"), "{all}");
    for left_out in ["En cours (running)", "Clôturé (closed)"] {
        assert!(note(&all).contains(left_out), "{all}");
    }
    assert_eq!(
        all["parts"]["added"],
        json!(["steps.on_hold", format!("ways.on_hold/{TAKEN}/1")])
    );
    assert_eq!(
        all["parts"]["changed"],
        json!([format!("ways.to_sort/{TAKEN}/1")])
    );
    assert_eq!(all["parts"]["removed"], Value::Null);
    let steps = saved(&recette).await["definition"]["steps"].clone();
    assert_eq!(
        names(&steps, "key"),
        ["to_sort", "running", "closed", "on_hold"]
    );

    // The same again makes none.
    let same = done(&claude, key, "update", json!({ "multiple": false })).await;
    assert!(note(&same).contains("pas de nouvelle version"), "{same}");
    assert_eq!(saved(&recette).await["version"], 4);

    // The first step stays. Another one goes with what leads to it, once this is confirmed.
    let first = inside(&claude, &made, "steps", "to_sort").await;
    let form = asked(&claude, Some(&first), "delete").await;
    assert_eq!(form["unavailable"]["reason"], "first_step");
    let told = form["unavailable"]["text"].as_str().unwrap();
    assert!(told.starts_with("Le workflow commence ici"), "{told}");
    let hold = inside(&claude, &made, "steps", "on_hold").await;
    let question = confirmation(&claude, &hold, "delete").await;
    assert!(question.contains("À trier"), "{question}");
    let answer = act(&claude, &hold, "delete", json!({})).await;
    assert_eq!(wrongs(&answer), [("confirmed".into(), "required".into())]);
    // Nothing would lead to « En cours » but what happens to the ticket.
    done(&claude, &hold, "delete", json!({ "confirmed": true })).await;
    let workflow = saved(&recette).await;
    let ways = &workflow["definition"]["steps"][0]["transitions"];
    assert_eq!(names(ways, "to"), ["running"]);

    // The only start stays, and another one goes.
    let begin = inside(&claude, &made, "starts", "start_1").await;
    let form = asked(&claude, Some(&begin), "remove").await;
    assert_eq!(form["unavailable"]["reason"], "start_missing");
    let values = json!({ "event": "m_support:ticket.restored", "guard": "urgent" });
    let second = done(&claude, key, "add_start", values).await;
    assert_eq!(menu(&opened(&claude, &second).await), ["update", "remove"]);
    done(&claude, &second["key"], "remove", json!({})).await;

    // Someone changed it since it was read.
    let form = asked(&claude, Some(key), "arrange").await;
    done(&claude, key, "update", json!({ "multiple": true })).await;
    let body = json!({ "values": { "multiple": false }, "request": form["request"] });
    let answer = claude.send("POST", &at(Some(key), "arrange"), body).await;
    assert_eq!(why(&answer), refusal(409, "-", "changed_since"));
}

#[sqlx::test(migrations = false)]
async fn a_program_sets_the_actions_of_a_step(pool: PgPool) {
    let (recette, claude, _, made) = built(&db(&pool).await).await;
    let step = inside(&claude, &made, "steps", "to_sort").await;

    // Described with its service and its object, each field tells how it can be filled in.
    let given = json!({ "service": "crm:create_record", "object": TICKET });
    let form = modules_fields::given(&claude, &step, "add_action", given.clone()).await;
    let help = parameter(&form, "values")["help"].as_str().unwrap();
    for told in ["extended.folder", "obligatoire", "| record.extended.folder"] {
        assert!(help.contains(told), "{told} in {help}");
    }
    let answer = act(&claude, &step, "add_action", given.clone()).await;
    let mut all = wrongs(&answer);
    all.sort();
    assert_eq!(
        all,
        [
            (
                "values.create_ticket.extended.folder".into(),
                "required".into()
            ),
            ("values.create_ticket.name".into(), "required".into()),
        ]
    );
    let mut values = given;
    values["moment"] = json!("exit");
    values["values"] = json!([
        { "field": "name", "guard": "urgent", "text": "Vite : {record.fields.name}" },
        { "field": "name", "text": "{record.fields.name}" },
        { "field": "extended.folder", "source": "record.extended.folder" },
    ]);
    let action = done(&claude, &step, "add_action", values).await;
    let told = opened(&claude, &action).await;
    assert_eq!(menu(&told), ["update", "move", "try", "remove"]);
    assert_eq!(value(&told, "service"), "crm:create_record");
    assert_eq!(
        column(section(&told, "values"), "field"),
        "extended.folder name name"
    );
    let steps = saved(&recette).await["definition"]["steps"].clone();
    let exit = &steps[0]["exit_actions"][0];
    assert_eq!(exit["key"], "create_ticket");
    assert_eq!(exit["values"]["name"]["mode"], "cases");

    // Only what is said changes.
    let fixed = json!({ "values": [{ "field": "extended.gravity", "value": "4" }] });
    done(&claude, &action["key"], "update", fixed).await;
    let steps = saved(&recette).await["definition"]["steps"].clone();
    let exit = &steps[0]["exit_actions"][0]["values"];
    assert_eq!(exit["extended.gravity"]["value"], 4);
    assert_eq!(exit["name"]["mode"], "cases");

    // A text is tried on a ticket.
    close(&recette).await;
    let beard = account(&recette, "Beard", None).await;
    let input = json!({ "name": "Fuite", "extended": {
        "folder": "D1", "gravity": 5, "account": beard } });
    let ticket = recette.ok("POST", TICKETS, input).await;
    let ticket = ticket["id"].clone();
    let values = json!({ "field": "name", "record": ticket });
    let tried = done(&claude, &action["key"], "try", values).await;
    let result = |tried: &Value| tried["tried"]["lines"][0]["values"]["result"].clone();
    assert_eq!(result(&tried), "Vite : Fuite", "{tried}");
    let asks = json!({ "field": "name", "record": ticket,
                       "text": "Chez {record.extended.account.fields.name}" });
    let tried = done(&claude, &action["key"], "try", asks.clone()).await;
    assert_eq!(result(&tried), "Chez Beard");
    // What the owner does not see is said to be so, and never told.
    let rights = [
        "schemas.write",
        "schemas.create_modules",
        "m_support:ticket.read",
    ];
    let less = profile(&recette, "Tickets", &rights).await;
    let (blind, _) = key(&recette, "Aveugle", &less).await;
    let tried = done(&blind, &action["key"], "try", asks).await;
    let text = result(&tried);
    let text = text.as_str().unwrap();
    assert!(
        text.contains("vous n'avez pas accès") && !text.contains("Beard"),
        "{text}"
    );
}

#[sqlx::test(migrations = false)]
async fn a_program_keeps_to_what_the_module_needs(pool: PgPool) {
    let (recette, claude, support, _) = built(&db(&pool).await).await;
    recette
        .ok("POST", MODULES, module("stock", "Stock", &["base"]))
        .await;
    add(&recette, "stock", object("item", "Article", "Articles")).await;

    let mut far = resolution();
    far["labels.fr"] = json!("Autre");
    far["labels.en"] = json!("Other");
    far["actions"][0]["object"] = json!("m_stock:item");
    far["values"] = json!([{ "action": "delivery", "field": "name", "value": "x" }]);
    let answer = act(&claude, &support, "add_workflow", far).await;
    let all = wrongs(&answer);
    let reach = |field: &str| (field.to_owned(), "workflow_out_of_reach".to_owned());
    assert!(all.contains(&reach("actions[0].object")), "{all:?}");
    let told = answer.1.to_string();
    assert!(
        told.contains("avec « Modifier le module », dans « A besoin de »"),
        "{told}"
    );
}

#[sqlx::test(migrations = false)]
async fn a_program_deletes_a_workflow_that_records_follow(pool: PgPool) {
    let db = db(&pool).await;
    let (recette, claude, _, made) = built(&db).await;
    // The buttons of the screen say the same as the actions of a program.
    let path = format!("{WORKFLOWS}/actions");
    let told = recette.ok("GET", &path, Value::Null).await;
    assert_eq!(told[2]["names"]["fr"], "Supprimer le workflow");
    assert_eq!(told[2]["off"], Value::Null);
    close(&recette).await;
    hold(&pool, "Recette").await;
    let told = recette.ok("GET", &path, Value::Null).await;
    assert!(told[2]["off"]["reason"].is_string(), "{told}");
    let ticket = json!({ "name": "Fuite", "extended": { "folder": "D1" } });
    recette.ok("POST", TICKETS, ticket).await;
    settle(&db).await;
    release(&pool, "Recette").await;
    open(&recette).await;

    // A new version tells who finishes on the one before.
    let values = json!({ "multiple": true });
    let changed = done(&claude, &made["key"], "update", values).await;
    assert!(note(&changed).contains("version d'avant : 1"), "{changed}");

    let question = confirmation(&claude, &made["key"], "delete").await;
    assert!(
        question.contains("Fiches en cours : 1. Elles le finissent."),
        "{question}"
    );
    let answer = act(&claude, &made["key"], "delete", json!({})).await;
    assert_eq!(wrongs(&answer), [("confirmed".into(), "required".into())]);
    done(
        &claude,
        &made["key"],
        "delete",
        json!({ "confirmed": true }),
    )
    .await;
    let all = recette.ok("GET", WORKFLOWS, Value::Null).await;
    assert_eq!(all, json!([]));
}
