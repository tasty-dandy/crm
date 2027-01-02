//! An action that uses the record that is there already, or makes another one: the duplicate
//! rules tell which one it is, and whoever presses the button chooses when they are not sure.

use axum::http::StatusCode;
use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::automations::SUPPORT as AUTOMATIONS;
use crate::backups::join_as;
use crate::common::{Client, db};
use crate::objects::{close, field, id, schema_of};
use crate::workflow_actions::{
    DELIVERIES, DELIVERY, SUPPORT, TICKET, TICKETS, WORKFLOWS, account, at, button, constant, copy,
    create, detail, followed, labels, link, made, passages, ready, settle, step,
};

/// The ticket of the folder of the account, found or made, then a delivery, always made.
fn converting() -> Value {
    let mut ticket = create(
        "ticket",
        TICKET,
        "",
        json!({
            "extended.folder": copy("record.extended.folder"),
            "extended.account": link("record"),
            "extended.gravity": constant(json!(4)),
        }),
    );
    ticket["values"]["name"] = copy("record.fields.name");
    ticket["find_first"] = json!(true);
    let mut delivery = create("delivery", DELIVERY, "", json!({}));
    delivery["values"]["name"] = copy("made.ticket.fields.name");
    json!([ticket, delivery])
}

fn workflow(start: Value) -> Value {
    let mut won = step("won", "Gagné", json!([]));
    won["actions"] = converting();
    json!({ "key": "sale", "labels": labels("Vente"), "object": "account",
        "definition": { "starts": [{ "event": "account.created" }],
                        "steps": [step("open", "En cours", json!([start])), won] } })
}

/// Two tickets of the same folder are the same one. Two names can be only alike.
async fn rules(recette: &Client) {
    let rules = "/schemas/tables/m_support.ticket/duplicate_rules";
    let folder = json!({ "key": "folder", "labels": labels("Même dossier"), "loose": true,
                         "fields": ["extended.folder"] });
    recette.ok("POST", rules, folder).await;
    let near = json!({ "key": "near", "labels": labels("Noms proches"), "fields": ["name"],
                       "loose": true, "alike": { "name": { "level": "normal" } } });
    recette.ok("POST", rules, near).await;
}

async fn prepared(db: &Db, start: Value) -> Client {
    let (_, recette) = ready(db).await;
    rules(&recette).await;
    recette.ok("POST", SUPPORT, workflow(start)).await;
    recette
}

async fn ticket(client: &Client, name: &str, folder: &str, gravity: Option<i32>) -> Value {
    let ticket = json!({ "name": name,
                         "extended": { "folder": folder, "gravity": gravity } });
    client.another("POST", TICKETS, ticket).await
}

/// Presses the button as the window does: `settled` once they saw what was found.
async fn press(client: &Client, account: &str, settled: Value) -> (StatusCode, Value) {
    let shown = followed(client, "account", account).await;
    let one = &shown["workflows"][0];
    let path = format!("{WORKFLOWS}/instances/{}/press", id(one));
    let mut body = json!({ "step": one["step"], "entered_at": one["entered_at"],
                           "transition": 0, "ask": true });
    if !settled.is_null() {
        body["settled"] = settled;
    }
    client.send("POST", &path, body).await
}

/// What they are told of the ticket, and of the delivery.
async fn told(client: &Client, account: &str, settled: Value) -> (Value, Value) {
    let (status, answer) = press(client, account, settled).await;
    let error = &answer["error"];
    assert_eq!(status, 409, "{answer}");
    assert_eq!(error["reason"], "records_to_settle", "{answer}");
    assert_eq!(error["records"].as_array().unwrap().len(), 2);
    (error["records"][0].clone(), error["records"][1].clone())
}

async fn counts(client: &Client) -> (usize, usize) {
    (
        made(client, TICKETS).await.len(),
        made(client, DELIVERIES).await.len(),
    )
}

#[sqlx::test(migrations = false)]
async fn the_same_one_is_used_and_only_filled_in(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db, button("Convertir", "won")).await;
    close(&recette).await;
    let there = ticket(&recette, "Un tout autre nom", "D-7", Some(2)).await;
    let acme = account(&recette, "ACME", Some("d-7")).await;
    settle(&db).await;

    // The window tells it first. Nothing is done yet.
    let (found, new) = told(&recette, &acme, Value::Null).await;
    assert_eq!(found["name"], "Un tout autre nom");
    assert_eq!(found["same"][0]["fr"], "Dossier");
    assert_eq!(found["candidates"], json!([]));
    assert_eq!(
        (&new["name"], &new["always_new"]),
        (&json!("Un tout autre nom"), &json!(true))
    );
    assert_eq!(at(&recette, &acme).await, "open");
    assert_eq!(counts(&recette).await, (1, 0));

    // Nothing to choose: going on is enough.
    let (status, answer) = press(&recette, &acme, json!({})).await;
    assert_eq!(status, 204, "{answer}");
    assert_eq!(counts(&recette).await, (1, 1));
    let shown = detail(&recette, TICKETS, &there).await;
    // What it had stays, and what was empty is filled in.
    assert_eq!(shown["name"], "Un tout autre nom");
    assert_eq!(shown["extended"]["gravity"], 2);
    assert_eq!(shown["extended"]["account"], acme);
    // What comes next works on it.
    let deliveries = made(&recette, DELIVERIES).await;
    assert_eq!(deliveries[0]["name"], "Un tout autre nom");

    // The history says it, on both sides.
    let all = passages(&recette, &format!("/accounts/{acme}")).await;
    let records = &all[0].1["made"];
    assert_eq!(records[0]["id"], there["id"]);
    assert_eq!(records[0]["found"], true);
    let filled = records[0]["filled"].as_array().unwrap();
    assert_eq!((filled.len(), &filled[0]["fr"]), (1, &json!("Compte")));
    assert_eq!(records[1].get("found"), None);
    let of_ticket = passages(&recette, &format!("{TICKETS}/{}", id(&there))).await;
    assert_eq!(of_ticket.len(), 1);
    assert_eq!(of_ticket[0].0, "records_found");
    let of_delivery = passages(&recette, &format!("{DELIVERIES}/{}", id(&deliveries[0]))).await;
    assert_eq!(of_delivery[0].0, "records_made");
}

#[sqlx::test(migrations = false)]
async fn whoever_presses_chooses_when_it_only_looks_alike(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db, button("Convertir", "won")).await;
    close(&recette).await;
    let near = ticket(&recette, "Brasserie du Quay", "A-1", None).await;
    let other = ticket(&recette, "Brasserie des Quais", "A-2", None).await;
    let first = account(&recette, "Brasserie du Quai", Some("B-1")).await;
    let second = account(&recette, "Brasserie du Quai", Some("B-2")).await;
    settle(&db).await;

    let (found, _) = told(&recette, &first, Value::Null).await;
    assert_eq!(
        (&found["name"], &found["same"]),
        (&json!("Brasserie du Quai"), &Value::Null)
    );
    let candidates = found["candidates"].as_array().unwrap();
    assert_eq!(candidates.len(), 2, "{found}");
    assert!(candidates.iter().all(|one| one["same"] == false));
    // They have to say which one, and it has to be one of them.
    told(&recette, &first, json!({})).await;
    let stranger = json!({ "ticket": { "use": "00000000-0000-0000-0000-000000000001" } });
    told(&recette, &first, stranger).await;
    assert_eq!(counts(&recette).await, (2, 0));

    let used = json!({ "ticket": { "use": near["id"] } });
    let (status, answer) = press(&recette, &first, used).await;
    assert_eq!(status, 204, "{answer}");
    assert_eq!(counts(&recette).await, (2, 1));
    let shown = detail(&recette, TICKETS, &near).await;
    assert_eq!(shown["extended"]["folder"], "A-1");
    assert_eq!(shown["extended"]["gravity"], 4);
    assert_eq!(shown["extended"]["account"], first);
    let others = detail(&recette, TICKETS, &other).await;
    assert_eq!(others["extended"]["account"], Value::Null);

    // Another one all the same.
    let (status, answer) = press(&recette, &second, json!({ "ticket": "create" })).await;
    assert_eq!(status, 204, "{answer}");
    assert_eq!(counts(&recette).await, (3, 2));
}

#[sqlx::test(migrations = false)]
async fn an_archived_one_can_come_back(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db, button("Convertir", "won")).await;
    close(&recette).await;
    let old = ticket(&recette, "Vieux", "D-7", None).await;
    let path = format!("{TICKETS}/{}", id(&old));
    let archive = format!("{path}/archive");
    recette.ok("POST", &archive, Value::Null).await;
    let acme = account(&recette, "ACME", Some("D-7")).await;
    settle(&db).await;

    let (found, _) = told(&recette, &acme, Value::Null).await;
    let candidate = &found["candidates"][0];
    assert_eq!(
        (&candidate["id"], &candidate["archived"], &candidate["same"]),
        (&old["id"], &json!(true), &json!(true))
    );
    let used = json!({ "ticket": { "use": old["id"] } });
    let (status, answer) = press(&recette, &acme, used).await;
    assert_eq!(status, 204, "{answer}");
    assert_eq!(made(&recette, TICKETS).await.len(), 1);
    let shown = detail(&recette, TICKETS, &old).await;
    assert_eq!(shown["archived_at"], Value::Null);
    assert_eq!(shown["extended"]["account"], acme);
}

#[sqlx::test(migrations = false)]
async fn one_that_they_do_not_see_has_no_name(pool: PgPool) {
    let db = db(&pool).await;
    let recette = prepared(&db, button("Convertir", "won")).await;
    let role = json!({ "name": "Ventes", "permissions": ["accounts.write"] });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(&recette, "hugo", &role["id"]).await;
    close(&recette).await;
    let there = ticket(&recette, "Secret", "D-7", None).await;
    ticket(&recette, "ACME", "D-9", None).await;
    let acme = account(&hugo, "Lilas", Some("D-7")).await;
    let other = account(&hugo, "ACME", Some("D-8")).await;
    settle(&db).await;

    let (found, _) = told(&hugo, &acme, Value::Null).await;
    assert_eq!(found["name"], Value::Null);
    assert_eq!(found["same"][0]["fr"], "Dossier");
    assert!(!found.to_string().contains("Secret"), "{found}");
    assert_eq!(press(&hugo, &acme, json!({})).await.0, 204);
    let shown = detail(&recette, TICKETS, &there).await;
    assert_eq!(shown["extended"]["account"], acme);
    // One that only looks alike is not told at all.
    let (found, _) = told(&hugo, &other, Value::Null).await;
    assert_eq!(found["candidates"], json!([]));
    assert_eq!(press(&hugo, &other, json!({})).await.0, 204);
    assert_eq!(made(&recette, TICKETS).await.len(), 3);
}

#[sqlx::test(migrations = false)]
async fn without_anyone_only_the_same_one_is_used(pool: PgPool) {
    let db = db(&pool).await;
    let start = json!({ "event": "account.updated", "to": "won" });
    let recette = prepared(&db, start).await;
    close(&recette).await;
    let there = ticket(&recette, "Autre", "D-7", None).await;
    let near = ticket(&recette, "Brasserie du Quai", "A-1", None).await;
    let same = account(&recette, "ACME", Some("D-7")).await;
    let alike = account(&recette, "Brasserie du Quay", Some("D-8")).await;
    settle(&db).await;
    for (account, folder) in [(&same, "D-7"), (&alike, "D-8")] {
        crate::workflow_actions::save(&recette, account, "customer", Some(folder)).await;
    }
    // Handed twice, it is done once.
    settle(&db).await;
    settle(&db).await;
    assert_eq!(at(&recette, &same).await, "won");
    assert_eq!(counts(&recette).await, (3, 2));
    let shown = detail(&recette, TICKETS, &there).await;
    assert_eq!(shown["extended"]["account"], same);
    // The one that was made says which ones it looks like.
    let all = passages(&recette, &format!("/accounts/{alike}")).await;
    let record = &all[0].1["made"][0];
    assert_eq!(record.get("found"), None);
    assert_eq!(record["similar"], json!([near["id"]]));
}

#[sqlx::test(migrations = false)]
async fn nothing_is_left_when_the_rest_is_refused(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    rules(&recette).await;
    let mut workflow = workflow(button("Convertir", "won"));
    let second = create(
        "second",
        TICKET,
        "Suite",
        json!({
        "extended.folder": copy("record.extended.folder") }),
    );
    workflow["definition"]["steps"][1]["actions"][1] = second;
    recette.ok("POST", SUPPORT, workflow).await;
    close(&recette).await;
    let there = ticket(&recette, "Autre", "D-7", None).await;
    let acme = account(&recette, "ACME", Some("D-7")).await;
    settle(&db).await;
    // The second one always makes a ticket, that the rule refuses.
    let (status, answer) = press(&recette, &acme, json!({})).await;
    assert_eq!(status, 409, "{answer}");
    assert_eq!(at(&recette, &acme).await, "open");
    let shown = detail(&recette, TICKETS, &there).await;
    assert_eq!(shown["extended"]["account"], Value::Null);
    assert_eq!(shown["version"], there["version"]);
}

#[sqlx::test(migrations = false)]
async fn a_box_finds_it_too(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    rules(&recette).await;
    let values = json!({ "extended.folder": copy("record.extended.folder"),
                         "extended.account": link("record") });
    let mut ticket_box = create("ticket", TICKET, "Accueil", values);
    ticket_box["find_first"] = json!(true);
    let automation = json!({ "key": "welcome", "labels": labels("Accueillir"),
        "object": "account",
        "definition": { "starts": [{ "event": "account.created" }], "boxes": [ticket_box] },
        "places": {} });
    let saved = recette.ok("POST", AUTOMATIONS, automation).await;
    assert_eq!(saved["definition"]["boxes"][0]["find_first"], true);
    close(&recette).await;
    let there = ticket(&recette, "Autre", "D-7", None).await;
    let acme = account(&recette, "ACME", Some("D-7")).await;
    settle(&db).await;
    settle(&db).await;
    assert_eq!(made(&recette, TICKETS).await.len(), 1);
    let shown = detail(&recette, TICKETS, &there).await;
    assert_eq!(shown["extended"]["account"], acme);
    let path = format!("{TICKETS}/{}/history", id(&there));
    let history = recette.ok("GET", &path, Value::Null).await.to_string();
    assert!(history.contains("automation_run.record_found"), "{history}");
}

/// A contact is made or found by the folder of the account, which is an e-mail here.
async fn to_contacts(db: &Db) -> Client {
    let (_, recette) = ready(db).await;
    for (table, key, fields) in [
        ("contacts.emails", "email", json!(["value"])),
        ("contacts", "name", json!(["last_name"])),
    ] {
        let rule = json!({ "key": key, "labels": labels(key), "loose": true, "fields": fields });
        let path = format!("/schemas/tables/{table}/duplicate_rules");
        recette.ok("POST", &path, rule).await;
    }
    let mut workflow = workflow(button("Convertir", "won"));
    let values = json!({ "last_name": copy("record.fields.name"),
        "first_name": constant(json!("Ada")),
        "emails.value": copy("record.extended.folder"),
        "phones.value": constant(json!("06 01 02 03 04")) });
    let contact = json!({ "key": "contact", "service": "crm:create_record", "find_first": true,
        "context": { "object": "contact" }, "values": values });
    workflow["definition"]["steps"][1]["actions"] = json!([contact]);
    let saved = recette.ok("POST", SUPPORT, workflow.clone()).await;
    // A field that is no field of its rows is told where it is.
    workflow["key"] = json!("other");
    workflow["labels"] = labels("Autre");
    let values = &mut workflow["definition"]["steps"][1]["actions"][0]["values"];
    values["emails.ghost"] = constant(json!("x"));
    let (status, answer) = recette.send("POST", SUPPORT, workflow).await;
    assert_eq!(status, 422, "{answer}");
    assert_eq!(answer["error"]["reason"], "unknown_field", "{answer}");
    assert!(saved["id"].is_string());
    // The screen knows that a rule of its e-mails finds a contact.
    let objects = recette.ok("GET", "/widgets/objects", Value::Null).await;
    let told = |object: &str| {
        let mut all = objects.as_array().unwrap().iter();
        all.find(|one| one["object"] == object).unwrap()["told_apart"].clone()
    };
    assert_eq!(
        (told("contact"), told("account")),
        (json!(true), json!(false))
    );
    close(&recette).await;
    recette
}

/// What an action gives to a row is checked and kept as what it gives to its record.
#[sqlx::test(migrations = false)]
async fn a_row_is_set_as_its_record_is(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let of_emails = schema_of(&recette, "contacts.emails").await;
    let mut rank = field("rank", "Rang", "number");
    rank["maximum"] = json!(5);
    let rank = recette.ok("POST", &of_emails, rank).await;
    let mut workflow = workflow(button("Convertir", "won"));
    let making = |rank: i64| {
        let values = json!({ "last_name": constant(json!("Byron")),
            "emails.value": constant(json!("ada@example.com")),
            "emails.extended.rank": constant(json!(rank)) });
        json!([{ "key": "contact", "service": "crm:create_record",
                 "context": { "object": "contact" }, "values": values }])
    };
    workflow["definition"]["steps"][1]["actions"] = making(9);
    let (status, answer) = recette.send("POST", SUPPORT, workflow.clone()).await;
    assert_eq!(status, 422, "{answer}");
    let place = answer["error"]["field"].as_str().unwrap();
    assert!(place.ends_with("values.emails.extended.rank"), "{answer}");
    workflow["definition"]["steps"][1]["actions"] = making(3);
    recette.ok("POST", SUPPORT, workflow).await;
    let path = format!("{of_emails}/{}", id(&rank));
    let (status, answer) = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(status, 409, "{answer}");
    assert_eq!(answer["error"]["reason"], "setting_used", "{answer}");
}

async fn contact(client: &Client, name: &str, email: &str) -> Value {
    let contact = json!({ "contact": { "last_name": name },
        "emails": [{ "value": email, "kind": "work" }] });
    client.another("POST", "/contacts", contact).await
}

#[sqlx::test(migrations = false)]
async fn a_contact_is_found_by_its_e_mail(pool: PgPool) {
    let db = db(&pool).await;
    let recette = to_contacts(&db).await;
    let there = contact(&recette, "Lovelace", "ada@example.com").await;
    let acme = account(&recette, "Byron", Some("Ada@Example.com")).await;
    settle(&db).await;
    let (status, answer) = press(&recette, &acme, json!({})).await;
    assert_eq!(status, 204, "{answer}");
    let all = recette.ok("GET", "/contacts", Value::Null).await;
    assert_eq!(all["total"], 1, "{all}");
    let shown = detail(&recette, "/contacts", &there).await;
    assert_eq!(
        (&shown["last_name"], &shown["first_name"]),
        (&json!("Lovelace"), &json!("Ada"))
    );
    assert_eq!(shown["emails"].as_array().unwrap().len(), 1);
    assert_eq!(shown["phones"].as_array().unwrap().len(), 1);
    // The history says what was filled in, even in its rows.
    let all = passages(&recette, &format!("/accounts/{acme}")).await;
    let record = &all[0].1["made"][0];
    assert_eq!(
        (&record["id"], &record["found"]),
        (&there["id"], &json!(true))
    );
    let filled = record["filled"].as_array().unwrap().iter();
    let filled: Vec<_> = filled.map(|one| one["fr"].as_str().unwrap()).collect();
    assert_eq!(filled, ["Prénom", "Téléphone"]);

    // Someone new is made with all that goes with them.
    let other = account(&recette, "Riou", Some("paul@example.com")).await;
    settle(&db).await;
    let (status, answer) = press(&recette, &other, json!({})).await;
    assert_eq!(status, 204, "{answer}");
    let all = recette.ok("GET", "/contacts", Value::Null).await;
    assert_eq!(all["total"], 2, "{all}");
    let riou = all["items"].as_array().unwrap().iter();
    let riou = riou.clone().find(|one| one["last_name"] == "Riou").unwrap();
    let riou = detail(&recette, "/contacts", riou).await;
    assert_eq!(riou["emails"][0]["value"], "paul@example.com");
}

#[sqlx::test(migrations = false)]
async fn a_name_and_an_e_mail_of_two_people_stop_it(pool: PgPool) {
    let db = db(&pool).await;
    let recette = to_contacts(&db).await;
    let one = contact(&recette, "Lovelace", "ada@example.com").await;
    let two = contact(&recette, "Byron", "byron@example.com").await;
    let acme = account(&recette, "Byron", Some("ada@example.com")).await;
    settle(&db).await;
    let (status, answer) = press(&recette, &acme, json!({})).await;
    assert_eq!(status, 409, "{answer}");
    assert_eq!(
        answer["error"]["cause"]["reason"], "several_records",
        "{answer}"
    );
    assert_eq!(at(&recette, &acme).await, "open");
    for there in [&one, &two] {
        let shown = detail(&recette, "/contacts", there).await;
        assert_eq!(shown["version"], there["version"]);
        assert_eq!(shown["first_name"], Value::Null);
    }
}
