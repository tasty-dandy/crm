//! Records that look like others: people are told before they save, and nothing is refused.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join_as;
use crate::batches::{CLOSE, open};
use crate::common::{Client, app, db, inside};
use crate::objects::{close, field, id, schema_of};
use crate::removal::ended_batch;
use crate::transactions::{self, ORDER, Sales};
use crate::users::tenant;
use crate::views::program;
use crate::workflow_actions::{self as actions, SUPPORT, button, constant, create as making, step};

const RULES: &str = "/schemas/tables/accounts/duplicate_rules";

fn alike(level: &str, fields: &[&str]) -> Value {
    json!({ "key": "near", "labels": { "fr": "Noms proches" }, "fields": fields, "loose": true,
            "alike": { "name": { "level": level, "ignored": "accounts.legal_forms" } } })
}

fn account(name: &str, city: Option<&str>) -> Value {
    let mut account = json!({ "name": name, "status": "customer" });
    if city.is_some() {
        account["extended"] = json!({ "city": city });
    }
    account
}

async fn add(client: &Client, name: &str, city: Option<&str>) -> Value {
    client.ok("POST", "/accounts", account(name, city)).await
}

/// What they are asked, and nothing else.
async fn asked(client: &Client, method: &str, path: &str, body: Value) -> Value {
    let (status, answer) = client.send(method, path, body).await;
    assert_eq!(status.as_u16(), 409, "{answer}");
    assert_eq!(answer["error"]["reason"], "similar_records", "{answer}");
    answer["error"].clone()
}

fn names(error: &Value) -> Vec<&str> {
    let records = error["records"].as_array().unwrap().iter();
    records.map(|one| one["name"].as_str().unwrap()).collect()
}

/// What a rule finds today, as « one = other ».
async fn tried(client: &Client, rule: &Value) -> Vec<String> {
    let fields = rule["fields"].as_array().unwrap().iter();
    let fields: Vec<_> = fields.map(|one| one.as_str().unwrap()).collect();
    let alike = crate::guards::percent(&rule["alike"].to_string());
    let path = format!(
        "{RULES}?fields={}&loose=true&alike={alike}",
        fields.join(",")
    );
    let found = client.ok("GET", &path, Value::Null).await;
    assert_eq!(found["duplicates"], Value::Null);
    let pairs = found["alike"]["pairs"].as_array().unwrap().iter();
    let mut pairs: Vec<_> = pairs
        .map(|pair| {
            let name = |one: &str| pair[one]["name"].as_str().unwrap().to_owned();
            let mut both = [name("one"), name("other")];
            both.sort();
            both.join(" = ")
        })
        .collect();
    assert_eq!(found["alike"]["count"], pairs.len());
    pairs.sort();
    pairs
}

async fn with_city(client: &Client) {
    let fields = schema_of(client, "accounts").await;
    client
        .ok("POST", &fields, field("city", "Ville", "text"))
        .await;
}

#[sqlx::test(migrations = false)]
async fn someone_is_asked_before_they_save(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "One", "ada@example.com").await;
    with_city(&ada).await;
    let quai = add(&ada, "Brasserie du Quai", Some("Nantes")).await;
    let quais = add(&ada, "Brasserie des Quais", Some("NANTES")).await;
    add(&ada, "Brasserie du Quai", Some("Lyon")).await;
    add(&ada, "Brasserie du Quai", None).await;
    let archive = format!("/accounts/{}/archive", id(&quais));
    ada.ok("POST", &archive, Value::Null).await;
    // They look like each other already: the rule is accepted all the same.
    let near = alike("normal", &["name", "extended.city"]);
    let rule = ada.ok("POST", RULES, near).await;
    assert_eq!(rule["alike"]["name"]["level"], "normal");

    let new = account("S.A.R.L. Brasserie du Quai", Some("Nantes"));
    let error = asked(&ada, "POST", "/accounts?ask=true", new.clone()).await;
    assert_eq!(names(&error), ["Brasserie du Quai", "Brasserie des Quais"]);
    assert_eq!(error["new"], true);
    assert_eq!(error["object"]["fr"], "Compte");
    assert_eq!(error["columns"], json!([{ "fr": "Ville" }]));
    assert_eq!(
        error["records"][0],
        json!({ "target": "accounts", "id": quai["id"], "name": "Brasserie du Quai",
                "archived": false, "values": ["Nantes"] })
    );
    assert_eq!(error["records"][1]["archived"], true);
    let page = ada.ok("GET", "/accounts", Value::Null).await;
    assert_eq!(page["total"], 3);

    // Once they say that it is another one.
    let made = ada.another("POST", "/accounts", new).await;
    let path = format!("/accounts/{}", id(&made));
    let change = |version: i64, name: &str, website: &str| {
        let mut account = account(name, Some("Nantes"));
        account["website"] = json!(website);
        json!({ "version": version, "account": account })
    };
    // Nothing that the rule looks at changes.
    let same = change(1, "S.A.R.L. Brasserie du Quai", "https://quai.example");
    ada.ok("PUT", &path, same).await;
    let other = change(2, "Brasserie du Quay", "https://quai.example");
    let error = asked(&ada, "PUT", &path, other.clone()).await;
    assert_eq!(error["new"], false);
    ada.another("PUT", &path, other).await;
    // What is nowhere else says nothing.
    add(&ada, "Hôtel des Lilas", Some("Nantes")).await;

    // What is the same one is refused first, whatever they say.
    let siren = json!({ "key": "siren", "labels": { "fr": "Même SIREN" }, "loose": true,
                        "fields": ["registration_number"] });
    ada.ok("POST", RULES, siren).await;
    let numbered = |name: &str| {
        json!({ "name": name, "status": "customer", "registration_number": "111",
                "extended": { "city": "Nantes" } })
    };
    let (status, _) = ada.send("POST", "/accounts", numbered("Un")).await;
    assert!(status.is_success());
    let (_, answer) = ada
        .send("POST", "/accounts", numbered("Brasserie du Quai"))
        .await;
    assert_eq!(answer["error"]["reason"], "duplicate", "{answer}");

    // Five at most.
    for _ in 0..4 {
        let again = account("Brasserie du Quai", Some("Nantes"));
        ada.another("POST", "/accounts", again).await;
    }
    let again = account("Brasserie du Quai", Some("Nantes"));
    let error = asked(&ada, "POST", "/accounts", again).await;
    assert_eq!(names(&error).len(), 5);

    // Without the rule, nobody is asked any more, and nothing is left of it.
    let gone = format!("/schemas/duplicate_rules/{}", id(&rule));
    assert_eq!(ada.status("DELETE", &gone, Value::Null).await, 204);
    add(&ada, "Brasserie du Quai", Some("Nantes")).await;
    let left: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM schemas.alike) + (SELECT count(*) FROM schemas.alike_rules)",
    )
    .fetch_one(&inside(&pool, "One").await)
    .await
    .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrations = false)]
async fn a_rule_is_tried_with_each_level(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "One", "ada@example.com").await;
    for name in [
        "Brasserie du Quai",
        "Brasserie du Quay",
        "SARL Brasserie du Quai",
        "Hôtel des Lilas",
        "Hotel Lilas",
        "Ateliers Bruyere",
        "Bruyère Atelier",
        "Site 1",
        "Site 2",
        "HP",
        "HQ",
        "BMW France",
        "KIA France",
        "SARL",
    ] {
        ada.another(
            "POST",
            "/accounts",
            json!({ "name": name, "status": "customer" }),
        )
        .await;
    }
    let strict = [
        "Brasserie du Quai = Brasserie du Quay",
        "Brasserie du Quai = SARL Brasserie du Quai",
        "Brasserie du Quay = SARL Brasserie du Quai",
    ];
    let normal = "Hotel Lilas = Hôtel des Lilas";
    let flexible = "Ateliers Bruyere = Bruyère Atelier";
    assert_eq!(tried(&ada, &alike("strict", &["name"])).await, strict);
    let mut found = strict.to_vec();
    found.push(normal);
    assert_eq!(tried(&ada, &alike("normal", &["name"])).await, found);
    found.insert(0, flexible);
    assert_eq!(tried(&ada, &alike("flexible", &["name"])).await, found);

    // What finds the same at once tells the same when someone saves.
    for level in ["strict", "normal", "flexible"] {
        let rule = ada.ok("POST", RULES, alike(level, &["name"])).await;
        let error = asked(
            &ada,
            "POST",
            "/accounts",
            json!({ "name": "Brasserie du Quai", "status": "customer" }),
        )
        .await;
        assert_eq!(names(&error).len(), 3, "{level}");
        let other = json!({ "name": "Atelier Bruyère", "status": "customer" });
        let (_, answer) = ada.send("POST", "/accounts", other).await;
        let count = answer["error"]["records"].as_array().map_or(0, Vec::len);
        assert_eq!(count, if level == "flexible" { 2 } else { 1 }, "{answer}");
        let gone = format!("/schemas/duplicate_rules/{}", id(&rule));
        ada.ok("DELETE", &gone, Value::Null).await;
    }
}

#[sqlx::test(migrations = false)]
async fn a_list_of_words_counts_at_once(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "One", "ada@example.com").await;
    let list = json!({ "list": { "key": "words", "labels": { "fr": "Mots" } }, "values": [] });
    ada.ok("POST", "/schemas/lists", list).await;
    add(&ada, "Garage Martin", None).await;
    let mut rule = alike("strict", &["name"]);
    rule["alike"]["name"]["ignored"] = json!("words");
    let made = ada.ok("POST", RULES, rule).await;
    let new = json!({ "name": "Martin", "status": "customer" });
    let martin = ada.ok("POST", "/accounts", new.clone()).await;
    let values = "/schemas/lists/words/values";
    let word = json!({ "labels": { "fr": "GARAGE" } });
    ada.ok("POST", values, word).await;
    let word = ada.ok("GET", values, Value::Null).await[0].clone();
    let error = asked(&ada, "POST", "/accounts", new.clone()).await;
    assert_eq!(names(&error), ["Garage Martin", "Martin"]);
    let gone = format!("{values}/{}/archive", id(&word));
    ada.ok("POST", &gone, Value::Null).await;
    let error = asked(&ada, "POST", "/accounts", new).await;
    assert_eq!(error["records"].as_array().unwrap().len(), 1);
    assert_eq!(error["records"][0]["id"], martin["id"]);

    // It stays as long as the rule needs it.
    let (status, answer) = ada
        .send("DELETE", "/schemas/lists/words", Value::Null)
        .await;
    assert_eq!(status.as_u16(), 409, "{answer}");
    assert_eq!(
        answer["error"]["used_by"][0]["labels"]["fr"],
        "Noms proches"
    );

    // Only texts can be alike, and only with a list that exists.
    let url = format!("/schemas/duplicate_rules/{}", id(&made));
    let change = |fields: Value, alike: Value| {
        json!({ "labels": { "fr": "Noms proches" }, "fields": fields, "loose": true,
                "alike": alike })
    };
    for (fields, alike) in [
        (
            json!(["status"]),
            json!({ "status": { "level": "normal" } }),
        ),
        (json!(["website"]), json!({ "name": { "level": "normal" } })),
        (
            json!(["name"]),
            json!({ "name": { "level": "normal", "ignored": "nothing" } }),
        ),
    ] {
        let status = ada.status("PUT", &url, change(fields, alike)).await;
        assert_eq!(status, 422);
    }
    // It can become sure again, once nothing is there twice.
    ada.ok("PUT", &url, change(json!(["name"]), json!({})))
        .await;
    assert_eq!(
        ada.status("DELETE", "/schemas/lists/words", Value::Null)
            .await,
        204
    );
}

#[sqlx::test(migrations = false)]
async fn nobody_is_told_of_what_they_do_not_see(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "One", "ada@example.com").await;
    ada.ok("POST", RULES, alike("normal", &["name"])).await;
    add(&ada, "Brasserie du Quai", None).await;
    let role = json!({ "name": "Commercial", "permissions": ["accounts.write"],
                       "scopes": { "accounts.read": "own" } });
    let role = ada.ok("POST", "/roles", role).await["id"].clone();
    let paul = join_as(&ada, "paul", &role).await;
    let me = paul.get("/auth/me").await.1["user"]["id"].clone();
    let mine = |name: &str| json!({ "name": name, "status": "customer", "assigned_user_id": me });
    paul.ok("POST", "/accounts", mine("SARL Brasserie du Quai"))
        .await;
    let error = asked(&paul, "POST", "/accounts", mine("Brasserie du Quay")).await;
    assert_eq!(names(&error), ["SARL Brasserie du Quai"]);
}

#[sqlx::test(migrations = false)]
async fn programs_and_workflows_are_told_afterwards(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = actions::ready(&db).await;
    let near = |target: &str| {
        (
            format!("/schemas/tables/{target}/duplicate_rules"),
            alike("normal", &["name"]),
        )
    };
    for target in ["m_support.ticket", "accounts"] {
        let (path, rule) = near(target);
        recette.ok("POST", &path, rule).await;
    }
    let mut running = step("running", "En cours", json!([]));
    let folder = json!({ "extended.folder": constant(json!("D")) });
    running["actions"] = json!([making("one", actions::TICKET, "Installer", folder)]);
    let ready = step("ready", "À préparer", json!([button("Lancer", "running")]));
    let workflow = json!({ "key": "installation", "labels": { "fr": "Installation" },
        "object": "account",
        "definition": { "starts": [{ "event": "account.created" }], "steps": [ready, running] } });
    recette.ok("POST", SUPPORT, workflow).await;
    close(&recette).await;

    let (un, deux) = (
        actions::account(&recette, "Un", None).await,
        actions::account(&recette, "Deuxième", None).await,
    );
    actions::settle(&db).await;
    for account in [&un, &deux] {
        // Who presses the button is asked nothing: they did not type it.
        let (status, answer) = actions::press(&recette, account, 0).await;
        assert_eq!(status.as_u16(), 204, "{answer}");
    }
    let tickets = actions::made(&recette, actions::TICKETS).await;
    assert_eq!(tickets.len(), 2);
    let passages = actions::passages(&recette, &format!("/accounts/{deux}")).await;
    let told = passages
        .iter()
        .find_map(|(_, last, _)| last["made"][0]["similar"].as_array());
    assert_eq!(told, Some(&vec![tickets[0]["id"].clone()]), "{passages:?}");

    let agent = program(&recette, &["accounts.write"]).await;
    let made = async |name: &str| {
        let values = json!({ "values": { "name": name } });
        let create = "/v1/views/accounts/actions/create";
        agent.ok("POST", create, values).await
    };
    let first = made("Brasserie du Quai").await;
    assert_eq!(first["similar"], Value::Null, "{first}");
    let second = made("SARL Brasserie du Quai").await;
    assert_eq!(
        second["similar"],
        json!([{ "view": "accounts", "key": first["key"], "name": "Brasserie du Quai",
                 "archived": false }])
    );
}

#[sqlx::test(migrations = false)]
async fn a_message_tells_what_its_records_look_like(pool: PgPool) {
    let steps = json!([transactions::step(
        ORDER,
        "add",
        &[],
        r#"{ "name": $.event.numero, "number": $.event.numero }"#
    )]);
    let sales = Sales::ready(&pool).await;
    let path = format!("/schemas/tables/{ORDER}/duplicate_rules");
    let near = json!({ "key": "near", "labels": { "fr": "Noms proches" }, "fields": ["name"],
                       "loose": true, "alike": { "name": { "level": "normal" } } });
    sales.recette.ok("POST", &path, near).await;
    sales.saved(&steps).await;
    ended_batch(&sales.recette).await;
    let first = sales
        .done(&transactions::order("Chaises du Quai", &[]))
        .await;
    assert_eq!(first["warnings"], Value::Null, "{first}");
    let of_first = sales.orders().await[0]["id"].clone();
    let similar = json!([{ "step": 1, "table": ORDER, "row": null,
                           "object": "m_sales:order", "records": [of_first] }]);
    let second = transactions::order("Chaises du Quay", &[]);
    // The trial tells it, and keeps nothing.
    open(&sales.recette).await;
    let trial = transactions::trial(&sales.made, &steps, &second);
    let tried = sales
        .recette
        .ok("POST", "/transactions/sales/trial", trial)
        .await;
    assert_eq!(tried["warnings"]["similar"], similar, "{tried}");
    // It is made all the same.
    let closed = json!({ "name": "Rien" });
    sales.recette.ok("POST", CLOSE, closed).await;
    let second = sales.done(&second).await;
    assert_eq!(second["warnings"]["similar"], similar, "{second}");
    assert_eq!(sales.orders().await.len(), 2);
}
