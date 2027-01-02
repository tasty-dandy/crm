//! A field that the CRM works out from the records that lead to its own.

use crm_kernel::events::Dispatcher;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join_as;
use crate::batches::open;
use crate::common::{Client, db_of, inside, registry};
use crate::merging::merge;
use crate::modules::{MODULES, change as renamed, refusal, why};
use crate::objects::{DEALS, close, field, id, ready, schema_of};
use crate::removal::get;

const ACCOUNTS: &str = "accounts";
const ORDERS: &str = "m_sales.deal";
const LINES: &str = "m_sales.deal__lines";

fn gathered(key: &str, kind: &str, from: (&str, &str), what: Value) -> Value {
    let mut piece = json!({ "kind": "related", "from": from.0, "link": from.1 });
    let more = what.as_object().unwrap().clone();
    piece.as_object_mut().unwrap().extend(more);
    let mut field = field(key, key, kind);
    field["formula"] = json!([piece]);
    field
}

const THEIR_ORDERS: (&str, &str) = (ORDERS, "extended.account");

fn of_orders(key: &str, kind: &str, gathering: &str, of: Option<&str>, guard: &Value) -> Value {
    let of = of.map(|of| format!("extended.{of}"));
    let what = json!({ "gathering": gathering, "of": of, "guard": guard });
    gathered(key, kind, THEIR_ORDERS, what)
}

struct Shop {
    client: Client,
    work: Dispatcher,
    accounts: String,
    orders: String,
    /// Key of the guard, and its id.
    done: Value,
    guard: String,
    within: PgPool,
}

impl Shop {
    /// Orders of accounts, with lines whose amounts add up. The settings can still change.
    async fn ready(pool: &PgPool) -> Self {
        let registry = registry();
        let db = db_of(pool, &registry).await;
        let (_, _, client) = ready(&db).await;
        let needs = renamed("Ventes", &["base"]);
        client.ok("PUT", &format!("{MODULES}/sales"), needs).await;
        let orders = schema_of(&client, ORDERS).await;
        let mut account = field("account", "Compte", "link");
        account["target"] = json!(ACCOUNTS);
        for one in [
            account,
            field("done", "Livrée", "boolean"),
            field("day", "Jour", "date"),
        ] {
            client.ok("POST", &orders, one).await;
        }
        let lines = json!({ "object": ORDERS, "key": "lines", "labels": { "fr": "Lignes" } });
        let tables = format!("{MODULES}/sales/linked_tables");
        client.ok("POST", &tables, lines).await;
        let lines = schema_of(&client, LINES).await;
        for key in ["quantity", "price"] {
            client.ok("POST", &lines, field(key, key, "number")).await;
        }
        let mut amount = field("amount", "amount", "number");
        amount["formula"] = json!([
            { "kind": "field", "key": "extended.quantity" },
            { "kind": "sign", "sign": "times" },
            { "kind": "field", "key": "extended.price" },
        ]);
        client.ok("POST", &lines, amount).await;
        let sum = json!({ "gathering": "sum", "of": "extended.amount" });
        let total = gathered("total", "number", (LINES, "record"), sum);
        client.ok("POST", &orders, total).await;
        let met = json!({ "type": "field", "field": "extended.done", "is": "is", "value": true });
        let guard = json!({ "labels": { "fr": "Commande livrée" }, "object": "m_sales:deal",
                            "definition": { "matching": "all", "conditions": [met] } });
        let guard = client.ok("POST", "/guards", guard).await;
        let accounts = schema_of(&client, ACCOUNTS).await;
        let done = guard["key"].clone();
        let revenue = of_orders("revenue", "number", "sum", Some("total"), &done);
        client.ok("POST", &accounts, revenue).await;
        Self {
            client,
            work: registry.dispatcher(db),
            accounts,
            orders,
            done,
            guard: id(&guard).to_owned(),
            within: inside(pool, "Recette").await,
        }
    }

    async fn account(&self, name: &str) -> String {
        let account = json!({ "name": name, "status": "prospect" });
        id(&self.client.ok("POST", "/accounts", account).await).to_owned()
    }

    async fn order(&self, account: &str, done: bool) -> String {
        let extended = json!({ "account": account, "done": done });
        let order = json!({ "name": "Commande", "extended": extended });
        id(&self.client.ok("POST", DEALS, order).await).to_owned()
    }

    async fn line(&self, order: &str, quantity: i64, price: i64) -> String {
        let line = json!({ "extended": { "quantity": quantity, "price": price } });
        let path = format!("/linked/{LINES}/{order}");
        let line = self.client.ok("POST", &path, line).await;
        format!("{path}/{}", id(&line))
    }

    async fn write(&self, order: &str, extended: Value) {
        let path = format!("{DEALS}/{order}");
        let now = get(&self.client, &path).await;
        let record = json!({ "name": now["name"], "extended": extended });
        let new = json!({ "version": now["version"], "record": record });
        self.client.ok("PUT", &path, new).await;
    }

    async fn catch_up(&self) {
        self.work.run_pending().await.unwrap();
    }

    /// Once all is worked out.
    async fn value(&self, account: &str, key: &str) -> Value {
        self.catch_up().await;
        self.now(account, key).await
    }

    async fn now(&self, account: &str, key: &str) -> Value {
        get(&self.client, &format!("/accounts/{account}")).await["extended"][key].clone()
    }

    async fn states(&self, account: &str) -> Vec<Value> {
        let path = format!("/schemas/formulas/records/account/{account}");
        get(&self.client, &path).await.as_array().unwrap().clone()
    }

    async fn names(&self, query: &str) -> Vec<String> {
        let page = get(&self.client, query).await;
        let items = page["items"].as_array().unwrap().iter();
        let names = items.map(|one| one["name"].as_str().unwrap().to_owned());
        names.collect()
    }
}

#[sqlx::test(migrations = false)]
async fn a_line_changes_the_order_then_the_account(pool: PgPool) {
    let shop = Shop::ready(&pool).await;
    close(&shop.client).await;
    let quai = shop.account("Quai").await;
    let order = shop.order(&quai, true).await;
    let line = shop.line(&order, 2, 10).await;
    shop.line(&order, 1, 5).await;
    assert_eq!(shop.value(&quai, "revenue").await, 25.0);
    let more = json!({ "extended": { "quantity": 3, "price": 10 } });
    shop.client.ok("PUT", &line, more).await;
    assert!(shop.states(&quai).await[0]["pending"].as_bool().unwrap());
    assert_eq!(shop.value(&quai, "revenue").await, 35.0);
    let [state] = shop.states(&quai).await.try_into().unwrap();
    assert_eq!(state["pending"], false);
    assert_eq!(state["gathered"]["count"], 1);
    assert_eq!(state["gathered"]["guard"]["fr"], "Commande livrée");
    assert_eq!(state["gathered"]["list"], ORDERS);
    assert_eq!(shop.client.status("DELETE", &line, Value::Null).await, 204);
    assert_eq!(shop.value(&quai, "revenue").await, 5.0);

    // Its history is not filled with that, and the account did not change.
    let path = format!("/accounts/{quai}");
    let history = get(&shop.client, &format!("{path}/history")).await;
    assert_eq!(history.as_array().unwrap().len(), 1, "{history}");
    assert_eq!(get(&shop.client, &path).await["version"], 1);
}

#[sqlx::test(migrations = false)]
async fn whatever_becomes_of_an_order_both_accounts_are_right(pool: PgPool) {
    let shop = Shop::ready(&pool).await;
    close(&shop.client).await;
    let (quai, port) = (shop.account("Quai").await, shop.account("Port").await);
    let order = shop.order(&quai, false).await;
    shop.line(&order, 1, 100).await;
    let both = async || {
        (
            shop.value(&quai, "revenue").await,
            shop.now(&port, "revenue").await,
        )
    };
    let are = |one: i64, other: i64| (json!(one), json!(other));
    assert_eq!(both().await, are(0, 0));
    shop.write(&order, json!({ "account": quai, "done": true }))
        .await;
    assert_eq!(both().await, are(100, 0));
    shop.write(&order, json!({ "account": port, "done": true }))
        .await;
    assert_eq!(both().await, are(0, 100));
    let path = format!("{DEALS}/{order}");
    let archive = format!("{path}/archive");
    shop.client.ok("POST", &archive, Value::Null).await;
    assert_eq!(both().await, are(0, 0));
    let restore = format!("{path}/restore");
    shop.client.ok("POST", &restore, Value::Null).await;
    assert_eq!(both().await, are(0, 100));
    // Cancelled, then without an account.
    shop.write(&order, json!({ "account": port, "done": false }))
        .await;
    assert_eq!(both().await, are(0, 0));
    shop.write(&order, json!({ "done": true })).await;
    assert_eq!(both().await, are(0, 0));
}

#[sqlx::test(migrations = false)]
async fn without_any_order(pool: PgPool) {
    let shop = Shop::ready(&pool).await;
    let all = Value::Null;
    for (key, kind, gathering, of) in [
        ("orders", "number", "count", None),
        ("usual", "number", "average", Some("total")),
        ("largest", "number", "largest", Some("total")),
        ("first", "date", "first", Some("day")),
        ("last", "date", "last", Some("day")),
    ] {
        let field = of_orders(key, kind, gathering, of, &all);
        shop.client.ok("POST", &shop.accounts, field).await;
    }
    close(&shop.client).await;
    let quai = shop.account("Quai").await;
    shop.catch_up().await;
    let extended = get(&shop.client, &format!("/accounts/{quai}")).await["extended"].clone();
    assert_eq!(extended, json!({ "orders": 0, "revenue": 0 }));
    for (day, price) in [("2026-03-01", 10), ("2026-01-15", 30)] {
        let order = shop.order(&quai, false).await;
        shop.line(&order, 1, price).await;
        shop.write(&order, json!({ "account": quai, "day": day }))
            .await;
    }
    shop.catch_up().await;
    let extended = get(&shop.client, &format!("/accounts/{quai}")).await["extended"].clone();
    let expected = json!({ "orders": 2, "revenue": 0, "usual": 20, "largest": 30,
                           "first": "2026-01-15", "last": "2026-03-01" });
    assert_eq!(extended, expected);
}

#[sqlx::test(migrations = false)]
async fn the_same_total_for_everyone_but_only_their_records(pool: PgPool) {
    let shop = Shop::ready(&pool).await;
    let role = json!({ "name": "Seller",
                       "permissions": ["accounts.write", "m_sales:deal.write"],
                       "scopes": { "m_sales:deal.read": "own" } });
    let role = shop.client.ok("POST", "/roles", role).await;
    let lea = join_as(&shop.client, "lea", &role["id"]).await;
    let role = json!({ "name": "Office", "permissions": ["accounts.write"] });
    let role = shop.client.ok("POST", "/roles", role).await;
    let ines = join_as(&shop.client, "ines", &role["id"]).await;
    close(&shop.client).await;
    let quai = shop.account("Quai").await;
    for price in [10, 20] {
        let order = shop.order(&quai, true).await;
        shop.line(&order, 1, price).await;
    }
    shop.order(&quai, false).await;
    let me = get(&lea, "/auth/me").await["user"]["id"].clone();
    let hers = json!({ "name": "La sienne", "assigned_user_id": me,
                       "extended": { "account": quai, "done": true } });
    lea.ok("POST", DEALS, hers).await;
    assert_eq!(shop.value(&quai, "revenue").await, 30.0);
    let path = format!("/accounts/{quai}");
    for client in [&lea, &ines] {
        assert_eq!(get(client, &path).await["extended"]["revenue"], 30.0);
    }
    let path = format!("/schemas/formulas/records/account/{quai}");
    let told = get(&lea, &path).await[0]["gathered"].clone();
    assert_eq!(told["count"], 3);
    let counted_by = told["counted_by"].as_str().unwrap();
    let list = format!("{DEALS}?counted_by={counted_by}");
    assert_eq!(get(&lea, &list).await["total"], 1);
    assert_eq!(get(&shop.client, &list).await["total"], 3);
    let export = format!("/views/m_sales:deal/export?counted_by={counted_by}");
    assert_eq!(shop.client.get(&export).await.0, 200);
    let told = get(&ines, &path).await[0]["gathered"].clone();
    assert_eq!(
        (&told["count"], &told["list"]),
        (&json!(3), &Value::Null),
        "{told}"
    );
}

#[sqlx::test(migrations = false)]
async fn what_it_needs_stays_and_it_never_needs_itself(pool: PgPool) {
    let shop = Shop::ready(&pool).await;
    let client = &shop.client;
    // Through another object, and back.
    let back = json!([{ "kind": "field", "link": "extended.account",
                        "key": "extended.revenue" }]);
    let mut back_field = field("back", "back", "number");
    back_field["formula"] = back.clone();
    client.ok("POST", &shop.orders, back_field).await;
    let round = of_orders("round", "number", "sum", Some("back"), &Value::Null);
    let round = client.ok("POST", &shop.accounts, round).await;
    // « round » reads « back », that reads « revenue », « total », then « amount ».
    let path = format!("{}/{}", shop.accounts, id(&round));
    let mut six = field("six", "six", "number");
    six["formula"] = json!([{ "kind": "field", "key": "extended.round" }]);
    let answer = client.send("POST", &shop.accounts, six).await;
    assert_eq!(why(&answer), refusal(422, "formula", "formula_chain"));
    let all = get(client, "/schemas").await;
    let all = all.as_array().unwrap().iter();
    let mut all = all.flat_map(|one| one["fields"].as_array().unwrap());
    let revenue = all.find(|one| one["key"] == "revenue").unwrap();
    let mut again = of_orders("revenue", "number", "sum", Some("back"), &Value::Null);
    again.as_object_mut().unwrap().remove("key");
    (again["required"], again["position"]) = (json!(false), json!(0));
    let one = format!("{}/{}", shop.accounts, id(revenue));
    let answer = client.send("PUT", &one, again).await;
    assert_eq!(why(&answer), refusal(422, "formula", "formula_loop"));
    assert_eq!(client.status("DELETE", &path, Value::Null).await, 204);

    // What it uses says that it does.
    let guard = format!("/guards/{}", shop.guard);
    let answer = client.send("DELETE", &guard, Value::Null).await;
    assert_eq!(answer.0, 409, "{}", answer.1);
    assert!(answer.1.to_string().contains("revenue"), "{}", answer.1);
    let fields = get(client, "/schemas").await;
    let fields = fields.as_array().unwrap().iter();
    let fields = fields.flat_map(|one| one["fields"].as_array().unwrap());
    let fields: Vec<_> = fields.cloned().collect();
    let of_orders = shop.orders.trim_end_matches("/fields");
    for key in ["account", "total"] {
        let one = fields.iter().find(|one| one["key"] == key).unwrap();
        let path = format!("{of_orders}/fields/{}", id(one));
        let answer = client.send("DELETE", &path, Value::Null).await;
        assert_eq!(answer.0, 409, "{key}: {}", answer.1);
        assert!(answer.1.to_string().contains("revenue"), "{}", answer.1);
    }
    let object = format!("{MODULES}/sales/objects/deal");
    for path in [object.clone(), format!("{MODULES}/sales")] {
        let answer = client.send("DELETE", &path, Value::Null).await;
        assert_eq!(answer.0, 409, "{path}: {}", answer.1);
        assert!(
            answer.1.to_string().contains("revenue"),
            "{path}: {}",
            answer.1
        );
    }
}

#[sqlx::test(migrations = false)]
async fn what_can_be_chosen(pool: PgPool) {
    let shop = Shop::ready(&pool).await;
    let client = &shop.client;
    let mine = json!({ "type": "field", "field": "assigned_user_id", "is": "me" });
    let mine = json!({ "labels": { "fr": "Mienne" }, "object": "m_sales:deal",
                       "definition": { "matching": "all", "conditions": [mine] } });
    let mine = client.ok("POST", "/guards", mine).await;
    let choices = get(client, &format!("/schemas/formulas/{ACCOUNTS}")).await;
    let related = choices["related"].as_array().unwrap();
    let orders = related.iter().find(|one| one["from"] == ORDERS).unwrap();
    assert_eq!(orders["link"], "extended.account");
    assert_eq!(orders["labels"]["fr"], "Opportunités");
    assert_eq!(orders["guards"].as_array().unwrap().len(), 1, "{orders}");
    let keys = orders["fields"].as_array().unwrap().iter();
    let keys: Vec<_> = keys.map(|one| one["key"].as_str().unwrap()).collect();
    assert!(keys.contains(&"extended.total"), "{keys:?}");
    // A contact tells who someone is: nothing of that leaves their record.
    let contacts = related.iter().filter(|one| one["from"] == "contacts");
    for one in contacts {
        assert!(!one["fields"].to_string().contains("first_name"), "{one}");
    }
    for (field, expected) in [
        (
            of_orders("a", "number", "count", None, &mine["key"]),
            (409, "formula[0].guard", "formula_guard_personal"),
        ),
        (
            of_orders("a", "number", "sum", Some("day"), &Value::Null),
            (422, "formula[0].of", "formula_kind"),
        ),
        (
            of_orders("a", "date", "count", None, &Value::Null),
            (422, "formula", "formula_result"),
        ),
        (
            gathered(
                "a",
                "number",
                (LINES, "record"),
                json!({ "gathering": "count" }),
            ),
            (422, "formula[0].from", "unknown_property"),
        ),
    ] {
        let answer = client.send("POST", &shop.accounts, field).await;
        assert_eq!(
            why(&answer),
            refusal(expected.0, expected.1, expected.2),
            "{}",
            answer.1
        );
    }
}

#[sqlx::test(migrations = false)]
async fn a_setting_is_followed_in_the_background(pool: PgPool) {
    let shop = Shop::ready(&pool).await;
    close(&shop.client).await;
    let quai = shop.account("Quai").await;
    for done in [true, false] {
        let order = shop.order(&quai, done).await;
        shop.line(&order, 1, 10).await;
    }
    assert_eq!(shop.value(&quai, "revenue").await, 10.0);
    open(&shop.client).await;
    let all = of_orders("everything", "number", "sum", Some("total"), &Value::Null);
    shop.client.ok("POST", &shop.accounts, all).await;
    let pending = shop.states(&quai).await;
    assert!(
        pending.iter().all(|one| one["pending"] == true),
        "{pending:?}"
    );
    assert_eq!(shop.value(&quai, "everything").await, 20.0);
    // The guard says something else.
    let met = json!({ "type": "field", "field": "extended.done", "is": "is", "value": false });
    let other = json!({ "labels": { "fr": "Commande livrée" },
                        "definition": { "matching": "all", "conditions": [met] } });
    let path = format!("/guards/{}", shop.guard);
    shop.client.ok("PUT", &path, other).await;
    shop.catch_up().await;
    close(&shop.client).await;
    assert_ne!(shop.value(&quai, "revenue").await, 20.0);
    // Nothing was told of it.
    let told: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM kernel.events WHERE actor = 'system:worked_out'
             AND occurred_at > (SELECT max(occurred_at) FROM kernel.events WHERE kind = 'guard.updated')",
    )
    .fetch_one(&shop.within)
    .await
    .unwrap();
    assert_eq!(told, 0);
}

#[sqlx::test(migrations = false)]
async fn the_lists_are_sorted_by_it(pool: PgPool) {
    let shop = Shop::ready(&pool).await;
    close(&shop.client).await;
    for (name, price) in [("Quai", 5), ("Alpine", 50), ("Kyoto", 20)] {
        let account = shop.account(name).await;
        let order = shop.order(&account, true).await;
        shop.line(&order, 1, price).await;
    }
    shop.catch_up().await;
    let largest = "/accounts?sort=extended.revenue&descending=true";
    assert_eq!(shop.names(largest).await, ["Alpine", "Kyoto", "Quai"]);
    let smallest = "/accounts?sort=extended.revenue";
    assert_eq!(shop.names(smallest).await, ["Quai", "Kyoto", "Alpine"]);
    assert_eq!(
        shop.client
            .status("GET", "/accounts?sort=extended.nothing", Value::Null)
            .await,
        404
    );
    let listing = get(&shop.client, "/views/account").await;
    assert!(
        listing["sorts"].to_string().contains("-extended.revenue"),
        "{listing}"
    );
    let orders = format!("{DEALS}?sort=extended.total&descending=true&limit=1");
    let first = get(&shop.client, &orders).await;
    assert_eq!(first["items"][0]["extended"]["total"], 50.0);
    let large = json!({ "type": "field", "field": "extended.revenue", "is": "above", "value": 10 });
    let large = json!({ "labels": { "fr": "Gros" }, "object": "account",
                        "definition": { "matching": "all", "conditions": [large] } });
    open(&shop.client).await;
    let large = shop.client.ok("POST", "/guards", large).await;
    close(&shop.client).await;
    let guarded = format!("/accounts?guard={}", large["key"].as_str().unwrap());
    assert_eq!(shop.names(&guarded).await, ["Alpine", "Kyoto"]);
    assert!(shop.done.is_string());
}

#[sqlx::test(migrations = false)]
async fn its_change_starts_a_workflow_once(pool: PgPool) {
    let shop = Shop::ready(&pool).await;
    let large = json!({ "type": "field", "field": "extended.revenue", "is": "above", "value": 10 });
    let large = json!({ "labels": { "fr": "Gros" }, "object": "account",
                        "definition": { "matching": "all", "conditions": [large] } });
    let large = shop.client.ok("POST", "/guards", large).await;
    let workflow = json!({ "key": "large", "labels": { "fr": "Gros client" },
        "object": "account",
        "definition": {
            "starts": [{ "event": "account.updated", "guard": large["key"],
                         "change": { "field": "extended.revenue" } }],
            "steps": [{ "key": "seen", "labels": { "fr": "Vu" }, "transitions": [] }],
        } });
    shop.client.ok("POST", "/workflows/sales", workflow).await;
    close(&shop.client).await;
    let quai = shop.account("Quai").await;
    let order = shop.order(&quai, true).await;
    shop.line(&order, 1, 5).await;
    shop.catch_up().await;
    let started = async || -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM workflows.instances WHERE record_id = $1::uuid")
            .bind(&quai)
            .fetch_one(&shop.within)
            .await
            .unwrap()
    };
    assert_eq!(started().await, 0);
    shop.line(&order, 1, 20).await;
    shop.catch_up().await;
    assert_eq!(started().await, 1);
    shop.catch_up().await;
    assert_eq!(started().await, 1);
    // It is known where it comes from.
    let origins: Vec<Option<String>> = sqlx::query_scalar(
        "SELECT root_actor FROM kernel.events WHERE actor = 'system:worked_out'",
    )
    .fetch_all(&shop.within)
    .await
    .unwrap();
    assert!(!origins.is_empty() && origins.iter().all(Option::is_some));
}

#[sqlx::test(migrations = false)]
async fn orders_written_at_the_same_time_all_count(pool: PgPool) {
    let shop = Shop::ready(&pool).await;
    close(&shop.client).await;
    let (quai, port) = (shop.account("Quai").await, shop.account("Port").await);
    let write = async |account: &str, price: i64| {
        let order = shop.order(account, true).await;
        shop.line(&order, 1, price).await;
    };
    tokio::join!(
        write(&quai, 1),
        write(&quai, 2),
        write(&port, 4),
        shop.catch_up(),
        write(&quai, 8),
        write(&quai, 16),
        shop.catch_up(),
        write(&quai, 32),
    );
    assert_eq!(shop.value(&quai, "revenue").await, 59);
    assert_eq!(shop.value(&port, "revenue").await, 4);
    // The orders of an account that is merged go to the one that stays.
    let given = json!({ "with": port });
    let (status, body) = merge(&shop.client, "account", &quai, &given).await;
    assert!(status.is_success(), "{body}");
    assert_eq!(shop.value(&quai, "revenue").await, 63);
}

/// A program makes it in the same grid as the screen.
#[sqlx::test(migrations = false)]
async fn a_program_sets_it(pool: PgPool) {
    let shop = Shop::ready(&pool).await;
    let path = format!("/schemas/tables/{ACCOUNTS}/new-field/form");
    let form = get(&shop.client, &path).await;
    let asked = form["parameters"].as_array().unwrap();
    let one = |key: &str| {
        let found = asked.iter().filter(|one| one["key"] == key);
        found.cloned().collect::<Vec<_>>()
    };
    let filled = one("filled_by");
    // A text can have a number of its own, a yes or no comes from no other record.
    let choices = filled.iter().map(|one| one["choices"].as_array().unwrap());
    assert_eq!(choices.map(Vec::len).collect::<Vec<_>>(), [3, 3, 2]);
    let from = one("gathered_from")[0]["choices"].to_string();
    assert!(from.contains("m_sales.deal:extended.account"), "{from}");
    let guards = one("gathered_guard")[0]["choices"].to_string();
    assert!(guards.contains("Commande livrée"), "{guards}");
    let of = one("gathered_of")[1]["choices"].to_string();
    assert!(of.contains("extended.day") && !of.contains("extended.total"));
    let of_lines = format!("/schemas/tables/{LINES}/new-field/form");
    let form = get(&shop.client, &of_lines).await.to_string();
    assert!(!form.contains("gathered_from"));
}
