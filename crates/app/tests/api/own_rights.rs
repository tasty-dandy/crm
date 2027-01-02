//! A specialization can have its own rights to be seen and changed, apart from those on the
//! record.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join_as;
use crate::batches::open;
use crate::common::{Client, db};
use crate::files::{PDF, content, send, sent, state};
use crate::modules::{MODULES, change, refusal, why};
use crate::objects::{close, field, id, ready, schema_of};
use crate::removal::get;

pub const TERMS: &str = "m_sales.base__accounts__terms";
const TABLES: &str = "/schemas/modules/sales/linked_tables";
const ONE: &str = "/schemas/modules/sales/linked_tables/accounts/terms";
const READ: &str = "m_sales:base__accounts__terms.read";
const WRITE: &str = "m_sales:base__accounts__terms.write";

fn terms(own_rights: bool) -> Value {
    json!({ "object": "accounts", "key": "terms", "labels": { "fr": "Conditions" },
            "kind": "specialization", "guard": null, "own_rights": own_rights })
}

fn changed(own_rights: bool) -> Value {
    json!({ "labels": { "fr": "Conditions" }, "guard": null, "own_rights": own_rights })
}

/// « Conditions », that every account has, with a payment to choose and a discount.
pub async fn conditions(recette: &Client, own_rights: bool) {
    let sales = change("Ventes", &["base"]);
    recette.ok("PUT", &format!("{MODULES}/sales"), sales).await;
    recette.ok("POST", TABLES, terms(own_rights)).await;
    let fields = schema_of(recette, TERMS).await;
    for one in [
        field("payment", "Paiement", "text"),
        field("discount", "Remise", "number"),
    ] {
        recette.ok("POST", &fields, one).await;
    }
}

struct Team {
    admin: Client,
    /// Changes the accounts, and only sees the conditions.
    seller: Client,
    /// Changes the conditions, and only sees the accounts.
    accountant: Client,
    /// Changes the accounts, and may not know of the conditions.
    other: Client,
}

async fn role(admin: &Client, name: &str, permissions: &[&str]) -> Value {
    let role = json!({ "name": name, "permissions": permissions });
    admin.ok("POST", "/roles", role).await
}

async fn team(pool: &PgPool) -> Team {
    let db = db(pool).await;
    let (_, _, admin) = ready(&db).await;
    conditions(&admin, true).await;
    let mut people = Vec::new();
    for (name, permissions) in [
        ("seller", &["accounts.write", READ][..]),
        // What it goes with is given too, and what that goes with.
        ("accountant", &[WRITE]),
        ("other", &["accounts.write"]),
    ] {
        let role = role(&admin, name, permissions).await;
        people.push(join_as(&admin, name, &role["id"]).await);
    }
    close(&admin).await;
    let [seller, accountant, other] = people.try_into().ok().unwrap();
    Team {
        admin,
        seller,
        accountant,
        other,
    }
}

fn account(name: &str, conditions: Value) -> Value {
    let all = match conditions {
        Value::Null => json!({}),
        given => json!({ "terms": given }),
    };
    json!({ "name": name, "status": "customer", "specializations": all })
}

async fn add(client: &Client, name: &str, conditions: Value) -> String {
    let made = client.ok("POST", "/accounts", account(name, conditions));
    format!("/accounts/{}", id(&made.await))
}

async fn save(client: &Client, one: &str, name: &str, conditions: Value) -> (u16, Value) {
    let version = get(client, one).await["version"].clone();
    let body = json!({ "version": version, "account": account(name, conditions) });
    let (status, answer) = client.send("PUT", one, body).await;
    (status.as_u16(), answer)
}

fn told(account: &Value) -> &Value {
    &account["specializations"][0]
}

#[sqlx::test(migrations = false)]
async fn nobody_loses_or_gains_anything_when_it_has_its_own_rights(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, admin) = ready(&db).await;
    conditions(&admin, false).await;
    let permissions = get(&admin, "/permissions").await.to_string();
    assert!(!permissions.contains(READ), "{permissions}");
    for (name, permission) in [
        ("Commercial", "accounts.write"),
        ("Lecteur", "accounts.read"),
        ("Autre", "contacts.read"),
    ] {
        role(&admin, name, &[permission]).await;
    }
    let has = async |name: &str| {
        let roles = get(&admin, "/roles").await;
        let mut roles = roles.as_array().unwrap().iter();
        let role = roles.find(|role| role["name"] == name).unwrap();
        let given = role["permissions"].as_array().unwrap();
        [READ, WRITE].map(|one| given.contains(&json!(one)))
    };
    assert_eq!(has("Commercial").await, [false, false]);

    admin.ok("PUT", ONE, changed(true)).await;
    assert_eq!(has("Commercial").await, [true, true]);
    assert_eq!(has("Lecteur").await, [true, false]);
    assert_eq!(has("Autre").await, [false, false]);
    assert!(get(&admin, "/permissions").await.to_string().contains(READ));

    // What someone took away comes back: the roles are told first.
    let roles = get(&admin, "/roles").await;
    let mut roles = roles.as_array().unwrap().iter();
    let seller = roles.find(|role| role["name"] == "Commercial").unwrap();
    let less = json!({ "name": "Commercial", "permissions": ["accounts.write"] });
    let path = format!("/roles/{}", id(seller));
    admin.ok("PUT", &path, less).await;
    assert_eq!(has("Commercial").await, [false, false]);
    let answer = admin.send("PUT", ONE, changed(false)).await;
    assert_eq!(why(&answer), refusal(409, "own_rights", "follows_again"));
    let said = answer.1["error"]["consequences"]["fr"].as_str().unwrap();
    assert!(said.contains("Commercial"), "{said}");
    let mut sure = changed(false);
    sure["confirmed"] = json!(true);
    admin.ok("PUT", ONE, sure).await;
    let permissions = get(&admin, "/permissions").await.to_string();
    assert!(!permissions.contains(READ), "{permissions}");
    assert_eq!(has("Lecteur").await, [false, false]);
}

#[sqlx::test(migrations = false)]
async fn each_one_changes_what_they_may(pool: PgPool) {
    let team = team(&pool).await;
    let one = add(&team.admin, "Durand", json!({ "payment": "30 jours" })).await;

    // The seller sees them, and changes the rest.
    let seen = get(&team.seller, &one).await;
    assert_eq!(told(&seen)["extended"]["payment"], "30 jours");
    assert_eq!(told(&seen)["can_write"], false);
    let same = json!({ "payment": "30 jours" });
    assert_eq!(save(&team.seller, &one, "Durand SA", same).await.0, 200);
    let answer = save(
        &team.seller,
        &one,
        "Martin",
        json!({ "payment": "Comptant" }),
    )
    .await;
    assert_eq!(answer.0, 403, "{}", answer.1);
    assert_eq!(answer.1["error"]["field"], "specializations.terms");
    let kept = get(&team.seller, &one).await;
    assert_eq!(kept["name"], "Durand SA");
    assert_eq!(told(&kept)["extended"]["payment"], "30 jours");

    // The accountant changes them, and nothing else.
    let now = json!({ "payment": "60 jours" });
    let answer = save(&team.accountant, &one, "Durand SA", now.clone()).await;
    assert_eq!(answer.0, 200, "{}", answer.1);
    let seen = get(&team.accountant, &one).await;
    assert_eq!(told(&seen)["extended"]["payment"], "60 jours");
    assert_eq!(told(&seen)["can_write"], true);
    let both = json!({ "payment": "Comptant" });
    assert_eq!(save(&team.accountant, &one, "Autre", both).await.0, 403);
    assert_eq!(save(&team.accountant, &one, "Autre", now).await.0, 403);
    let kept = get(&team.accountant, &one).await;
    assert_eq!(kept["name"], "Durand SA");
    assert_eq!(told(&kept)["extended"]["payment"], "60 jours");
    let new = account("Neuf", Value::Null);
    assert_eq!(team.accountant.status("POST", "/accounts", new).await, 403);

    // The buttons say the same.
    let path = format!("/v1/views/accounts/records/{}", &one["/accounts/".len()..]);
    for (client, fields) in [(&team.seller, true), (&team.accountant, false)] {
        let form = get(client, &format!("{path}/actions/edit")).await;
        let form = form.to_string();
        assert_eq!(form.contains("\"name\":\"name\""), fields, "{form}");
        assert_eq!(form.contains("specializations.terms.payment"), !fields);
    }
}

#[sqlx::test(migrations = false)]
async fn nothing_tells_that_it_is_there(pool: PgPool) {
    let team = team(&pool).await;
    let one = add(&team.admin, "Durand", json!({ "payment": "30 jours" })).await;
    let before = get(&team.other, &format!("{one}/history")).await;
    let now = json!({ "payment": "60 jours" });
    assert_eq!(save(&team.accountant, &one, "Durand", now).await.0, 200);

    let id = &one["/accounts/".len()..];
    let all = [
        one.clone(),
        "/accounts".to_owned(),
        format!("{one}/history"),
        "/schemas".to_owned(),
        "/schemas/linked_tables".to_owned(),
        "/structure".to_owned(),
        "/permissions".to_owned(),
        "/roles".to_owned(),
        "/v1/views".to_owned(),
        "/v1/views/accounts".to_owned(),
        "/v1/views/accounts/records".to_owned(),
        format!("/v1/views/accounts/records/{id}"),
        format!("/v1/views/accounts/records/{id}/changes"),
        "/widgets/screens".to_owned(),
        "/widgets/screens/accounts:record/page".to_owned(),
        "/guards/objects".to_owned(),
    ];
    for path in &all {
        let (status, told) = team.other.get(path).await;
        println!("{path} {status}");
        let text = told.to_string();
        for word in ["Conditions", "terms", "60 jours", "30 jours", "payment"] {
            assert!(!text.contains(word), "{path} {word} {text}");
        }
    }
    let history = get(&team.other, &format!("{one}/history")).await;
    assert_eq!(history, before);
    let history = get(&team.seller, &format!("{one}/history")).await;
    assert!(history.to_string().contains("60 jours"), "{history}");

    // To name it is refused as anything that is not there.
    let answer = save(&team.other, &one, "Durand", json!({ "payment": "x" })).await;
    assert_eq!(answer.1["error"]["reason"], "unknown_property");
    // They save the rest: what they do not see stays.
    let saved = save(&team.other, &one, "Durand SA", Value::Null).await;
    assert_eq!(saved.0, 200, "{}", saved.1);
    let seen = get(&team.seller, &one).await;
    assert_eq!(told(&seen)["extended"]["payment"], "60 jours");
}

#[sqlx::test(migrations = false)]
async fn what_someone_cannot_fill_in_waits_for_who_can(pool: PgPool) {
    let team = team(&pool).await;
    open(&team.admin).await;
    let path = schema_of(&team.admin, TERMS).await;
    let schema = get(&team.admin, path.trim_end_matches("/fields")).await;
    let mut fields = schema["fields"].as_array().unwrap().iter();
    let payment = fields.find(|one| one["key"] == "payment").unwrap();
    let path = format!("{path}/{}", id(payment));
    let required = json!({ "labels": { "fr": "Paiement" }, "required": true, "multiple": false, "position": 0 });
    team.admin.ok("PUT", &path, required).await;
    close(&team.admin).await;

    for client in [&team.seller, &team.other] {
        let one = add(client, "Neuf", Value::Null).await;
        let seen = get(&team.accountant, &one).await;
        assert_eq!(told(&seen)["missing"], json!(["payment"]));
        // Who can fill it in has to.
        let answer = save(&team.accountant, &one, "Neuf", json!({ "discount": 5 })).await;
        assert_eq!(answer.0, 422, "{}", answer.1);
        let filled = json!({ "payment": "Comptant" });
        assert_eq!(save(&team.accountant, &one, "Neuf", filled).await.0, 200);
        let seen = get(&team.accountant, &one).await;
        assert_eq!(told(&seen)["missing"], json!([]));
    }
    let answer = team
        .admin
        .send("POST", "/accounts", account("Neuf", Value::Null))
        .await;
    assert_eq!(answer.0, 422, "{}", answer.1);
}

#[sqlx::test(migrations = false)]
async fn an_action_changes_only_what_it_may(pool: PgPool) {
    let team = team(&pool).await;
    let one = add(&team.admin, "Durand", json!({ "payment": "30 jours" })).await;
    let record = &one["/accounts/".len()..];
    let edit = format!("/v1/views/accounts/records/{record}/actions/edit");
    let request = get(&team.accountant, &edit).await["request"].clone();
    let values = json!({ "specializations.terms.payment": "60 jours" });
    let doing = json!({ "values": values, "request": request });
    team.accountant.ok("POST", &edit, doing).await;
    let request = get(&team.accountant, &edit).await["request"].clone();
    let values = json!({ "specializations.terms.payment": "Comptant", "name": "Autre" });
    let doing = json!({ "values": values, "request": request });
    let (status, _) = team.accountant.send("POST", &edit, doing).await;
    assert!(!status.is_success());
    let kept = get(&team.accountant, &one).await;
    assert_eq!(kept["name"], "Durand");
    assert_eq!(told(&kept)["extended"]["payment"], "60 jours");

    // A copy only takes what whoever makes it could save.
    let copy = format!("/schemas/copies/accounts/{record}");
    let own = get(&team.seller, &copy).await;
    assert_eq!(own["specializations"], json!({}));
    let all = get(&team.admin, &copy).await;
    assert_eq!(all["specializations"]["terms"]["payment"], "60 jours");
}

#[sqlx::test(migrations = false)]
async fn a_file_there_has_the_same_rights(pool: PgPool) {
    let team = team(&pool).await;
    open(&team.admin).await;
    let fields = schema_of(&team.admin, TERMS).await;
    let contract = field("contract", "Contrat", "file");
    let contract = team.admin.ok("POST", &fields, contract).await;
    close(&team.admin).await;
    let one = add(&team.admin, "Durand", Value::Null).await;
    assert_eq!(send(&team.seller, &contract, "c.pdf", PDF).await.0, 403);
    assert_eq!(send(&team.other, &contract, "c.pdf", PDF).await.0, 404);
    let file = sent(&team.accountant, &contract, "c.pdf", PDF).await;
    let given = json!({ "contract": file });
    let saved = save(&team.accountant, &one, "Durand", given).await;
    assert_eq!(saved.0, 200, "{}", saved.1);
    assert_eq!(content(&team.seller, &file).await.0, 200);
    assert_eq!(content(&team.other, &file).await.0, 404);
    assert_eq!(state(&team.seller, &file).await, "here");
    let lost = state(&team.other, &file).await;
    assert_eq!(lost, state(&team.other, &json!(uuid::Uuid::nil())).await);
}

#[sqlx::test(migrations = false)]
async fn it_stays_on_the_page_that_someone_else_arranges(pool: PgPool) {
    let team = team(&pool).await;
    open(&team.admin).await;
    let role = role(&team.admin, "Pages", &["accounts.read", "schemas.write"]).await;
    let pages = join_as(&team.admin, "pages", &role["id"]).await;
    let path = "/widgets/screens/account/layout";
    let supplied = |keys: &[&str]| {
        let content = keys.iter();
        let content = content.map(|key| json!({ "type": "supplied", "key": key }));
        json!([{ "key": "main", "width": "full", "arrangement": "top",
                 "content": content.collect::<Vec<_>>() }])
    };
    let key = format!("linked.{TERMS}");
    let layout = json!({ "version": null, "sections": supplied(&["accounts.addresses", &key, "accounts.owner"]) });
    team.admin.ok("PUT", path, layout).await;
    let keys = async |client: &Client| {
        let layout = get(client, path).await;
        let content = layout["sections"][0]["content"].as_array().unwrap().iter();
        let keys = content.map(|one| one["key"].as_str().unwrap().to_owned());
        let keys: Vec<_> = keys.collect();
        (keys, layout["version"].clone())
    };
    let (seen, version) = keys(&pages).await;
    assert_eq!(seen, ["accounts.addresses", "accounts.owner"]);
    let layout = json!({ "version": version, "sections": supplied(&["accounts.owner", "accounts.addresses"]) });
    let told = pages.ok("PUT", path, layout).await;
    assert!(!told.to_string().contains("terms"), "{told}");
    assert_eq!(
        keys(&team.admin).await.0,
        ["accounts.owner", "accounts.addresses", &key]
    );
}
