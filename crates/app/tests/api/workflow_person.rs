//! What a step gives to the person who has the record enter it, and when nobody does.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::api_keys::{key, profile};
use crate::backups::join_as;
use crate::batches::open;
use crate::common::{Client, db, inside};
use crate::modules::why;
use crate::objects::{close, field, id, schema_of};
use crate::workflow_actions::{
    SUPPORT, TICKET, TICKETS, account, at, button, constant, copy, create, detail, followed,
    labels, link, made, passages, press, ready, settle, step,
};

fn assign(source: &str) -> Value {
    json!({ "key": "assign", "service": "crm:assign_owner", "context": { "object": "account" },
            "values": { "record": link("record"), "user": copy(source) } })
}

fn hole(source: &str, otherwise: Option<&str>) -> Value {
    json!({ "hole": { "source": source, "look": "as_is", "otherwise": otherwise } })
}

/// « À qualifier » then « Pris en charge », by a button or after three days.
fn taking(actions: Value, expires: bool) -> Value {
    let mut first = step("first", "À qualifier", json!([button("Prendre", "taken")]));
    if expires {
        first["expiration"] = json!({ "after": { "amount": 3, "unit": "day" }, "to": "taken" });
    }
    let mut taken = step("taken", "Pris en charge", json!([]));
    taken["actions"] = actions;
    json!({ "key": "taking", "labels": labels("Prise en charge"), "object": "account",
        "definition": { "starts": [{ "event": "account.created" }], "steps": [first, taken] } })
}

/// A ticket that says who took it.
fn ticket() -> Value {
    let mut made = create(
        "call",
        TICKET,
        "-",
        json!({
            "extended.folder": constant(json!("D-1")),
        }),
    );
    made["values"]["name"] = json!({ "mode": "text", "text": [
        { "text": "Pris par " }, hole("person.fields.name", Some("personne")),
        { "text": ", " }, hole("person.fields.email", Some("-")),
        { "text": ", " }, hole("person.fields.team", Some("sans équipe")),
    ] });
    made
}

async fn time_passes(company: &PgPool) {
    for table in ["kernel.reminders", "workflows.timers"] {
        let sql = format!("UPDATE {table} SET due_at = due_at - interval '4 days'");
        let sql = sqlx::AssertSqlSafe(sql);
        sqlx::query(sql).execute(company).await.unwrap();
    }
}

async fn owner(client: &Client, account: &str) -> Value {
    let path = format!("/accounts/{account}");
    client.ok("GET", &path, Value::Null).await["assigned_user_id"].clone()
}

/// Who had the account enter its step.
async fn person_of(company: &PgPool, account: &str) -> String {
    sqlx::query_scalar("SELECT person_id::text FROM workflows.instances WHERE record_id = $1::uuid")
        .bind(account)
        .fetch_one(company)
        .await
        .unwrap()
}

#[sqlx::test(migrations = false)]
async fn the_person_who_presses_the_button_gets_the_record(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let actions = json!([assign("person.fields.id"), ticket()]);
    recette.ok("POST", SUPPORT, taking(actions, true)).await;
    let role = json!({ "name": "Ventes", "permissions": ["accounts.write"] });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(&recette, "hugo", &role["id"]).await;
    close(&recette).await;
    let company = inside(&pool, "Recette").await;

    let acme = account(&recette, "ACME", None).await;
    let quai = account(&recette, "Quai", None).await;
    settle(&db).await;
    assert_eq!(press(&hugo, &acme, 0).await.0, StatusCode::NO_CONTENT);
    let hugo_id = person_of(&company, &acme).await;
    assert_eq!(owner(&recette, &acme).await, json!(hugo_id));
    let name = detail(&recette, TICKETS, &made(&recette, TICKETS).await[0]).await["name"].clone();
    assert_eq!(name, "Pris par hugo, hugo@example.com, sans équipe");

    // Time does it for the other one: nobody is there, and the history says so.
    assert_eq!(owner(&recette, &quai).await, Value::Null);
    time_passes(&company).await;
    settle(&db).await;
    assert_eq!(at(&recette, &quai).await, "taken");
    assert_eq!(owner(&recette, &quai).await, Value::Null);
    let told = passages(&recette, &format!("/accounts/{quai}")).await;
    assert_eq!(told[0].1["kept"].as_array().unwrap().len(), 1, "{told:?}");
    let told = passages(&recette, &format!("/accounts/{acme}")).await;
    assert_eq!(told[0].1.get("kept"), None);
    let all = made(&recette, TICKETS).await;
    assert_eq!(all[1]["name"], "Pris par personne, -, sans équipe");
}

#[sqlx::test(migrations = false)]
async fn a_program_is_nobody_and_a_required_field_says_so(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let accounts = schema_of(&recette, "accounts").await;
    let mut seller = field("seller", "Vendeur", "link");
    seller["target"] = json!("user");
    let fill = |field: &str| {
        json!({ "key": "fill", "service": "crm:fill_field",
                "context": { "object": "account", "field": field },
                "values": { "record": link("record"), "value": copy("person.fields.id") } })
    };
    let input = seller;
    let seller = recette.ok("POST", &accounts, input.clone()).await;
    let actions = json!([fill("extended.seller")]);
    recette.ok("POST", SUPPORT, taking(actions, true)).await;
    close(&recette).await;
    let company = inside(&pool, "Recette").await;
    let acme = account(&recette, "ACME", None).await;
    let quai = account(&recette, "Quai", None).await;
    settle(&db).await;

    // It works for the records that have no one yet, as long as nothing is required.
    assert_eq!(press(&recette, &acme, 0).await.0, StatusCode::NO_CONTENT);
    let path = format!("/accounts/{acme}");
    let shown = recette.ok("GET", &path, Value::Null).await;
    assert!(shown["extended"]["seller"].is_string(), "{shown}");

    time_passes(&company).await;
    settle(&db).await;
    assert_eq!(at(&recette, &quai).await, "taken");
    let told = passages(&recette, &format!("/accounts/{quai}")).await;
    assert_eq!(told[0].1["kept"], json!([labels("Vendeur")]));

    // Once the record needs someone there, it does not enter the step without them.
    let lyon = account(&recette, "Lyon", None).await;
    settle(&db).await;
    open(&recette).await;
    let mut changed = input.clone();
    changed.as_object_mut().unwrap().remove("key");
    changed["required"] = json!(true);
    changed["position"] = json!(0);
    let path = format!("{accounts}/{}", id(&seller));
    recette.ok("PUT", &path, changed).await;
    close(&recette).await;
    time_passes(&company).await;
    settle(&db).await;
    assert_eq!(at(&recette, &lyon).await, "first");
    let shown = followed(&recette, "account", &lyon).await;
    assert!(shown.to_string().contains("nobody_there"), "{shown}");
}

#[sqlx::test(migrations = false)]
async fn what_is_done_later_is_for_whoever_had_it_enter(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let mut workflow = taking(json!([]), false);
    let mut later = assign("person.fields.id");
    later["after"] = json!({ "amount": 2, "unit": "day" });
    let steps = workflow["definition"]["steps"].as_array_mut().unwrap();
    steps[1]["timed_actions"] = json!([later]);
    steps[1]["transitions"] = json!([button("Finir", "done")]);
    steps.push(step("done", "Fini", json!([])));
    recette.ok("POST", SUPPORT, workflow).await;
    let role = json!({ "name": "Ventes", "permissions": ["accounts.write"] });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(&recette, "hugo", &role["id"]).await;
    let lea = join_as(&recette, "lea", &role["id"]).await;
    close(&recette).await;
    let company = inside(&pool, "Recette").await;
    let acme = account(&recette, "ACME", None).await;
    let quai = account(&recette, "Quai", None).await;
    settle(&db).await;
    assert_eq!(press(&hugo, &acme, 0).await.0, StatusCode::NO_CONTENT);
    assert_eq!(press(&lea, &quai, 0).await.0, StatusCode::NO_CONTENT);
    assert_eq!(owner(&recette, &acme).await, Value::Null);

    // Léa left since: nobody.
    let lea_id = person_of(&company, &quai).await;
    let path = format!("/users/{lea_id}");
    recette.ok("DELETE", &path, Value::Null).await;
    time_passes(&company).await;
    settle(&db).await;
    assert!(owner(&recette, &acme).await.is_string());
    assert_eq!(owner(&recette, &quai).await, Value::Null);
}

#[sqlx::test(migrations = false)]
async fn a_setting_only_reads_what_is_known_of_a_person(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let fields = recette.ok("GET", "/workflows/person", Value::Null).await;
    let keys: Vec<_> = fields
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["key"])
        .collect();
    assert_eq!(keys, ["id", "name", "email", "team", "team_id"]);
    for (source, expected) in [
        ("person.fields.password", 422),
        ("person.fields.team_id", 422),
        ("person", 422),
        ("person.fields.id", 201),
    ] {
        let workflow = taking(json!([assign(source)]), false);
        let answer = recette.send("POST", SUPPORT, workflow).await;
        assert_eq!(why(&answer).0, expected, "{source}");
    }
}

#[sqlx::test(migrations = false)]
async fn an_automation_is_for_whoever_had_it_start_and_a_key_is_nobody(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let input = json!({ "key": "mine", "labels": labels("À moi"), "object": "account",
        "definition": { "starts": [{ "event": "account.created" }],
                        "boxes": [assign("person.fields.id")] }, "places": {} });
    recette
        .ok("POST", "/workflows/module-automations/support", input)
        .await;
    close(&recette).await;
    let acme = account(&recette, "ACME", None).await;
    settle(&db).await;
    assert!(owner(&recette, &acme).await.is_string());

    // The key is that of someone, but a program has it.
    let writing = profile(&recette, "Site", &["accounts.write"]).await;
    let (site, _) = key(&recette, "Site web", &writing).await;
    let create = "/v1/views/accounts/actions/create";
    let request = site.ok("GET", create, Value::Null).await["request"].clone();
    let values = json!({ "name": "Quai", "status": "prospect" });
    let doing = json!({ "values": values, "request": request });
    let done = site.ok("POST", create, doing).await;
    settle(&db).await;
    let found = recette.ok("GET", "/accounts", Value::Null).await;
    let all = found["items"].as_array().or(found.as_array()).unwrap();
    let quai = id(all
        .iter()
        .find(|one| one["name"] == "Quai")
        .unwrap_or(&done))
    .to_owned();
    // Creating so puts the owner of the key in charge: the box left it as it was.
    let path = format!("/workflows/automation-runs/account/{quai}");
    let runs = recette.ok("GET", &path, Value::Null).await;
    let passage = &runs["runs"][0]["passages"][0];
    assert_eq!(passage["outcome"], "succeeded", "{runs}");
    assert!(passage["kept"].is_object(), "{runs}");
}
