//! What a record comes from: its history is told with its own, and nothing is copied.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join_as;
use crate::common::{Client, app, db};
use crate::merging::merge;
use crate::modules::{MODULES, change, refusal, why};
use crate::objects::{DEALS, close, field, id, ready, schema_of};
use crate::removal::get;
use crate::users::tenant;
use crate::views::{program, read};
use crate::widgets;

/// « Vient de », of the accounts: the contacts are the leads that gave them.
fn comes_from(target: &str) -> Value {
    let mut field = field("came_from", "Vient de", "link");
    field["target"] = json!(target);
    field["multiple"] = json!(true);
    field["tells_history"] = json!(true);
    field
}

/// The same without what never changes.
fn update(field: &Value, changes: &Value) -> Value {
    let mut update = json!({ "labels": field["labels"], "required": false,
                             "multiple": field["multiple"], "position": field["position"] });
    let changes = changes.as_object().unwrap().clone();
    update.as_object_mut().unwrap().extend(changes);
    update
}

async fn lead(client: &Client, name: &str) -> String {
    let contact = json!({ "contact": { "last_name": name } });
    id(&client.ok("POST", "/contacts", contact).await).to_owned()
}

/// Another name for this one, which its history tells.
async fn rename(client: &Client, lead: &str, name: &str, extended: Value) {
    let path = format!("/contacts/{lead}");
    let version = get(client, &path).await["version"].clone();
    let contact = json!({ "last_name": name, "extended": extended });
    let body = json!({ "version": version, "contact": contact });
    client.ok("PUT", &path, body).await;
}

async fn account(client: &Client, name: &str, leads: &[&str]) -> String {
    let account = json!({ "name": name, "status": "customer",
                          "extended": { "came_from": leads } });
    id(&client.ok("POST", "/accounts", account).await).to_owned()
}

/// What happened, each with the name of the record when it is another one.
async fn told(client: &Client, path: &str) -> Vec<String> {
    let events = get(client, path).await;
    let events = events.as_array().unwrap().iter();
    let told = events.map(|event| {
        let kind = event["kind"].as_str().unwrap();
        match event["of"]["name"].as_str() {
            Some(name) => format!("{kind} {name}"),
            None => kind.to_owned(),
        }
    });
    told.collect()
}

fn names(list: &Value) -> Vec<&str> {
    let list = list.as_array().unwrap().iter();
    list.map(|one| one["name"].as_str().unwrap()).collect()
}

struct Shop {
    ada: Client,
    fields: String,
    field: Value,
}

async fn shop(pool: &PgPool) -> Shop {
    let db = db(pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Norelia", "ada@example.com").await;
    let fields = schema_of(&ada, "accounts").await;
    let field = ada.ok("POST", &fields, comes_from("contacts")).await;
    Shop { ada, fields, field }
}

#[sqlx::test(migrations = false)]
async fn only_a_link_to_records_tells_their_history(pool: PgPool) {
    let Shop { ada, fields, field } = shop(&pool).await;
    assert_eq!(
        (&field["tells_history"], &field["multiple"]),
        (&json!(true), &json!(true))
    );
    for (key, target) in [("seller", json!("user")), ("text", Value::Null)] {
        let mut other = comes_from("contacts");
        other["key"] = json!(key);
        other["labels"] = json!({ "fr": key });
        other["target"] = target;
        if other["target"].is_null() {
            other["type"] = json!("text");
        }
        let answer = ada.send("POST", &fields, other).await;
        assert_eq!(why(&answer), refusal(422, "tells_history", "rule_mismatch"));
    }
    // The rows of a linked table have no history of their own.
    let links = schema_of(&ada, "contacts.links").await;
    let answer = ada.send("POST", &links, comes_from("accounts")).await;
    assert_eq!(why(&answer), refusal(422, "tells_history", "rule_mismatch"));

    // No by default, and it stays as it is when nothing is said of it.
    let mut plain = comes_from("contacts");
    plain.as_object_mut().unwrap().remove("tells_history");
    plain["key"] = json!("broker");
    plain["labels"] = json!({ "fr": "Courtier" });
    let broker = ada.ok("POST", &fields, plain).await;
    assert_eq!(broker["tells_history"], false);
    let one = format!("{fields}/{}", id(&field));
    let named = update(&field, &json!({ "labels": { "fr": "Origine" } }));
    let after = ada.ok("PUT", &one, named).await;
    assert_eq!(after["tells_history"], true);
}

#[sqlx::test(migrations = false)]
async fn a_record_tells_the_past_of_all_its_leads(pool: PgPool) {
    let Shop { ada, fields, field } = shop(&pool).await;
    let first = lead(&ada, "Premier").await;
    let second = lead(&ada, "Second").await;
    let third = lead(&ada, "Troisième").await;
    let quai = account(&ada, "Quai", &[&first, &second]).await;
    // Found again by a third one.
    let path = format!("/accounts/{quai}");
    let now = get(&ada, &path).await;
    let body = json!({ "version": now["version"], "account": { "name": "Quai",
        "status": "customer", "extended": { "came_from": [first, second, third] } } });
    ada.ok("PUT", &path, body).await;
    // What happens to one afterwards shows too.
    rename(&ada, &first, "Premier bis", json!({})).await;

    let history = format!("{path}/history");
    let all = [
        "contact.updated Premier bis",
        "account.updated",
        "account.created",
        "contact.created Troisième",
        "contact.created Second",
        "contact.created Premier bis",
    ];
    assert_eq!(told(&ada, &format!("{history}?sources=true")).await, all);
    assert_eq!(
        told(&ada, &history).await,
        ["account.updated", "account.created"]
    );
    // By pages.
    let page = get(&ada, &format!("{history}?sources=true&limit=3")).await;
    let last = page[2]["id"].as_i64().unwrap();
    let next = format!("{history}?sources=true&limit=3&before={last}");
    assert_eq!(told(&ada, &next).await, all[3..]);
    let event = &get(&ada, &format!("{history}?sources=true")).await[0];
    assert_eq!(event["of"]["target"], "contacts");
    assert_eq!(event["of"]["id"], json!(first));
    assert!(!event["changes"].as_array().unwrap().is_empty());

    // Both ways.
    let around = get(&ada, &format!("/schemas/sources/accounts/{quai}")).await;
    assert_eq!(
        names(&around["from"]),
        ["Premier bis", "Second", "Troisième"]
    );
    assert_eq!(around["gave"], json!([]));
    let around = get(&ada, &format!("/schemas/sources/contacts/{first}")).await;
    assert_eq!(around["from"], json!([]));
    assert_eq!(names(&around["gave"]), ["Quai"]);
    assert_eq!(around["gave"][0]["one"]["fr"], "Compte");
    assert_eq!(around["gave"][0]["target"], "accounts");

    // An archived lead is told as before.
    ada.ok("POST", &format!("/contacts/{second}/archive"), Value::Null)
        .await;
    let now = told(&ada, &format!("{history}?sources=true")).await;
    assert_eq!(now.len(), all.len() + 1, "{now:?}");
    assert_eq!(now[0], "contact.archived Second");

    // A program reads it alone, or with that of the leads.
    let site = program(&ada, &["accounts.read", "contacts.read"]).await;
    for (query, expected) in [("", 2), ("&sources=true", 7)] {
        let record = format!("/accounts/records/{quai}?section=accounts.history{query}");
        let found = read(&site, &record).await;
        assert_eq!(found["sections"][0]["total"], expected, "{found}");
    }

    // Without the setting, then without the field, its own lines are left.
    let one = format!("{fields}/{}", id(&field));
    let off = update(&field, &json!({ "tells_history": false }));
    ada.ok("PUT", &one, off).await;
    assert_eq!(
        told(&ada, &format!("{history}?sources=true")).await.len(),
        2
    );
    let on = update(&field, &json!({ "tells_history": true }));
    ada.ok("PUT", &one, on).await;
    assert_eq!(
        told(&ada, &format!("{history}?sources=true")).await.len(),
        7
    );
    ada.ok("POST", &format!("{one}/archive"), Value::Null).await;
    assert_eq!(
        told(&ada, &format!("{history}?sources=true")).await.len(),
        2
    );
    let leads = format!("/contacts/{first}/history");
    assert_eq!(told(&ada, &leads).await.len(), 2);
}

#[sqlx::test(migrations = false)]
async fn a_chain_is_followed_and_a_loop_ends(pool: PgPool) {
    let Shop { ada, .. } = shop(&pool).await;
    let contacts = schema_of(&ada, "contacts").await;
    let mut back = comes_from("accounts");
    back["multiple"] = json!(false);
    ada.ok("POST", &contacts, back).await;

    let root = account(&ada, "Racine", &[]).await;
    let middle = lead(&ada, "Milieu").await;
    rename(&ada, &middle, "Milieu", json!({ "came_from": root })).await;
    let leaf = account(&ada, "Feuille", &[&middle]).await;
    let history = format!("/accounts/{leaf}/history?sources=true");
    let chain = [
        "account.created",
        "contact.updated Milieu",
        "contact.created Milieu",
        "account.created Racine",
    ];
    assert_eq!(told(&ada, &history).await, chain);

    // The first one now comes from the last one.
    rename(&ada, &middle, "Milieu", json!({ "came_from": leaf })).await;
    let looped = told(&ada, &history).await;
    assert_eq!(looped[0], "contact.updated Milieu");
    assert_eq!(looped.len(), 4, "{looped:?}");
    let around = get(&ada, &format!("/schemas/sources/accounts/{leaf}")).await;
    assert_eq!(names(&around["from"]), ["Milieu"]);
    assert_eq!(names(&around["gave"]), ["Milieu"]);
}

#[sqlx::test(migrations = false)]
async fn nobody_learns_what_they_cannot_see(pool: PgPool) {
    let Shop { ada, .. } = shop(&pool).await;
    let contacts = schema_of(&ada, "contacts").await;
    let mut iban = field("iban", "IBAN", "text");
    iban["masked"] = json!(true);
    iban["seen_by"] = json!([]);
    ada.ok("POST", &contacts, iban).await;
    let julie = lead(&ada, "Julie").await;
    rename(
        &ada,
        &julie,
        "Julie",
        json!({ "iban": "FR7630006000011234567890189" }),
    )
    .await;
    let quai = account(&ada, "Quai", &[&julie]).await;
    let history = format!("/accounts/{quai}/history?sources=true");

    // A masked value stays so.
    let all = get(&ada, &history).await;
    assert_eq!(all.as_array().unwrap().len(), 3);
    assert!(!all.to_string().contains("FR7630006"), "{all}");

    // Without the right to see the leads, nothing tells that there is one.
    let role = json!({ "name": "Comptes", "permissions": ["accounts.read"] });
    let role = ada.ok("POST", "/roles", role).await;
    let bob = join_as(&ada, "bob", &role["id"]).await;
    assert_eq!(told(&bob, &history).await, ["account.created"]);
    let around = get(&bob, &format!("/schemas/sources/accounts/{quai}")).await;
    assert_eq!(around, json!({ "from": [], "gave": [] }));
    let path = format!("/schemas/sources/contacts/{julie}");
    assert_eq!(bob.status("GET", &path, Value::Null).await, 404);
    // The other way round, who only sees the leads is not told what they gave.
    let role = json!({ "name": "Leads", "permissions": ["contacts.read"] });
    let role = ada.ok("POST", "/roles", role).await;
    let max = join_as(&ada, "max", &role["id"]).await;
    assert_eq!(get(&max, &path).await, json!({ "from": [], "gave": [] }));

    // Anonymised, its lines say no more here than there.
    let anonymise = format!("/contacts/{julie}/anonymise");
    assert_eq!(ada.status("POST", &anonymise, Value::Null).await, 204);
    let all = get(&ada, &history).await.to_string();
    assert!(all.contains("contact.anonymised"), "{all}");
    for event in get(&ada, &history).await.as_array().unwrap() {
        assert!(!event["changes"].to_string().contains("Julie"), "{event}");
        assert_ne!(event["of"]["name"], "Julie");
    }
}

#[sqlx::test(migrations = false)]
async fn a_link_to_several_records_is_one_like_others(pool: PgPool) {
    let Shop { ada, .. } = shop(&pool).await;
    let first = lead(&ada, "Premier").await;
    let second = lead(&ada, "Second").await;
    let quai = account(&ada, "Quai", &[&first, &second]).await;
    let path = format!("/accounts/{quai}");
    let account = get(&ada, &path).await;
    assert_eq!(account["extended"]["came_from"], json!([first, second]));

    // Each one is checked.
    let nobody = "00000000-0000-0000-0000-000000000000";
    let add = |leads: Value| json!({ "name": "Port", "status": "customer", "extended": { "came_from": leads } });
    let answer = ada
        .send("POST", "/accounts", add(json!([first, nobody])))
        .await;
    assert_eq!(
        why(&answer),
        refusal(422, "extended.came_from", "unknown_record")
    );
    let answer = ada
        .send("POST", "/accounts", add(json!([first, first])))
        .await;
    assert_eq!(answer.0, 422);

    // A widget shows the leads of the account, and the accounts of a lead.
    for (object, title, screen, way, record, count) in [
        (
            "contact",
            "Leads",
            "account",
            "extended.came_from",
            &quai,
            2,
        ),
        (
            "account",
            "Comptes",
            "contact",
            "account.came_from",
            &first,
            1,
        ),
    ] {
        let total =
            json!({ "places": { "value": [{ "type": "calculation", "calculation": "count" }] } });
        let widget = widgets::widget(title, "number", object, total);
        let key = widgets::add(&ada, widget).await["key"].clone();
        let key = key.as_str().unwrap();
        let placed = widgets::placed(key, &[way]);
        let block = json!([widgets::section("top", json!([placed]))]);
        widgets::save(&ada, screen, block).await;
        let page = format!("/widgets/screens/{screen}/data/{key}?record={record}");
        let shown = get(&ada, &page).await.to_string();
        assert!(shown.contains(&format!("\"values\":[{count}]")), "{shown}");
    }

    // Merged, the one that stays takes the place of the other, once.
    let (status, body) = merge(&ada, "contact", &first, &json!({ "with": second })).await;
    assert!(status.is_success(), "{body}");
    let after = get(&ada, &path).await;
    assert_eq!(after["extended"]["came_from"], json!([first]));
    assert_ne!(after["version"], account["version"]);
}

#[sqlx::test(migrations = false)]
async fn several_answers_go_to_copies(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let sales = change("Ventes", &["base"]);
    recette.ok("PUT", &format!("{MODULES}/sales"), sales).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    recette.ok("POST", &fields, comes_from("accounts")).await;
    close(&recette).await;
    let quai = recette.create("Quai", None).await;
    let port = recette.create("Port", None).await;
    let deal = |given: Value| json!({ "name": "Lyon", "extended": { "came_from": given } });
    let made = recette.ok("POST", DEALS, deal(json!([quai, port]))).await;
    // One that stands alone is a list, as presets and workflows copy it.
    let alone = recette.ok("POST", DEALS, deal(json!(quai))).await;
    assert_eq!(alone["extended"]["came_from"], json!([quai]));

    let mut input = norelia.input("Essai");
    input["source_id"] = copy["id"].clone();
    let essai = norelia.within(&norelia.copy(input).await);
    let one = format!("{DEALS}/{}", id(&made));
    let found = get(&essai, &one).await;
    assert_eq!(found["extended"]["came_from"], json!([quai, port]));
    let around = format!("/schemas/sources/m_sales.deal/{}", id(&made));
    let around = get(&essai, &around).await;
    assert_eq!(around["from"].as_array().unwrap().len(), 2, "{around}");
}
