//! A yes or no that a single row of each record has: the billing address of an account.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{norelia, open};
use crate::common::{Client, app, client, db, inside};
use crate::guards::percent;
use crate::modules::{refusal, why};
use crate::objects::{field, id, schema_of};
use crate::removal::{ended_batch, get};
use crate::transactions::{LINES, SALES, Sales, both, order};
use crate::updates::{ended, update_of};
use crate::users::tenant;
use crate::views::program;

const ADDRESSES: &str = "accounts.addresses";

fn yes_or_no(key: &str, name: &str, only: bool, always: bool) -> Value {
    let mut field = field(key, name, "boolean");
    field["only_one"] = json!(only);
    field["always_one"] = json!(always);
    field
}

/// The same without what never changes.
fn update(mut field: Value) -> Value {
    field.as_object_mut().unwrap().remove("key");
    field["required"] = json!(false);
    field["multiple"] = json!(false);
    field["position"] = json!(0);
    field
}

fn address(city: &str, extended: Value) -> Value {
    json!({ "kind": "billing", "line1": "1 rue X", "city": city, "country": "FR",
            "extended": extended })
}

async fn account(client: &Client, name: &str) -> String {
    format!("/accounts/{}", client.create(name, None).await)
}

async fn add(client: &Client, account: &str, city: &str, extended: Value) -> String {
    let path = format!("{account}/addresses");
    let added = client.ok("POST", &path, address(city, extended)).await;
    format!("{path}/{}", id(&added))
}

/// The cities of the addresses that have it.
async fn ticked(client: &Client, account: &str, key: &str) -> Vec<String> {
    let account = get(client, account).await;
    let all = account["addresses"].as_array().unwrap().iter();
    let all = all.filter(|one| one["extended"][key] == true);
    all.map(|one| one["city"].as_str().unwrap().to_owned())
        .collect()
}

fn row(path: &str) -> &str {
    path.rsplit('/').next().unwrap()
}

#[sqlx::test(migrations = false)]
async fn ticking_an_address_unticks_the_other_one(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let fields = schema_of(&client, ADDRESSES).await;
    for (key, name) in [("billing", "Facturation"), ("delivery", "Livraison")] {
        let one = yes_or_no(key, name, true, false);
        client.ok("POST", &fields, one).await;
    }
    let durand = account(&client, "Durand").await;
    let martin = account(&client, "Martin").await;
    let yes = json!({ "billing": true });
    add(&client, &martin, "Brest", yes.clone()).await;
    let both = json!({ "billing": true, "delivery": true });
    let lyon = add(&client, &durand, "Lyon", both).await;
    // None has to have it.
    let paris = add(&client, &durand, "Paris", json!({})).await;
    client.ok("PUT", &paris, address("Paris", yes)).await;
    assert_eq!(ticked(&client, &durand, "billing").await, ["Paris"]);
    // Each field goes its own way, and the other account stays as it was.
    assert_eq!(ticked(&client, &durand, "delivery").await, ["Lyon"]);
    assert_eq!(ticked(&client, &martin, "billing").await, ["Brest"]);

    // Both changes are in the same event.
    let history = get(&client, &format!("{durand}/history")).await;
    let changes = history[0]["changes"].as_array().unwrap().iter();
    let told = changes.map(|change| {
        let (before, after) = (&change["before"], &change["after"]);
        json!([after["city"], before["x_billing"], after["x_billing"]])
    });
    let expected = [json!(["Lyon", true, false]), json!(["Paris", null, true])];
    assert_eq!(told.collect::<Vec<_>>(), expected);

    let unticked = address("Paris", json!({ "billing": false }));
    client.ok("PUT", &paris, unticked).await;
    let nobody = Vec::<String>::new();
    assert_eq!(ticked(&client, &durand, "billing").await, nobody);
    client.ok("DELETE", &lyon, Value::Null).await;
    assert_eq!(ticked(&client, &durand, "delivery").await, nobody);
}

#[sqlx::test(migrations = false)]
async fn one_address_always_has_it(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let fields = schema_of(&ada, ADDRESSES).await;
    let billing = yes_or_no("billing", "Facturation", true, true);
    ada.ok("POST", &fields, billing).await;
    let durand = account(&ada, "Durand").await;
    let path = format!("{durand}/addresses");
    // The answer says it at once.
    let lyon = address("Lyon", json!({}));
    let lyon = ada.ok("POST", &path, lyon).await;
    assert_eq!(lyon["extended"], json!({ "billing": true }));
    let lyon = format!("{path}/{}", id(&lyon));
    let paris = add(&ada, &durand, "Paris", json!({})).await;
    let nice = add(&ada, &durand, "Nice", json!({})).await;
    assert_eq!(ticked(&ada, &durand, "billing").await, ["Lyon"]);

    for off in [json!({}), json!({ "billing": false })] {
        let answer = ada.send("PUT", &lyon, address("Lyon", off)).await;
        assert_eq!(why(&answer), refusal(409, "extended.billing", "always_one"));
    }
    let answer = ada.send("DELETE", &lyon, Value::Null).await;
    let needed = refusal(409, "replacement.billing", "replacement_needed");
    assert_eq!(why(&answer), needed);
    let wrong = refusal(422, "replacement.billing", "unknown_replacement");
    for other in [row(&lyon), "nothing"] {
        let to = format!("{lyon}?replacement.billing={other}");
        assert_eq!(why(&ada.send("DELETE", &to, Value::Null).await), wrong);
    }
    assert_eq!(ticked(&ada, &durand, "billing").await, ["Lyon"]);
    // Another one goes without a word.
    ada.ok("DELETE", &paris, Value::Null).await;
    let brest = add(&ada, &durand, "Brest", json!({})).await;
    let to = format!("{lyon}?replacement.billing={}", row(&nice));
    ada.ok("DELETE", &to, Value::Null).await;
    assert_eq!(ticked(&ada, &durand, "billing").await, ["Nice"]);

    // A program is told what to say.
    let agent = program(&ada, &["accounts.read", "accounts.write"]).await;
    let at = format!("/v1/views/accounts/records/{}", row(&durand));
    let at = format!("{at}/actions/remove_address");
    let doing = json!({ "values": { "line": row(&nice) } });
    let (status, answer) = agent.send("POST", &at, doing).await;
    assert_eq!(status.as_u16(), 422, "{answer}");
    let asked = &answer["error"]["action"]["parameters"][1];
    assert_eq!(asked["name"], "replacement.billing", "{answer}");
    assert_eq!(asked["label"], "« Facturation » passe à");
    assert_eq!(asked["values"][0]["text"], "1 rue X, Brest");
    let doing = json!({ "values": { "line": row(&nice), "replacement.billing": row(&brest) } });
    agent.ok("POST", &at, doing).await;
    assert_eq!(ticked(&ada, &durand, "billing").await, ["Brest"]);
    // Nothing is asked for the last one.
    ada.ok("DELETE", &brest, Value::Null).await;
    assert!(
        get(&ada, &durand).await["addresses"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test(migrations = false)]
async fn several_people_tick_at_the_same_time(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let fields = schema_of(&client, ADDRESSES).await;
    let billing = yes_or_no("billing", "Facturation", true, true);
    client.ok("POST", &fields, billing).await;
    let durand = account(&client, "Durand").await;
    let lyon = add(&client, &durand, "Lyon", json!({})).await;
    let paris = add(&client, &durand, "Paris", json!({})).await;
    let path = format!("{durand}/addresses");
    let yes = json!({ "billing": true });
    for _ in 0..10 {
        let done = tokio::join!(
            client.status("PUT", &lyon, address("Lyon", yes.clone())),
            client.status("PUT", &paris, address("Paris", yes.clone())),
            client.status("POST", &path, address("Brest", yes.clone())),
        );
        assert_eq!(done, (200, 200, 201));
        assert_eq!(ticked(&client, &durand, "billing").await.len(), 1);
    }
    // The database refuses a second one, whoever writes.
    let database = inside(&pool, "Tenant").await;
    let index: String = sqlx::query_scalar(
        "SELECT indexdef FROM pg_indexes WHERE schemaname = 'accounts' AND indexname LIKE 'one\\_%'",
    )
    .fetch_one(&database)
    .await
    .unwrap();
    assert!(index.starts_with("CREATE UNIQUE INDEX"), "{index}");
}

#[sqlx::test(migrations = false)]
async fn a_field_that_exists_gets_the_rule(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let fields = schema_of(&client, ADDRESSES).await;
    let plain = yes_or_no("billing", "Facturation", false, false);
    let made = client.ok("POST", &fields, plain).await;
    let at = format!("{fields}/{}", id(&made));
    let yes = json!({ "billing": true });
    let durand = account(&client, "Durand").await;
    for city in ["Lyon", "Paris"] {
        add(&client, &durand, city, yes.clone()).await;
    }
    let nice = add(&client, &durand, "Nice", json!({})).await;
    let martin = account(&client, "Martin").await;
    add(&client, &martin, "Brest", json!({})).await;
    add(&client, &martin, "Rennes", json!({})).await;

    let only = update(yes_or_no("billing", "Facturation", true, false));
    let answer = client.send("PUT", &at, only.clone()).await;
    assert_eq!(why(&answer), refusal(409, "only_one", "several_ticked"));
    assert_eq!(answer.1["error"]["count"], 1);
    assert_eq!(ticked(&client, &durand, "billing").await, ["Lyon", "Paris"]);
    let mut known = only;
    known["confirmed"] = json!(true);
    client.ok("PUT", &at, known).await;
    // The most recent one keeps it.
    assert_eq!(ticked(&client, &durand, "billing").await, ["Paris"]);
    assert!(ticked(&client, &martin, "billing").await.is_empty());

    let always = update(yes_or_no("billing", "Facturation", true, true));
    client.ok("PUT", &at, always.clone()).await;
    assert_eq!(ticked(&client, &durand, "billing").await, ["Paris"]);
    assert_eq!(ticked(&client, &martin, "billing").await, ["Brest"]);

    // While it is archived, nobody looks after it.
    let archive = format!("{at}/archive");
    client.ok("POST", &archive, Value::Null).await;
    let petit = account(&client, "Petit").await;
    add(&client, &petit, "Metz", json!({})).await;
    client
        .ok("POST", &format!("{at}/restore"), Value::Null)
        .await;
    assert_eq!(ticked(&client, &petit, "billing").await, ["Metz"]);

    // Without the rule, several can have it again.
    let plain = update(yes_or_no("billing", "Facturation", false, false));
    client.ok("PUT", &at, plain).await;
    client.ok("PUT", &nice, address("Nice", yes)).await;
    assert_eq!(ticked(&client, &durand, "billing").await.len(), 2);

    // It is for a yes or no, where a record has several rows.
    let accounts = schema_of(&client, "accounts").await;
    let wrong = yes_or_no("billing", "Facturation", true, false);
    let answer = client.send("POST", &accounts, wrong).await;
    assert_eq!(why(&answer), refusal(422, "only_one", "rule_mismatch"));
    let mut text = field("note", "Note", "text");
    text["only_one"] = json!(true);
    let answer = client.send("POST", &fields, text).await;
    assert_eq!(why(&answer), refusal(422, "only_one", "rule_mismatch"));
    let alone = yes_or_no("other", "Autre", false, true);
    let answer = client.send("POST", &fields, alone).await;
    assert_eq!(why(&answer), refusal(422, "always_one", "rule_mismatch"));
}

#[sqlx::test(migrations = false)]
async fn a_guard_looks_at_the_billing_address(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let fields = schema_of(&client, ADDRESSES).await;
    let billing = yes_or_no("billing", "Facturation", true, false);
    client.ok("POST", &fields, billing).await;
    for (name, billed) in [("Durand", "Lyon"), ("Martin", "Paris")] {
        let account = account(&client, name).await;
        for city in ["Lyon", "Paris"] {
            let extended = json!({ "billing": city == billed });
            add(&client, &account, city, extended).await;
        }
    }
    let definition = json!({ "matching": "all", "conditions": [
        { "type": "related", "relation": "addresses", "quantity": "some", "matching": "all",
          "conditions": [
            { "type": "field", "field": "extended.billing", "is": "is", "value": true },
            { "type": "field", "field": "city", "is": "is", "value": "Lyon" }] }] });
    let definition = percent(&definition.to_string());
    let path = format!("/guards/count?object=account&definition={definition}");
    assert_eq!(get(&client, &path).await["met"], 1);
}

#[sqlx::test(migrations = false)]
async fn a_message_leaves_it_to_the_oldest_row(pool: PgPool) {
    let sales = Sales::ready(&pool).await;
    let fields = schema_of(&sales.recette, LINES).await;
    let main = yes_or_no("main", "Principale", true, true);
    sales.recette.ok("POST", &fields, main).await;
    let mut steps = both();
    steps[1]["missing"] = json!("delete");
    let input = crate::transactions::input(&sales.made, &steps);
    sales.recette.ok("POST", SALES, input).await;
    ended_batch(&sales.recette).await;
    let three = [("Cadre", 1.0), ("Lampe", 2.0), ("Vase", 3.0)];
    sales.done(&order("C-1", &three)).await;
    let first = sales.orders().await.remove(0);
    let main = async || -> Vec<Value> {
        let lines = sales.lines(&first).await.into_iter();
        let lines = lines.filter(|line| line["extended"]["main"] == true);
        lines
            .map(|line| line["extended"]["article"].clone())
            .collect()
    };
    assert_eq!(main().await, ["Cadre"]);
    sales.done(&order("C-1", &three[1..])).await;
    assert_eq!(main().await, ["Lampe"]);
    // The history says so, in the change of the message.
    let history = format!("/records/sales/order/{}/history", id(&first));
    let history = get(&sales.recette, &history).await;
    let changes = history[0]["changes"].as_array().unwrap().iter();
    let mut given = changes.filter(|one| one["action"] == "update");
    assert!(
        given.any(|one| { one["after"]["x_article"] == "Lampe" && one["after"]["x_main"] == true }),
        "{history}"
    );
    sales.done(&order("C-1", &[])).await;
    assert!(main().await.is_empty());
}

#[sqlx::test(migrations = false)]
async fn production_is_told_before(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let fields = schema_of(claire, ADDRESSES).await;
    let plain = yes_or_no("billing", "Facturation", false, false);
    let made = claire.ok("POST", &fields, plain).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    let yes = json!({ "billing": true });
    let durand = account(claire, "Durand").await;
    for city in ["Lyon", "Paris"] {
        add(claire, &durand, city, yes.clone()).await;
    }
    let martin = account(claire, "Martin").await;
    add(claire, &martin, "Brest", json!({})).await;
    add(claire, &martin, "Rennes", json!({})).await;

    open(&recette).await;
    let at = format!("{fields}/{}", id(&made));
    let mut rule = update(yes_or_no("billing", "Facturation", true, true));
    rule["confirmed"] = json!(true);
    recette.ok("PUT", &at, rule).await;
    let delivery = yes_or_no("delivery", "Livraison", true, true);
    recette.ok("POST", &fields, delivery).await;
    let version = ended_batch(&recette).await;
    let shown = get(claire, &update_of(&copy)).await;
    let changes = shown["changes"].as_array().unwrap().iter();
    let told = changes.filter(|one| !one["adjusted"].is_null());
    let mut told: Vec<_> = told
        .map(|one| (one["title"]["fr"].clone(), one["adjusted"].clone()))
        .collect();
    told.sort_by_key(|one| one.0.to_string());
    let count =
        |several: i64, none: i64| json!({ "several": several, "none": none, "numbered": 0 });
    let others = told[0].1["none"].as_i64().unwrap() - 1;
    assert_eq!(told[0], (json!("Facturation"), count(1, 1 + others)));
    assert_eq!(told[1], (json!("Livraison"), count(0, 2 + others)));

    let input = json!({ "version": version, "choices": {} });
    claire.ok("POST", &update_of(&copy), input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    assert_eq!(ticked(claire, &durand, "billing").await, ["Paris"]);
    assert_eq!(ticked(claire, &martin, "billing").await, ["Brest"]);
    assert_eq!(ticked(claire, &durand, "delivery").await, ["Lyon"]);
    // And it goes on there.
    add(claire, &martin, "Nice", yes).await;
    assert_eq!(ticked(claire, &martin, "billing").await, ["Nice"]);
}
