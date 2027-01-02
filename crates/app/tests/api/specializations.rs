//! What only some records of an object have: those that meet a guard.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join_as;
use crate::batches::open;
use crate::common::{Client, db, inside};
use crate::copies::count;
use crate::modules::{MODULES, change, files, refusal, why};
use crate::objects::{DEAL, DEALS, close, field, id, ready, schema_of};
use crate::removal::{apply, delete, ended_batch, get};
use crate::updates::{ended, update_of, used};

const OBJECT: &str = "m_sales.deal";
const BREAKDOWN: &str = "m_sales.deal__breakdown";
const SCORE: &str = "m_sales.base__accounts__score";
const TABLES: &str = "/schemas/modules/sales/linked_tables";
const ONE: &str = "/schemas/modules/sales/linked_tables/m_sales.deal/breakdown";

pub fn when(field: &str, value: &str) -> Value {
    json!({ "matching": "all", "conditions": [
        { "type": "field", "field": field, "is": "is", "value": value }] })
}

pub async fn guard(
    client: &Client,
    key: &str,
    name: &str,
    object: &str,
    definition: Value,
) -> Value {
    let input = json!({ "key": key, "labels": { "fr": name }, "object": object,
                        "definition": definition });
    client.ok("POST", "/guards", input).await
}

fn specialization(object: &str, key: &str, name: &str, guard: Value) -> Value {
    json!({ "object": object, "key": key, "labels": { "fr": name },
            "kind": "specialization", "guard": guard })
}

/// « Panne matérielle », for the opportunities whose category is « hardware ».
pub async fn breakdown(recette: &Client) -> Value {
    let fields = schema_of(recette, OBJECT).await;
    for one in [
        field("category", "Catégorie", "text"),
        field("size", "Taille", "number"),
    ] {
        recette.ok("POST", &fields, one).await;
    }
    let is = when("extended.category", "hardware");
    let hardware = guard(recette, "hardware", "Matériel", DEAL, is).await;
    let input = specialization(OBJECT, "breakdown", "Panne", json!("hardware"));
    recette.ok("POST", TABLES, input).await;
    let fields = schema_of(recette, BREAKDOWN).await;
    for one in [
        field("serial", "N° de série", "text"),
        field("cause", "Cause", "text"),
    ] {
        recette.ok("POST", &fields, one).await;
    }
    hardware
}

fn record(name: &str, category: &str, serial: Option<&str>) -> Value {
    let breakdown = serial.map(|serial| json!({ "breakdown": { "serial": serial } }));
    json!({ "name": name, "assigned_user_id": null, "extended": { "category": category },
            "specializations": breakdown.unwrap_or(json!({})) })
}

/// The record once it is made, with all that it has.
async fn add(client: &Client, name: &str, category: &str, serial: Option<&str>) -> Value {
    let input = record(name, category, serial);
    let made = client.ok("POST", DEALS, input).await;
    get(client, &of(&made)).await
}

async fn save(client: &Client, one: &str, version: i64, record: Value) -> Value {
    let input = json!({ "version": version, "record": record });
    client.ok("PUT", one, input).await;
    get(client, one).await
}

fn of(deal: &Value) -> String {
    format!("{DEALS}/{}", id(deal))
}

/// Whether it applies, and its number.
fn told(deal: &Value) -> (bool, &Value) {
    let one = &deal["specializations"][0];
    (one["active"].as_bool().unwrap(), &one["extended"]["serial"])
}

#[sqlx::test(migrations = false)]
async fn only_the_records_that_meet_its_guard_have_it(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    breakdown(&recette).await;
    close(&recette).await;

    let made = add(&recette, "Serveur", "hardware", Some("X1")).await;
    assert_eq!(told(&made), (true, &json!("X1")));
    assert_eq!(made["specializations"][0]["labels"]["fr"], "Panne");

    // For one that it is not about, the whole is refused.
    let answer = recette
        .send("POST", DEALS, record("Devis", "software", Some("X2")))
        .await;
    let refused = refusal(409, "specializations.breakdown", "specialization_inactive");
    assert_eq!(why(&answer), refused);
    assert_eq!(answer.1["error"]["guard"]["fr"], "Matériel");
    assert_eq!(get(&recette, DEALS).await["total"], 1);
    let other = add(&recette, "Devis", "software", None).await;
    assert_eq!(told(&other), (false, &Value::Null));
    let answer = recette
        .send("POST", DEALS, {
            let mut unknown = record("Devis", "software", None);
            unknown["specializations"] = json!({ "nothing": {} });
            unknown
        })
        .await;
    let refused = refusal(422, "specializations.nothing", "unknown_property");
    assert_eq!(why(&answer), refused);

    // Saved with the record: one version and one event for both.
    let one = of(&made);
    let both = json!({ "version": 1, "record": record("Serveur 2", "hardware", Some("X3")) });
    recette.ok("PUT", &one, both.clone()).await;
    let saved = get(&recette, &one).await;
    assert_eq!(
        (&saved["version"], told(&saved).1),
        (&json!(2), &json!("X3"))
    );
    let answer = recette.send("PUT", &one, both).await;
    assert_eq!(why(&answer), refusal(409, "-", "record_changed"));
    let history = get(&recette, &format!("{one}/history")).await;
    assert_eq!(history.as_array().unwrap().len(), 2);
    let changes = history[0]["changes"].as_array().unwrap();
    let touched = changes
        .iter()
        .map(|one| one["table_name"].as_str().unwrap());
    assert!(
        touched.clone().any(|table| table == BREAKDOWN),
        "{changes:?}"
    );
    // Alone, it is a change of the record too.
    let alone = record("Serveur 2", "hardware", Some("X4"));
    assert_eq!(save(&recette, &one, 2, alone).await["version"], 3);

    // It is no longer met: what is there stays, and does not change any more.
    let left = record("Serveur 2", "software", None);
    let left = save(&recette, &one, 3, left).await;
    assert_eq!(told(&left), (false, &json!("X4")));
    let same = record("Serveur 3", "software", Some("X4"));
    assert_eq!(told(&save(&recette, &one, 4, same).await).1, "X4");
    let other = json!({ "version": 5, "record": record("Serveur 3", "software", Some("X5")) });
    let answer = recette.send("PUT", &one, other).await;
    let refused = refusal(409, "specializations.breakdown", "specialization_inactive");
    assert_eq!(why(&answer), refused);
    // And it comes back with it.
    let back = record("Serveur 3", "hardware", None);
    let back = save(&recette, &one, 5, back).await;
    assert_eq!(told(&back), (true, &json!("X4")));
}

#[sqlx::test(migrations = false)]
async fn a_record_in_the_past_has_what_it_had(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    breakdown(&recette).await;
    close(&recette).await;
    let made = add(&recette, "Serveur", "hardware", Some("X1")).await;
    let before = chrono::Utc::now().to_rfc3339().replace('+', "%2B");
    let input = json!({ "version": 1, "record": record("Serveur", "software", None) });
    recette.ok("PUT", &of(&made), input).await;
    let input = json!({ "version": 2, "record": record("Serveur", "hardware", Some("X2")) });
    recette.ok("PUT", &of(&made), input).await;
    let past = get(&recette, &format!("{}?at={before}", of(&made))).await;
    assert_eq!(told(&past), (true, &json!("X1")));
}

#[sqlx::test(migrations = false)]
async fn a_record_being_typed_tells_what_it_would_have(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    breakdown(&recette).await;
    let big = json!({ "matching": "all", "conditions": [
        { "type": "field", "field": "extended.size", "is": "above", "value": 10 }] });
    guard(&recette, "big", "Grosse", DEAL, big).await;
    let input = specialization(OBJECT, "large", "Grosse", json!("big"));
    recette.ok("POST", TABLES, input).await;
    let input = specialization(OBJECT, "always", "Toujours", Value::Null);
    recette.ok("POST", TABLES, input).await;
    close(&recette).await;
    let made = add(&recette, "Serveur", "software", None).await;

    let path = format!("/schemas/specializations/{OBJECT}/active");
    for (typed, expected) in [
        (json!({}), json!(["always"])),
        (
            json!({ "extended": { "category": "hardware" } }),
            json!(["breakdown", "always"]),
        ),
        (
            json!({ "id": id(&made), "extended": { "category": "hardware", "size": 12 } }),
            json!(["breakdown", "large", "always"]),
        ),
        // Typed halfway, or anyhow.
        (
            json!({ "name": 3, "extended": { "category": ["a"], "size": "abc" } }),
            json!(["always"]),
        ),
        (json!({ "extended": "abc" }), json!(["always"])),
    ] {
        let answer = recette
            .send("POST", &path, json!({ "record": typed }))
            .await;
        assert_eq!(answer, (axum::http::StatusCode::OK, expected), "{typed}");
    }
    assert!(!told(&get(&recette, &of(&made)).await).0);
}

#[sqlx::test(migrations = false)]
async fn what_it_requires_is_asked_at_the_next_change(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    breakdown(&recette).await;
    close(&recette).await;
    let made = add(&recette, "Serveur", "hardware", None).await;
    let other = add(&recette, "Devis", "software", None).await;
    open(&recette).await;
    let fields = schema_of(&recette, BREAKDOWN).await;
    let mut owner = field("owner", "Qui", "text");
    owner["required"] = json!(true);
    recette.ok("POST", &fields, owner).await;
    // The same key in two of them: each has its own value.
    let input = specialization(OBJECT, "visit", "Visite", json!("hardware"));
    recette.ok("POST", TABLES, input).await;
    let fields = schema_of(&recette, "m_sales.deal__visit").await;
    recette
        .ok("POST", &fields, field("owner", "Qui", "text"))
        .await;
    close(&recette).await;

    get(&recette, &of(&made)).await;
    let renamed = json!({ "version": 1, "record": record("Serveur 2", "hardware", None) });
    let answer = recette.send("PUT", &of(&made), renamed.clone()).await;
    let refused = refusal(422, "specializations.breakdown.owner", "required");
    assert_eq!(why(&answer), refused);
    let mut whole = renamed;
    whole["record"]["specializations"] =
        json!({ "breakdown": { "owner": "Léa" }, "visit": { "owner": "Hugo" } });
    recette.ok("PUT", &of(&made), whole).await;
    let saved = get(&recette, &of(&made)).await;
    let all = saved["specializations"].as_array().unwrap();
    let owners: Vec<_> = all.iter().map(|one| &one["extended"]["owner"]).collect();
    assert_eq!(owners, ["Léa", "Hugo"]);
    // Nothing is asked of the others.
    let renamed = json!({ "version": 1, "record": record("Devis 2", "software", None) });
    recette.ok("PUT", &of(&other), renamed).await;
}

#[sqlx::test(migrations = false)]
async fn its_guard_changes_once_the_records_are_counted(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette) = ready(&db).await;
    let hardware = breakdown(&recette).await;
    let is = when("extended.category", "software");
    guard(&recette, "software", "Logiciel", DEAL, is).await;
    let is = when("status", "prospect");
    guard(&recette, "prospect", "Prospect", "account", is).await;
    close(&recette).await;
    add(&recette, "A", "hardware", Some("X1")).await;
    add(&recette, "B", "hardware", None).await;
    add(&recette, "C", "software", None).await;
    open(&recette).await;

    let path = format!("/schemas/specializations/{OBJECT}/concerned");
    let all = get(&recette, &path).await;
    let expected = json!({ "total": 3, "concerned": 3, "leaving": 0, "filled": 0 });
    assert_eq!(all, expected);
    let other = get(&recette, &format!("{path}?key=breakdown&guard=software")).await;
    let expected = json!({ "total": 3, "concerned": 1, "leaving": 2, "filled": 1 });
    assert_eq!(other, expected);
    let claire = &norelia.client;
    let nothing = format!("{path}?key=nothing");
    assert_eq!(recette.status("GET", &nothing, Value::Null).await, 404);
    assert_eq!(claire.status("GET", &path, Value::Null).await, 404);

    // The same when it is the guard that changes.
    let next = when("extended.category", "network").to_string();
    let next = crate::guards::percent(&next);
    let leaving = format!("/guards/{}/leaving?definition={next}", id(&hardware));
    assert_eq!(get(&recette, &leaving).await, 2);
    assert_eq!(
        get(&recette, "/guards").await[0]["used_by"][0]["labels"]["fr"],
        "Panne"
    );
    let needed = recette
        .send("DELETE", &format!("/guards/{}", id(&hardware)), Value::Null)
        .await;
    assert_eq!(why(&needed), refusal(409, "-", "setting_used"));

    // About its object only, and only for a specialization.
    let update = |guard: &str| json!({ "labels": { "fr": "Panne" }, "guard": guard });
    let answer = recette.send("PUT", ONE, update("prospect")).await;
    assert_eq!(
        (answer.0.as_u16(), &answer.1["error"]["field"]),
        (422, &json!("guard"))
    );
    let mut lines = specialization(OBJECT, "lines", "Lignes", json!("hardware"));
    lines["kind"] = json!("lines");
    let answer = recette.send("POST", TABLES, lines).await;
    assert_eq!(
        why(&answer),
        refusal(422, "guard", "only_for_specialization")
    );
    let saved = recette.ok("PUT", ONE, update("software")).await;
    assert_eq!(saved["guard"], "software");
    close(&recette).await;
    let deals = get(&recette, DEALS).await;
    for deal in deals["items"].as_array().unwrap() {
        let shown = get(&recette, &of(deal)).await;
        assert_eq!(told(&shown).0, shown["extended"]["category"] == "software");
    }
}

#[sqlx::test(migrations = false)]
async fn a_filled_one_can_only_be_archived(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let claire = &norelia.client;
    breakdown(&recette).await;
    apply(&norelia, &copy, &recette, "keep").await;
    let made = add(claire, "Serveur", "hardware", Some("X1")).await;
    open(&recette).await;
    delete(&recette, ONE).await;
    let version = ended_batch(&recette).await;
    let update = update_of(&copy);
    let shown = get(claire, &update).await;
    let asked = used(&shown);
    assert_eq!((asked[0].0.as_str(), asked[0].1), ("Panne", 1));
    let changes = shown["changes"].as_array().unwrap().iter();
    let told_used = changes
        .map(|one| &one["used"])
        .find(|one| !one.is_null())
        .unwrap();
    assert_eq!(
        (&told_used["can_keep"], &told_used["can_erase"]),
        (&json!(true), &json!(false))
    );
    let one = asked[0].2.as_str().unwrap();
    let input = |answer: &str| json!({ "version": version, "choices": { one: answer } });
    let answer = claire.send("POST", &update, input("erase")).await;
    assert_eq!(why(&answer), refusal(409, "-", "used_settings"));
    claire.ok("POST", &update, input("keep")).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    let gone = get(claire, &of(&made)).await;
    assert_eq!(gone["specializations"], json!([]));
    assert_eq!(count(&inside(&pool, "Norélia").await, BREAKDOWN).await, 1);

    // Put back, with what it had.
    open(&recette).await;
    recette
        .ok("POST", &format!("{ONE}/restore"), Value::Null)
        .await;
    apply(&norelia, &copy, &recette, "keep").await;
    assert_eq!(told(&get(claire, &of(&made)).await), (true, &json!("X1")));
    // The follow-up in git has it, as the fields.
    let files = files(&pool, &norelia).await;
    assert!(files.to_string().contains("breakdown"), "{files}");
}

#[sqlx::test(migrations = false)]
async fn an_account_and_a_contact_have_some_too(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    recette
        .ok(
            "PUT",
            &format!("{MODULES}/sales"),
            change("Ventes", &["base"]),
        )
        .await;
    guard(
        &recette,
        "prospect",
        "Prospect",
        "account",
        when("status", "prospect"),
    )
    .await;
    guard(
        &recette,
        "durand",
        "Durand",
        "contact",
        when("last_name", "Durand"),
    )
    .await;
    for (object, guard, table) in [
        ("accounts", "prospect", SCORE),
        ("contacts", "durand", "m_sales.base__contacts__score"),
    ] {
        let input = specialization(object, "score", "Score", json!(guard));
        recette.ok("POST", TABLES, input).await;
        let fields = schema_of(&recette, table).await;
        recette
            .ok("POST", &fields, field("points", "Points", "number"))
            .await;
    }
    close(&recette).await;
    let points = json!({ "score": { "points": 12 } });
    let account = json!({ "name": "Durand", "status": "prospect", "specializations": points });
    let account = recette.ok("POST", "/accounts", account).await;
    let one = format!("/accounts/{}", id(&account));
    let account = get(&recette, &one).await;
    assert_eq!(account["specializations"][0]["extended"]["points"], 12);
    let customer = json!({ "version": 1, "account": {
        "name": "Durand", "status": "customer", "specializations": {} } });
    recette.ok("PUT", &one, customer).await;
    let account = get(&recette, &one).await;
    assert_eq!(account["specializations"][0]["active"], false);
    assert_eq!(account["specializations"][0]["extended"]["points"], 12);
    let refused = json!({ "name": "X", "status": "customer", "specializations": points });
    let answer = recette.send("POST", "/accounts", refused).await;
    let inactive = refusal(409, "specializations.score", "specialization_inactive");
    assert_eq!(why(&answer), inactive);

    let contact = json!({ "contact": { "last_name": "Durand", "specializations": points } });
    let contact = recette.ok("POST", "/contacts", contact).await;
    let contact = get(&recette, &format!("/contacts/{}", id(&contact))).await;
    assert_eq!(contact["specializations"][0]["active"], true);
    assert_eq!(contact["specializations"][0]["extended"]["points"], 12);
}

#[sqlx::test(migrations = false)]
async fn a_rule_refuses_duplicates_there_too(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    breakdown(&recette).await;
    let rule = json!({ "key": "serial", "labels": { "fr": "N° unique" },
                       "fields": ["extended.serial"], "loose": true });
    let path = format!("/schemas/tables/{BREAKDOWN}/duplicate_rules");
    recette.ok("POST", &path, rule).await;
    close(&recette).await;
    add(&recette, "Serveur", "hardware", Some("X1")).await;
    let answer = recette
        .send("POST", DEALS, record("Autre", "hardware", Some("x1")))
        .await;
    assert_eq!(answer.0, 409, "{}", answer.1);
    assert_eq!(get(&recette, DEALS).await["total"], 1);
}

#[sqlx::test(migrations = false)]
async fn only_who_sees_the_records_can_ask(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    breakdown(&recette).await;
    let role = json!({ "name": "Rien", "permissions": ["accounts.read"] });
    let role = recette.ok("POST", "/roles", role).await;
    let bob = join_as(&recette, "bob", &role["id"]).await;
    close(&recette).await;
    let path = format!("/schemas/specializations/{OBJECT}/active");
    let nothing = json!({ "record": {} });
    assert_eq!(bob.status("POST", &path, nothing).await, 403);
}

#[sqlx::test(migrations = false)]
async fn it_has_numbers_of_its_own(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    breakdown(&recette).await;
    let mut code = field("code", "Code", "text");
    code["numbered"] = json!(true);
    let fields = schema_of(&recette, BREAKDOWN).await;
    recette.ok("POST", &fields, code).await;
    close(&recette).await;

    let code = |deal: &Value| deal["specializations"][0]["extended"]["code"].clone();
    let first = add(&recette, "Serveur", "hardware", Some("X1")).await;
    let other = add(&recette, "Devis", "software", None).await;
    let second = add(&recette, "Écran", "hardware", Some("X2")).await;
    assert_eq!(code(&first), "P-00001");
    assert_eq!(code(&other), Value::Null);
    assert_eq!(code(&second), "P-00002");
    // The record is found by it.
    let found = get(&recette, &format!("{DEALS}?search=p-00002")).await;
    assert_eq!(found["total"], 1, "{found}");
    assert_eq!(found["items"][0]["name"], "Écran");
}
