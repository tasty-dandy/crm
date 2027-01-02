//! A field that the CRM works out from others.

use crm_kernel::events::Dispatcher;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, app, client, db_of, inside, registry};
use crate::modules::{refusal, why};
use crate::objects::{field, id, schema_of};
use crate::removal::get;
use crate::users::tenant;

const ACCOUNTS: &str = "accounts";
const ADDRESSES: &str = "accounts.addresses";

fn own(key: &str) -> Value {
    json!({ "kind": "field", "key": format!("extended.{key}") })
}

fn or_zero(key: &str) -> Value {
    json!({ "kind": "field", "key": format!("extended.{key}"), "empty_is_zero": true })
}

fn through(link: &str, key: &str) -> Value {
    json!({ "kind": "field", "link": link, "key": format!("extended.{key}") })
}

fn sign(sign: &str) -> Value {
    json!({ "kind": "sign", "sign": sign })
}

fn number(value: &str) -> Value {
    json!({ "kind": "number", "value": value })
}

fn calculated(key: &str, kind: &str, formula: Value) -> Value {
    let mut field = field(key, key, kind);
    field["formula"] = formula;
    field
}

/// What a change gives: the same without what never changes.
fn change(mut field: Value) -> Value {
    field.as_object_mut().unwrap().remove("key");
    field["required"] = json!(false);
    field["position"] = json!(0);
    field
}

/// An account with these values instead.
fn changed(now: &Value, extended: Value) -> Value {
    let account = json!({ "name": now["name"], "status": "prospect", "extended": extended });
    json!({ "version": now["version"], "account": account })
}

/// Quantity × price − discount.
fn amount() -> Value {
    json!([
        own("quantity"),
        sign("times"),
        own("price"),
        sign("minus"),
        or_zero("discount")
    ])
}

struct Company {
    client: Client,
    work: Dispatcher,
    fields: String,
    within: PgPool,
}

impl Company {
    /// One whose accounts have a quantity, a price and a discount.
    async fn ready(pool: &PgPool) -> Self {
        let registry = registry();
        let db = db_of(pool, &registry).await;
        let client = client(&db, &app(&db), "Tenant").await;
        let fields = schema_of(&client, ACCOUNTS).await;
        for key in ["quantity", "price", "discount"] {
            client.ok("POST", &fields, field(key, key, "number")).await;
        }
        Self {
            client,
            work: registry.dispatcher(db),
            fields,
            within: inside(pool, "Tenant").await,
        }
    }

    async fn add(&self, field: Value) -> Value {
        self.client.ok("POST", &self.fields, field).await
    }

    async fn refused(&self, field: Value) -> (u16, String, String) {
        let answer = self.client.send("POST", &self.fields, field).await;
        let (status, field, reason) = why(&answer);
        (status, field.to_owned(), reason.to_owned())
    }

    async fn account(&self, name: &str, extended: Value) -> String {
        let account = json!({ "name": name, "status": "prospect", "extended": extended });
        let made = self.client.ok("POST", "/accounts", account).await;
        format!("/accounts/{}", id(&made))
    }

    async fn write(&self, account: &str, extended: Value) {
        let now = get(&self.client, account).await;
        let new = changed(&now, extended);
        self.client.ok("PUT", account, new).await;
    }

    async fn value(&self, account: &str, key: &str) -> Value {
        get(&self.client, account).await["extended"][key].clone()
    }

    async fn catch_up(&self) {
        self.work.run_pending().await.unwrap();
    }
}

fn told(refused: &(u16, String, String)) -> (u16, &str, &str) {
    (refused.0, &refused.1, &refused.2)
}

#[sqlx::test(migrations = false)]
async fn the_result_follows_what_is_typed(pool: PgPool) {
    let company = Company::ready(&pool).await;
    company.add(calculated("amount", "number", amount())).await;
    let some = json!({ "quantity": 3, "price": 0.1, "discount": 0.05 });
    let durand = company.account("Durand", some).await;
    // Exact: 3 × 0.1 is 0.3.
    assert_eq!(company.value(&durand, "amount").await, 0.25);
    company
        .write(&durand, json!({ "quantity": 2, "price": 10 }))
        .await;
    assert_eq!(company.value(&durand, "amount").await, 20.0);
    // Without the price, there is nothing to tell.
    company.write(&durand, json!({ "quantity": 2 })).await;
    assert_eq!(company.value(&durand, "amount").await, Value::Null);

    // Nobody types it, and what was read can be given back.
    let typed = changed(&get(&company.client, &durand).await, json!({ "amount": 5 }));
    let answer = company.client.send("PUT", &durand, typed).await;
    assert_eq!(why(&answer), refusal(422, "extended.amount", "calculated"));
    company
        .write(&durand, json!({ "quantity": 2, "price": 10 }))
        .await;
    let same = json!({ "quantity": 3, "price": 10, "amount": 20.0 });
    company.write(&durand, same).await;
    assert_eq!(company.value(&durand, "amount").await, 30.0);
}

#[sqlx::test(migrations = false)]
async fn a_division_by_zero_is_empty(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let unit = json!([own("price"), sign("divided"), own("quantity")]);
    company.add(calculated("unit", "number", unit)).await;
    let none = json!({ "quantity": 0, "price": 10 });
    let durand = company.account("Durand", none).await;
    assert_eq!(company.value(&durand, "unit").await, Value::Null);
    company
        .write(&durand, json!({ "quantity": 4, "price": 10 }))
        .await;
    assert_eq!(company.value(&durand, "unit").await, 2.5);
}

#[sqlx::test(migrations = false)]
async fn what_does_not_hold_is_refused(pool: PgPool) {
    let company = Company::ready(&pool).await;
    company.add(field("note", "Note", "text")).await;
    for (kind, formula, expected) in [
        (
            "number",
            json!([own("note"), sign("plus"), number("1")]),
            (422, "formula[1]", "formula_not_numbers"),
        ),
        (
            "number",
            json!([own("nothing")]),
            (422, "formula[0]", "unknown_property"),
        ),
        (
            "number",
            json!([own("price"), own("price")]),
            (422, "formula[1]", "formula_sign_missing"),
        ),
        ("text", amount(), (422, "formula", "formula_result")),
    ] {
        let refused = company.refused(calculated("total", kind, formula)).await;
        assert_eq!(told(&refused), expected);
    }
    let mut required = calculated("total", "number", amount());
    required["required"] = json!(true);
    let refused = company.refused(required).await;
    assert_eq!(told(&refused), (422, "required", "not_with_formula"));
}

#[sqlx::test(migrations = false)]
async fn one_reads_another_but_never_itself(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let first = company.add(calculated("amount", "number", amount())).await;
    let tax = json!([own("amount"), sign("times"), number("0.2")]);
    company.add(calculated("tax", "number", tax)).await;
    let some = json!({ "quantity": 2, "price": 10 });
    let durand = company.account("Durand", some).await;
    assert_eq!(company.value(&durand, "tax").await, 4.0);
    let round = json!([own("tax"), sign("plus"), own("price")]);
    let path = format!("{}/{}", company.fields, id(&first));
    let round = change(calculated("amount", "number", round));
    let answer = company.client.send("PUT", &path, round).await;
    assert_eq!(why(&answer), refusal(422, "formula", "formula_loop"));
    let path: Vec<_> = answer.1["error"]["path"].as_array().unwrap().clone();
    assert_eq!(path.len(), 3, "{path:?}");
    assert_eq!(path[0], path[2]);
}

#[sqlx::test(migrations = false)]
async fn what_is_there_is_worked_out_again(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let some = json!({ "quantity": 2, "price": 10 });
    let durand = company.account("Durand", some).await;
    let added = company.add(calculated("amount", "number", amount())).await;
    company.catch_up().await;
    assert_eq!(company.value(&durand, "amount").await, 20.0);
    let version = get(&company.client, &durand).await["version"].clone();
    let double = json!([
        own("quantity"),
        sign("times"),
        own("price"),
        sign("times"),
        number("2")
    ]);
    let path = format!("{}/{}", company.fields, id(&added));
    let double = change(calculated("amount", "number", double));
    company.client.ok("PUT", &path, double).await;
    company.catch_up().await;
    let now = get(&company.client, &durand).await;
    assert_eq!(now["extended"]["amount"], 40.0);
    // Nobody changed the record.
    assert_eq!(now["version"], version);
    let history = get(&company.client, &format!("{durand}/history")).await;
    assert_eq!(history.as_array().unwrap().len(), 1, "{history}");

    // By hand again, it keeps its value.
    let by_hand = change(calculated("amount", "number", json!([])));
    company.client.ok("PUT", &path, by_hand).await;
    company.catch_up().await;
    assert_eq!(company.value(&durand, "amount").await, 40.0);
    company.write(&durand, json!({ "amount": 7 })).await;
    // Worked out once more, what was typed is only replaced by someone who knows it.
    let mut again = change(calculated("amount", "number", amount()));
    let answer = company.client.send("PUT", &path, again.clone()).await;
    assert_eq!(why(&answer), refusal(409, "formula", "values_replaced"));
    assert_eq!(answer.1["error"]["count"], 1);
    again["confirmed"] = json!(true);
    company.client.ok("PUT", &path, again).await;
    company.catch_up().await;
    assert_eq!(company.value(&durand, "amount").await, Value::Null);
}

#[sqlx::test(migrations = false)]
async fn it_follows_the_record_it_reads(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let mut supplier = field("supplier", "Supplier", "link");
    supplier["target"] = json!(ACCOUNTS);
    company.add(supplier).await;
    let cost = json!([
        own("quantity"),
        sign("times"),
        through("extended.supplier", "price")
    ]);
    company.add(calculated("cost", "number", cost)).await;
    let martin = company.account("Martin", json!({ "price": 5 })).await;
    let of = martin.rsplit('/').next().unwrap();
    let some = json!({ "quantity": 2, "supplier": of });
    let durand = company.account("Durand", some).await;
    assert_eq!(company.value(&durand, "cost").await, 10.0);
    company.write(&martin, json!({ "price": 6 })).await;
    company.catch_up().await;
    assert_eq!(company.value(&durand, "cost").await, 12.0);
    // The lines of a record read it too.
    let lines = schema_of(&company.client, ADDRESSES).await;
    company
        .client
        .ok("POST", &lines, field("rate", "Rate", "number"))
        .await;
    let fee = json!([own("rate"), sign("times"), through("record", "price")]);
    company
        .client
        .ok("POST", &lines, calculated("fee", "number", fee))
        .await;
    let address = json!({ "kind": "billing", "line1": "1 rue X", "city": "Lyon",
                          "country": "FR", "extended": { "rate": 2 } });
    company
        .client
        .ok("POST", &format!("{martin}/addresses"), address)
        .await;
    let fee =
        async || get(&company.client, &martin).await["addresses"][0]["extended"]["fee"].clone();
    assert_eq!(fee().await, 12.0);
    company.write(&martin, json!({ "price": 7 })).await;
    company.catch_up().await;
    assert_eq!(fee().await, 14.0);
}

#[sqlx::test(migrations = false)]
async fn a_field_that_is_read_stays(pool: PgPool) {
    let company = Company::ready(&pool).await;
    company.add(calculated("amount", "number", amount())).await;
    let all = get(&company.client, "/schemas").await;
    let all = all.as_array().unwrap().iter();
    let mut all = all.flat_map(|one| one["fields"].as_array().unwrap());
    let price = all.find(|one| one["key"] == "price").unwrap();
    let path = format!("{}/{}", company.fields, id(price));
    let answer = company.client.send("DELETE", &path, Value::Null).await;
    assert_eq!(answer.0, 409, "{}", answer.1);
    assert!(answer.1.to_string().contains("amount"), "{}", answer.1);
    // Nor does it become something else.
    let mut text = change(field("price", "price", "text"));
    text["position"] = json!(1);
    let answer = company.client.send("PUT", &path, text).await;
    assert_eq!(answer.0, 409, "{}", answer.1);
}

/// Whether an import can fill it in.
fn offers(all: &Value, name: &str) -> bool {
    let field = format!("\"field\":\"extended.{name}\"");
    all.to_string().contains(&field)
}

#[sqlx::test(migrations = false)]
async fn it_tells_records_apart_but_is_never_offered_to_fill_in(pool: PgPool) {
    let company = Company::ready(&pool).await;
    company.add(calculated("amount", "number", amount())).await;
    let client = &company.client;
    for (name, quantity) in [("Durand", 3), ("Martin", 1), ("Petit", 2)] {
        let some = json!({ "quantity": quantity, "price": 10 });
        company.account(name, some).await;
    }
    let all = get(client, "/imports/objects").await;
    assert!(offers(&all, "price"), "{all}");
    assert!(!offers(&all, "amount"), "{all}");
    for (key, status) in [("price", 201), ("amount", 422)] {
        let mut preset = crate::presets::preset(ACCOUNTS, key, json!({}));
        preset["extended"] = json!({ key: { "mode": "constant", "value": 5 } });
        assert_eq!(client.status("POST", "/presets", preset).await, status);
    }

    // Two records of the same amount are the same one, for a rule that says so.
    let rule = json!({ "key": "amount", "labels": { "fr": "Montant" },
                       "fields": ["extended.amount"], "loose": false });
    let rules = "/schemas/tables/accounts/duplicate_rules";
    client.ok("POST", rules, rule).await;
    let same = json!({ "name": "Autre", "status": "prospect",
                       "extended": { "quantity": 6, "price": 5 } });
    let answer = client.send("POST", "/accounts", same).await;
    assert_eq!(why(&answer), refusal(409, "extended.amount", "duplicate"));
}

#[sqlx::test(migrations = false)]
async fn one_about_a_specialization_that_someone_may_not_see(pool: PgPool) {
    let db = crate::common::db(&pool).await;
    let (_, _, admin) = crate::objects::ready(&db).await;
    crate::own_rights::conditions(&admin, true).await;
    let fields = schema_of(&admin, crate::own_rights::TERMS).await;
    let double = json!([own("discount"), sign("times"), number("2")]);
    admin
        .ok("POST", &fields, calculated("double", "number", double))
        .await;
    let role = json!({ "name": "Seller", "permissions": ["accounts.write"] });
    let role = admin.ok("POST", "/roles", role).await;
    let seller = crate::backups::join_as(&admin, "seller", &role["id"]).await;
    crate::objects::close(&admin).await;
    let account = json!({ "name": "Durand", "status": "prospect",
                          "specializations": { "terms": { "discount": 4 } } });
    let made = admin.ok("POST", "/accounts", account).await;
    let seen = get(&admin, &format!("/accounts/{}", id(&made))).await;
    assert_eq!(seen["specializations"][0]["extended"]["double"], 8.0);
    let path = format!("/schemas/formulas/{}/results", crate::own_rights::TERMS);
    let typed = json!({ "values": { "extended.discount": 5 } });
    let answer = admin.ok("POST", &path, typed.clone()).await;
    assert_eq!(answer["extended"], json!({ "double": 10 }));
    assert_eq!(seller.status("POST", &path, typed).await, 404);
}

#[sqlx::test(migrations = false)]
async fn it_changes_with_the_day(pool: PgPool) {
    let company = Company::ready(&pool).await;
    company.add(field("due", "Due", "date")).await;
    let left = json!([{ "kind": "function", "name": "days_between",
                        "of": [[{ "kind": "today" }], [own("due")]] }]);
    company.add(calculated("left", "number", left)).await;
    let tomorrow: String = sqlx::query_scalar("SELECT (now()::date + 10)::text")
        .fetch_one(&company.within)
        .await
        .unwrap();
    let durand = company.account("Durand", json!({ "due": tomorrow })).await;
    let now = company.value(&durand, "left").await;
    assert!(now == 10.0 || now == 9.0, "{now}");
    company.catch_up().await;
    // As if the last time was the day before.
    for change in [
        "SELECT set_config('app.actor', 'migration', true)",
        "UPDATE schemas.calculation SET day = day - 1",
        "UPDATE schemas.computed SET signature = ''",
    ] {
        sqlx::query(change).execute(&company.within).await.unwrap();
    }
    company.catch_up().await;
    assert_eq!(company.value(&durand, "left").await, now);
}

#[sqlx::test(migrations = false)]
async fn a_formula_is_tried_before_it_is_saved(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let some = json!({ "quantity": 2, "price": 10, "discount": 1 });
    company.account("Durand", some).await;
    company.account("Martin", json!({ "quantity": 2 })).await;
    let path = format!("/schemas/formulas/{ACCOUNTS}");
    let choices = get(&company.client, &path).await;
    let keys = choices["fields"].as_array().unwrap().iter();
    let keys: Vec<_> = keys.map(|one| one["key"].as_str().unwrap()).collect();
    assert!(
        keys.contains(&"name") && keys.contains(&"extended.price"),
        "{keys:?}"
    );
    let trial = json!({ "type": "number", "formula": amount() });
    let tried = company
        .client
        .ok("POST", &format!("{path}/try"), trial)
        .await;
    let [durand, martin] = tried["records"].as_array().unwrap().as_slice() else {
        panic!("{tried}");
    };
    assert_eq!(durand["name"], "Durand");
    assert_eq!(durand["result"], json!({ "state": "shown", "value": 19 }));
    assert_eq!(martin["result"]["value"], Value::Null);
    assert_eq!(martin["missing"], json!([1]));
    assert_eq!(tried["reads"][1]["key"], "extended.price");

    // And while someone types.
    company.add(calculated("amount", "number", amount())).await;
    let typed = json!({ "values": { "extended.quantity": 4, "extended.price": 2.5, "name": "X" } });
    let results = company
        .client
        .ok("POST", &format!("{path}/results"), typed)
        .await;
    assert_eq!(results["extended"], json!({ "amount": 10 }));
}

#[sqlx::test(migrations = false)]
async fn what_someone_cannot_see_is_not_told(pool: PgPool) {
    let registry = registry();
    let db = db_of(&pool, &registry).await;
    let (_, ada) = tenant(&db, &app(&db), "Tenant", "ada@example.com").await;
    let fields = schema_of(&ada, ACCOUNTS).await;
    let mut secret = field("secret", "Secret", "text");
    secret["masked"] = json!(true);
    ada.ok("POST", &fields, secret).await;
    let account = json!({ "name": "Durand", "status": "prospect",
                          "extended": { "secret": "FR7612345" } });
    ada.ok("POST", "/accounts", account).await;
    let path = format!("/schemas/formulas/{ACCOUNTS}/try");
    let trial = json!({ "type": "text", "formula": [own("secret")] });
    let tried = ada.ok("POST", &path, trial).await;
    assert!(!tried.to_string().contains("12345"), "{tried}");
    assert_eq!(tried["records"][0]["result"], json!({ "state": "masked" }));
    assert_eq!(tried["masked"].as_array().unwrap().len(), 1);
}

fn guard(name: &str, condition: Value) -> Value {
    json!({ "labels": { "fr": name }, "object": "account",
            "definition": { "matching": "all", "conditions": [condition] } })
}

#[sqlx::test(migrations = false)]
async fn a_guard_chooses_between_two_results(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let large = |least: u32| {
        let field = json!({ "type": "field", "field": "extended.quantity", "is": "above",
                            "value": least });
        guard("Large", field)
    };
    let client = &company.client;
    let made = client.ok("POST", "/guards", large(10)).await;
    let key = made["key"].as_str().unwrap();
    let chosen = |guard: &str| {
        json!([{ "kind": "if", "when": { "kind": "guard", "guard": guard },
                 "then": [number("1")], "otherwise": [number("2")] }])
    };
    company.add(calculated("rank", "number", chosen(key))).await;
    let some = company.account("Durand", json!({ "quantity": 5 })).await;
    let many = company.account("Martin", json!({ "quantity": 12 })).await;
    assert_eq!(company.value(&some, "rank").await, 2.0);
    assert_eq!(company.value(&many, "rank").await, 1.0);
    let path = format!("/guards/{}", id(&made));
    let mut less = large(3);
    less.as_object_mut().unwrap().remove("object");
    client.ok("PUT", &path, less).await;
    company.catch_up().await;
    assert_eq!(company.value(&some, "rank").await, 1.0);
    let answer = client.send("DELETE", &path, Value::Null).await;
    assert_eq!(answer.0, 409, "{}", answer.1);

    // One about whoever looks cannot say the same to everyone.
    let mine = json!({ "type": "field", "field": "assigned_user_id", "is": "me" });
    let mine = client.ok("POST", "/guards", guard("Mine", mine)).await;
    let key = mine["key"].as_str().unwrap();
    let refused = company
        .refused(calculated("own", "number", chosen(key)))
        .await;
    assert_eq!(
        told(&refused),
        (409, "formula.guard", "formula_guard_personal")
    );
    let choices = get(client, &format!("/schemas/formulas/{ACCOUNTS}")).await;
    assert_eq!(choices["guards"].as_array().unwrap().len(), 1, "{choices}");
}
