//! A field that the CRM fills in with a number of its own.

use crm_kernel::events::Dispatcher;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{CLOSE, open};
use crate::common::{Client, app, client, db_of, registry};
use crate::imports::{IMPORTS, PRODUCT, PRODUCTS, Shop, column};
use crate::modules::{refusal, why};
use crate::objects::{field, id, schema_of};
use crate::removal::{ended_batch, get};
use crate::updates::{ended, prepared, update_of};

const ACCOUNTS: &str = "accounts";
const COUNTERS: &str = "/schemas/counters";

fn numbered(key: &str, numbering: Value) -> Value {
    let mut field = field(key, key, "text");
    field["numbered"] = json!(true);
    field["numbering"] = numbering;
    field
}

/// What a change gives: the same without what never changes.
fn change(mut field: Value) -> Value {
    field.as_object_mut().unwrap().remove("key");
    field["required"] = json!(false);
    field["position"] = json!(0);
    field
}

struct Company {
    client: Client,
    work: Dispatcher,
    fields: String,
}

impl Company {
    async fn ready(pool: &PgPool) -> Self {
        let registry = registry();
        let db = db_of(pool, &registry).await;
        let client = client(&db, &app(&db), "Tenant").await;
        let fields = schema_of(&client, ACCOUNTS).await;
        Self {
            client,
            work: registry.dispatcher(db),
            fields,
        }
    }

    async fn add(&self, field: Value) -> Value {
        self.client.ok("POST", &self.fields, field).await
    }

    async fn refused(&self, field: Value) -> Value {
        let answer = self.client.send("POST", &self.fields, field).await;
        assert!(!answer.0.is_success(), "{answer:?}");
        let (_, at, reason) = why(&answer);
        json!([at, reason])
    }

    fn of(&self, field: &Value) -> String {
        format!("{}/{}", self.fields, id(field))
    }

    async fn try_account(&self, name: &str, extended: Value) -> (axum::http::StatusCode, Value) {
        let account = json!({ "name": name, "status": "prospect", "extended": extended });
        self.client.send("POST", "/accounts", account).await
    }

    async fn account(&self, name: &str, extended: Value) -> String {
        let made = self.try_account(name, extended).await;
        assert!(made.0.is_success(), "{made:?}");
        format!("/accounts/{}", id(&made.1))
    }

    /// The number of a new account.
    async fn number(&self, name: &str) -> Value {
        let account = self.account(name, json!({})).await;
        self.value(&account, "number").await
    }

    async fn value(&self, account: &str, key: &str) -> Value {
        get(&self.client, account).await["extended"][key].clone()
    }

    async fn write(&self, account: &str, extended: Value) -> (axum::http::StatusCode, Value) {
        let now = get(&self.client, account).await;
        let new = json!({ "name": now["name"], "status": "prospect", "extended": extended });
        let changed = json!({ "version": now["version"], "account": new });
        self.client.send("PUT", account, changed).await
    }

    async fn counter(&self) -> Value {
        get(&self.client, COUNTERS).await[0].clone()
    }

    async fn catch_up(&self) {
        self.work.run_pending().await.unwrap();
    }
}

#[sqlx::test(migrations = false)]
async fn each_new_record_gets_the_next_number(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let number = company.add(numbered("number", Value::Null)).await;
    let usual = json!({
        "counter": "account_number", "digits": 5, "start": 1,
        "rule": "\"C-\" + autonum(\"account_number\")",
    });
    assert_eq!(number["numbering"], usual);
    assert_eq!(company.number("Durand").await, "C-00001");
    let martin = company.account("Martin", json!({})).await;
    assert_eq!(company.value(&martin, "number").await, "C-00002");
    let counter = company.counter().await;
    assert_eq!(
        (&counter["key"], &counter["next"]),
        (&json!("account_number"), &json!(3))
    );

    // Given back, it is accepted. Another one never is.
    let same = company.write(&martin, json!({ "number": "C-00002" })).await;
    assert!(same.0.is_success(), "{same:?}");
    let answer = company.write(&martin, json!({ "number": "C-9" })).await;
    let refused = refusal(409, "extended.number", "number_given");
    assert_eq!(why(&answer), refused);
    // Left out or empty, it stays: a program that knows nothing of it can change the rest.
    for without in [json!({}), json!({ "number": null })] {
        let without = company.write(&martin, without).await;
        assert!(without.0.is_success(), "{without:?}");
        assert_eq!(company.value(&martin, "number").await, "C-00002");
    }

    // Longer than its digits, it goes on.
    let next = format!("{COUNTERS}/{}/next", id(&number));
    company
        .client
        .ok("POST", &next, json!({ "next": 99_999 }))
        .await;
    assert_eq!(company.number("Petit").await, "C-99999");
    assert_eq!(company.number("Grand").await, "C-100000");
    let back = company
        .client
        .send("POST", &next, json!({ "next": 5 }))
        .await;
    assert_eq!(why(&back).1, "next");
}

#[sqlx::test(migrations = false)]
async fn a_rule_says_what_the_number_is(pool: PgPool) {
    let company = Company::ready(&pool).await;
    company.add(field("city", "Ville", "text")).await;
    let rule = "$.city + \"-\" + autonum(\"client\") + \"-\" + autonum(\"client\")";
    let numbering = json!({ "counter": "client", "digits": 3, "start": 4000, "rule": rule });
    let number = company.add(numbered("number", numbering.clone())).await;
    let paris = company.account("Durand", json!({ "city": "P" })).await;
    // Twice the same counter in one rule: one number.
    assert_eq!(company.value(&paris, "number").await, "P-4000-4000");
    // Nothing to write without the city, and nobody is made.
    let empty = company.try_account("Martin", json!({})).await;
    assert_eq!(why(&empty).1, "extended.number");
    assert_eq!(why(&empty).2, "number_rule_failed");
    assert_eq!(get(&company.client, "/accounts").await["total"], 1);

    // The rule changes, and the numbers that were given stay.
    let mut other = numbering.clone();
    other["rule"] = json!("\"F\" + $.year + \"-\" + autonum(\"client\")");
    let changed = change(numbered("number", other));
    company
        .client
        .ok("PUT", &company.of(&number), changed)
        .await;
    assert_eq!(company.value(&paris, "number").await, "P-4000-4000");
    let new = company.number("Petit").await;
    let new = new.as_str().unwrap();
    assert!(new.starts_with("F20") && new.contains("-40"), "{new}");

    // A higher start is where it goes on, and a lower one changes nothing.
    for (start, next) in [(5000, 5000), (10, 5000)] {
        let mut later = numbering.clone();
        later["start"] = json!(start);
        let changed = change(numbered("number", later));
        company
            .client
            .ok("PUT", &company.of(&number), changed)
            .await;
        assert_eq!(company.counter().await["next"], next);
    }
}

#[sqlx::test(migrations = false)]
async fn what_cannot_be_numbered_is_refused(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let of = |rule: &str| numbered("number", json!({ "rule": rule }));
    let unknown = company.refused(of("\"T-\" + autonum(\"nobody\")")).await;
    assert_eq!(unknown, json!(["numbering.rule", "counter_unknown"]));
    let wrong = company.refused(of("\"T-\" + ")).await;
    assert_eq!(wrong, json!(["numbering.rule", "number_rule_wrong"]));
    let mut date = numbered("number", Value::Null);
    date["type"] = json!("date");
    date["format"] = json!("date");
    company.refused(date).await;
    let mut required = numbered("number", Value::Null);
    required["required"] = json!(true);
    company.refused(required).await;
    company.add(numbered("number", Value::Null)).await;
    let other = numbered("other", json!({ "counter": "account_number" }));
    company.refused(other).await;
}

#[sqlx::test(migrations = false)]
async fn a_number_already_taken_is_passed_over(pool: PgPool) {
    let company = Company::ready(&pool).await;
    company.add(numbered("number", Value::Null)).await;
    let brought = json!({ "number": "C-00002" });
    let old = company.account("Ancien", brought.clone()).await;
    assert_eq!(company.value(&old, "number").await, "C-00002");
    assert_eq!(company.number("Un").await, "C-00001");
    assert_eq!(company.number("Deux").await, "C-00003");
    // Given twice, it is refused, and the record that has it is named.
    let again = company.try_account("Encore", brought).await;
    assert_eq!(why(&again).2, "number_taken");
    assert!(again.1.to_string().contains("Ancien"), "{again:?}");
}

#[sqlx::test(migrations = false)]
async fn a_rule_that_repeats_itself_stops(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let rule = json!({ "rule": "\"SAME\"" });
    company.add(numbered("number", rule)).await;
    assert_eq!(company.number("Un").await, "SAME");
    let second = company.try_account("Deux", json!({})).await;
    assert_eq!(why(&second).2, "numbers_taken");
    assert_eq!(get(&company.client, "/accounts").await["total"], 1);
}

#[sqlx::test(migrations = false)]
async fn records_made_at_once_never_have_the_same_number(pool: PgPool) {
    let company = Company::ready(&pool).await;
    company.add(numbered("number", Value::Null)).await;
    let names: Vec<_> = (0..12).map(|at| format!("Compte {at}")).collect();
    let all = names.iter().map(|name| company.number(name));
    let mut all = futures_util::future::join_all(all).await;
    all.sort_by_key(ToString::to_string);
    all.dedup();
    assert_eq!(all.len(), 12);
}

#[sqlx::test(migrations = false)]
async fn those_already_there_are_numbered_in_their_order(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let plain = company.add(field("number", "number", "text")).await;
    let mut there = Vec::new();
    for name in ["Un", "Deux", "Trois"] {
        there.push(company.account(name, json!({})).await);
    }
    let kept = company.account("Repris", json!({ "number": "X1" })).await;
    let url = company.of(&plain);
    let mark = change(numbered("number", Value::Null));
    let asked = company.client.send("PUT", &url, mark.clone()).await;
    assert_eq!(why(&asked).2, "records_numbered");
    assert_eq!(asked.1["error"]["count"], 3, "{asked:?}");
    let mut known = mark;
    known["confirmed"] = json!(true);
    company.client.ok("PUT", &url, known).await;
    // Whoever comes meanwhile does not take theirs.
    assert_eq!(company.number("Nouveau").await, "C-00004");
    company.catch_up().await;
    for (account, number) in there.iter().zip(["C-00001", "C-00002", "C-00003"]) {
        assert_eq!(company.value(account, "number").await, number);
    }
    assert_eq!(company.value(&kept, "number").await, "X1");

    // No longer numbered: they keep theirs, and it is a text again.
    let text = change(field("number", "number", "text"));
    let mut text = text;
    text["numbered"] = json!(false);
    company.client.ok("PUT", &url, text).await;
    assert_eq!(company.value(&there[0], "number").await, "C-00001");
    let typed = company.write(&there[0], json!({ "number": "X1" })).await;
    assert!(typed.0.is_success(), "{typed:?}");
    assert_eq!(get(&company.client, COUNTERS).await, json!([]));
}

#[sqlx::test(migrations = false)]
async fn two_records_with_the_same_value_keep_it_from_being_numbered(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let plain = company.add(field("number", "number", "text")).await;
    for name in ["Un", "Deux"] {
        company.account(name, json!({ "number": "X1" })).await;
    }
    let mut mark = change(numbered("number", Value::Null));
    mark["confirmed"] = json!(true);
    let answer = company.client.send("PUT", &company.of(&plain), mark).await;
    assert_eq!(answer.0, 409, "{answer:?}");
    let told = answer.1.to_string();
    assert!(told.contains("Un") && told.contains("Deux"), "{told}");
}

#[sqlx::test(migrations = false)]
async fn a_rule_is_tried_without_taking_a_number(pool: PgPool) {
    let company = Company::ready(&pool).await;
    company.account("Écran cassé", json!({})).await;
    let number = company.add(numbered("number", Value::Null)).await;
    company.catch_up().await;
    let url = "/schemas/numbers/accounts/try";
    let of = |rule: &str| json!({ "field": id(&number), "numbering": { "counter": "account_number", "rule": rule } });
    for _ in 0..2 {
        let rule = of("\"Z-\" + autonum(\"account_number\")");
        let tried = company.client.ok("POST", url, rule).await;
        assert_eq!(tried["number"], "Z-00002");
        assert_eq!(tried["record"]["name"], "Écran cassé");
        assert_eq!(tried["no_counter"], false);
    }
    let same = company.client.ok("POST", url, of("\"Z\"")).await;
    assert_eq!(same["no_counter"], true);
    assert_eq!(company.number("Deux").await, "C-00002");
}

#[sqlx::test(migrations = false)]
async fn production_numbers_its_own_records(pool: PgPool) {
    let registry = registry();
    let db = db_of(&pool, &registry).await;
    let (norelia, copy) = prepared(&db).await;
    let claire = &norelia.client;
    let account = async |on: &Client, name: &str| {
        let account = json!({ "name": name, "status": "prospect" });
        let made = on.ok("POST", "/accounts", account).await;
        format!("/accounts/{}", id(&made))
    };
    let first = account(claire, "Un").await;
    let second = account(claire, "Deux").await;
    let recette = norelia.within(&copy);
    open(&recette).await;
    let fields = schema_of(&recette, ACCOUNTS).await;
    let input = numbered("number", Value::Null);
    let number = recette.ok("POST", &fields, input).await;
    recette.ok("POST", CLOSE, json!({ "name": "Numéro" })).await;
    // Those of the copy are its own.
    for name in ["A", "B", "C", "D"] {
        account(&recette, name).await;
    }

    let update = update_of(&copy);
    let shown = get(claire, &update).await;
    let changes = shown["changes"].as_array().unwrap();
    let told: Vec<_> = changes
        .iter()
        .filter_map(|one| one["adjusted"]["numbered"].as_i64())
        .collect();
    assert_eq!(told, [2], "{shown}");
    let input = json!({ "version": shown["to"]["number"], "choices": {} });
    claire.ok("POST", &update, input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    let value = async |account: &str| get(claire, account).await["extended"]["number"].clone();
    let third = account(claire, "Trois").await;
    assert_eq!(value(&third).await, "C-00003");
    registry.dispatcher(db).run_pending().await.unwrap();
    assert_eq!(value(&first).await, "C-00001");
    assert_eq!(value(&second).await, "C-00002");
    // Its settings are locked, and its counter still goes further.
    let next = format!("{COUNTERS}/{}/next", id(&number));
    claire.ok("POST", &next, json!({ "next": 40 })).await;
    let fourth = account(claire, "Quatre").await;
    assert_eq!(value(&fourth).await, "C-00040");
}

#[sqlx::test(migrations = false)]
async fn a_file_brings_numbers_and_gets_the_others(pool: PgPool) {
    let shop = Shop::open(&pool).await;
    let claire = &shop.claire;
    let fields = schema_of(claire, "m_shop.product").await;
    claire
        .ok("POST", &fields, numbered("code", Value::Null))
        .await;
    ended_batch(claire).await;
    let import = json!({
        "name": "Codes", "object": PRODUCT, "sheet": null, "on_existing": "update",
        "version": null,
        "columns": [
            column("Nom", "name", json!({})),
            column("Code", "extended.code", json!({})),
        ],
    });
    let import = claire.ok("POST", IMPORTS, import).await;
    let file = "Nom;Code\nChaise;P-00002\nTable;\nLampe;\nBuffet;P-00002\n";
    let trial = shop.send(&import, true, file.into()).await;
    assert_eq!(trial["state"], "done", "{trial}");
    assert_eq!(get(claire, COUNTERS).await[0]["next"], 1);
    let run = shop.send(&import, false, file.into()).await;
    assert_eq!(run["state"], "done", "{run}");
    let refused = shop.refused(&run).await;
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(refused[0].1[0].contains("P-00002"), "{refused:?}");
    for (name, code) in [
        ("Chaise", "P-00002"),
        ("Table", "P-00001"),
        ("Lampe", "P-00003"),
    ] {
        assert_eq!(shop.product(name).await["extended"]["code"], code);
    }
    // It is found by its number.
    let found = get(claire, &format!("{PRODUCTS}?search=P-00003")).await;
    assert_eq!(found["items"][0]["name"], "Lampe", "{found}");
}
