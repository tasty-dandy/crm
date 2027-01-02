//! What the modules do with the messages received: they write them in their tables, all
//! or nothing.

use crm_kernel::events::Dispatcher;
use crm_scripts::Runner;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{lines, norelia, open};
use crate::common::{Client, db_of, inside, registry};
use crate::copies::{Company, count};
use crate::incoming::{SECRET, Shop, at, event, give, service, with};
use crate::modules::{MODULES, files, hugo, module, refusal, why};
use crate::objects::{add as add_object, field, id, object, schema_of};
use crate::removal::{apply, ended_batch, get};
use crate::scripts::ENDLESS;

const SETTINGS: &str = "/transactions";
pub const SALES: &str = "/transactions/sales";
pub const ORDERS: &str = "/records/sales/order";
pub const ORDER: &str = "m_sales.order";
pub const LINES: &str = "m_sales.order__lines";
pub const CREATED: &str = "commande.creee";

/// The order of the message.
const FIRST: &str = r#"{ "name": "Commande " + $.event.numero, "number": $.event.numero,
  "day": $.event.date, "origin": $.event.origine }"#;
/// Its lines: one for each article. They go to the order of the first step.
const SECOND: &str = r#"[ { "$source": $.event.lignes,
  "article": $.article, "quantity": $.quantite } ]"#;

pub fn step(table: &str, action: &str, key: &[&str], script: &str) -> Value {
    json!({ "table": table, "action": action, "key": key, "script": script })
}

pub fn both() -> Value {
    json!([
        step(ORDER, "upsert", &["number"], FIRST),
        step(LINES, "upsert", &["article"], SECOND)
    ])
}

/// The same, where the lines that a message does not give are deleted.
fn exact() -> Value {
    let mut steps = both();
    steps[1]["missing"] = json!("delete");
    steps
}

pub fn input(service: &Value, steps: &Value) -> Value {
    json!({ "service_id": service["id"], "contract_version": "v1", "method": CREATED,
            "steps": steps })
}

/// A module with orders and their lines, and the shop that sends some. The settings are
/// still being changed.
pub struct Sales {
    pub norelia: Company,
    pub copy: Value,
    pub recette: Client,
    pub work: Dispatcher,
    pub made: Value,
    pub shop: Shop,
}

impl Sales {
    pub async fn ready(pool: &PgPool) -> Self {
        let registry = registry();
        let db = db_of(pool, &registry).await;
        let norelia = norelia(&db).await;
        let copy = norelia.copy(norelia.input("Recette")).await;
        let recette = norelia.within(&copy);
        open(&recette).await;
        let sales = module("sales", "Ventes", &[]);
        recette.ok("POST", MODULES, sales).await;
        let order = object("order", "Commande", "Commandes");
        add_object(&recette, "sales", order).await;
        let fields = schema_of(&recette, ORDER).await;
        let mut origin = field("origin", "Origine", "list");
        origin["new_list"] = json!({ "labels": { "fr": "Origines" }, "tree": false });
        for one in [
            field("number", "Numéro", "text"),
            field("day", "Date", "date"),
            field("note", "Note", "text"),
            origin,
        ] {
            recette.ok("POST", &fields, one).await;
        }
        let lists = recette.ok("GET", "/schemas/lists", Value::Null).await;
        let mut lists = lists.as_array().unwrap().iter();
        let origins = lists.find(|list| list["labels"]["fr"] == "Origines");
        let values = origins.unwrap()["key"].as_str().unwrap();
        let values = format!("/schemas/lists/{values}/values");
        let web = json!({ "key": "web", "labels": { "fr": "Site" }, "parent_id": null });
        recette.ok("POST", &values, web).await;
        let table = json!({ "object": ORDER, "key": "lines", "labels": { "fr": "Lignes" } });
        let path = format!("{MODULES}/sales/linked_tables");
        recette.ok("POST", &path, table).await;
        let fields = schema_of(&recette, LINES).await;
        let mut quantity = field("quantity", "Quantité", "number");
        quantity["minimum"] = json!(1);
        for one in [field("article", "Article", "text"), quantity] {
            recette.ok("POST", &fields, one).await;
        }
        let made = service(&recette, "Boutique en ligne", json!({})).await;
        give(&recette, &made, SECRET).await;
        let shop = Shop::of(&recette, &made, SECRET).await;
        Self {
            norelia,
            copy,
            recette,
            work: registry.dispatcher(db),
            made,
            shop,
        }
    }

    pub async fn saved(&self, steps: &Value) -> Value {
        let input = input(&self.made, steps);
        self.recette.ok("POST", SALES, input).await
    }

    /// The same, with these steps and the settings finished.
    pub async fn working(pool: &PgPool, steps: &Value) -> Self {
        let sales = Self::ready(pool).await;
        sales.saved(steps).await;
        ended_batch(&sales.recette).await;
        sales
    }

    /// Sends an order, has it done, and gives what its message became.
    pub async fn order(&self, body: &Value) -> Value {
        let kept = self.shop.kept(&body.to_string()).await;
        self.work.run_pending().await.unwrap();
        event(&self.recette, &kept).await
    }

    /// The same, that is done.
    pub async fn done(&self, body: &Value) -> Value {
        let shown = self.order(body).await;
        assert_eq!(shown["incoming"]["error"], Value::Null, "{shown}");
        assert_eq!(shown["incoming"]["processed"], true, "{shown}");
        shown
    }

    /// Why an order is in error.
    pub async fn stuck(&self, body: &Value) -> Value {
        let shown = self.order(body).await;
        assert_eq!(shown["incoming"]["processing"], false, "{shown}");
        assert_eq!(shown["incoming"]["processed"], false, "{shown}");
        shown["incoming"]["error"].clone()
    }

    pub async fn orders(&self) -> Vec<Value> {
        let page = get(&self.recette, ORDERS).await;
        page["items"].as_array().unwrap().clone()
    }

    pub async fn lines(&self, order: &Value) -> Vec<Value> {
        let path = format!("/linked/{LINES}/{}", id(order));
        let rows = get(&self.recette, &path).await;
        rows.as_array().unwrap().clone()
    }

    pub async fn inside(&self, pool: &PgPool) -> PgPool {
        inside(pool, self.copy["tenant"].as_str().unwrap_or("Recette")).await
    }
}

pub fn order(number: &str, lines: &[(&str, f64)]) -> Value {
    let lines: Vec<Value> = lines
        .iter()
        .map(|(article, quantity)| json!({ "article": article, "quantite": quantity }))
        .collect();
    json!({ "_type": CREATED, "numero": number, "date": "2026-10-12", "origine": "web",
            "lignes": lines })
}

fn articles(lines: &[Value]) -> Vec<(String, f64)> {
    let mut all: Vec<_> = lines
        .iter()
        .map(|line| {
            let values = &line["extended"];
            let article = values["article"].as_str().unwrap().to_owned();
            (article, values["quantity"].as_f64().unwrap())
        })
        .collect();
    all.sort_by(|one, other| one.0.cmp(&other.0));
    all
}

fn owned(lines: &[(&str, f64)]) -> Vec<(String, f64)> {
    let lines = lines.iter();
    lines
        .map(|(name, count)| ((*name).to_owned(), *count))
        .collect()
}

pub fn failed(step: usize, row: Value, failure: &Value) -> Value {
    let table = if step == 1 { ORDER } else { LINES };
    json!({ "reason": "step", "step": step, "table": table, "row": row, "failure": failure })
}

#[sqlx::test(migrations = false)]
async fn a_message_makes_an_order_and_its_lines(pool: PgPool) {
    let sales = Sales::working(&pool, &both()).await;
    let first = order("C-1042", &[("Tuiles", 12.0), ("Pose", 1.0)]);
    let message = sales.done(&first).await;
    let orders = sales.orders().await;
    assert_eq!(orders.len(), 1, "{orders:?}");
    assert_eq!(orders[0]["name"], "Commande C-1042");
    // The list has its value by its key, as on the screen.
    let expected = json!({ "number": "C-1042", "day": "2026-10-12", "origin": "web" });
    assert_eq!(orders[0]["extended"], expected);
    let lines = sales.lines(&orders[0]).await;
    assert_eq!(articles(&lines), owned(&[("Pose", 1.0), ("Tuiles", 12.0)]));

    // The history tells which service did it, and the events come from the message.
    let one = format!("{ORDERS}/{}", id(&orders[0]));
    let history = get(&sales.recette, &format!("{one}/history")).await;
    let history = history.as_array().unwrap();
    // Made with its lines, in one time.
    assert_eq!(history.len(), 1, "{history:?}");
    for event in history {
        assert_eq!(event["actor"], "sender:boutique-en-ligne", "{event}");
    }
    let of_orders = get(&sales.recette, "/events?object=m_sales:order").await;
    let of_orders = of_orders.as_array().unwrap();
    let made = of_orders
        .iter()
        .find(|one| one["event"] == "m_sales:order.created");
    let made = made.unwrap()["id"].as_str().unwrap();
    let pool = sales.inside(&pool).await;
    let causes: Vec<(Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT cause_id::text, root_id::text FROM kernel.events WHERE uid::text = $1",
    )
    .bind(made)
    .fetch_all(&pool)
    .await
    .unwrap();
    let message = message["id"].as_str().map(ToOwned::to_owned);
    assert_eq!(causes, [(message.clone(), message)]);

    // The same one again makes nothing twice.
    sales.done(&first).await;
    // Nor does one with other lines: the order found gets them.
    let more = order("C-1042", &[("Tuiles", 20.0), ("Transport", 1.0)]);
    sales.done(&more).await;
    let orders = sales.orders().await;
    assert_eq!(orders.len(), 1);
    let expected = owned(&[("Pose", 1.0), ("Transport", 1.0), ("Tuiles", 20.0)]);
    assert_eq!(articles(&sales.lines(&orders[0]).await), expected);
    // What was there before is told beside what is there now.
    let history = get(&sales.recette, &format!("{one}/history")).await;
    let changes = history[0]["changes"].as_array().unwrap();
    let changed = changes.iter().find(|change| change["action"] == "update");
    let changed = changed.unwrap_or_else(|| panic!("{history}"));
    assert_eq!(changed["before"]["x_quantity"], 12.0);
    assert_eq!(changed["after"]["x_quantity"], 20.0);
}

#[sqlx::test(migrations = false)]
async fn a_step_that_fails_undoes_those_before(pool: PgPool) {
    let sales = Sales::working(&pool, &both()).await;
    let error = sales
        .stuck(&order("C-1", &[("Tuiles", 12.0), ("Pose", 0.0)]))
        .await;
    assert_eq!(error["step"], 2, "{error}");
    assert_eq!(error["row"], 2);
    assert_eq!(error["failure"]["why"], "refused");
    assert_eq!(error["failure"]["field"], "quantity");
    assert!(error["failure"]["refusal"]["reason"].is_string(), "{error}");
    assert!(sales.orders().await.is_empty());

    // The list of the values is the one of the screens.
    let mut odd = order("C-2", &[]);
    odd["origine"] = json!("salon");
    let error = sales.stuck(&odd).await;
    assert_eq!((&error["step"], &error["row"]), (&json!(1), &Value::Null));
    assert_eq!(error["failure"]["field"], "origin", "{error}");
    // A key has a value.
    let error = sales.stuck(&order("  ", &[])).await;
    let why = json!({ "why": "key_empty", "field": "number" });
    assert_eq!(error, failed(1, Value::Null, &why));
    // Two lines of a message are never the same one.
    let twice = order("C-3", &[("Tuiles", 1.0), ("Tuiles", 2.0)]);
    let error = sales.stuck(&twice).await;
    let why = json!({ "why": "key_repeated" });
    assert_eq!(error, failed(2, json!(2), &why));
    assert!(sales.orders().await.is_empty());

    // None of them kept the next one from being done, and none is tried again.
    sales.done(&order("C-4", &[("Tuiles", 1.0)])).await;
    assert_eq!(sales.orders().await.len(), 1);
    let pool = sales.inside(&pool).await;
    let waiting: i64 =
        sqlx::query_scalar("SELECT count(*) FROM kernel.incoming WHERE process_at IS NOT NULL")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(waiting, 0);
}

#[sqlx::test(migrations = false)]
async fn a_key_finds_one_record_that_is_not_archived(pool: PgPool) {
    let sales = Sales::working(&pool, &both()).await;
    sales.done(&order("C-1", &[("Tuiles", 1.0)])).await;
    let orders = sales.orders().await;
    let one = format!("{ORDERS}/{}", id(&orders[0]));
    let archive = format!("{one}/archive");
    sales.recette.ok("POST", &archive, Value::Null).await;

    // Never a second one instead of the one put aside.
    let shown = sales.order(&order("C-1", &[("Pose", 1.0)])).await;
    let why = json!({ "why": "archived", "object": "m_sales:order", "id": orders[0]["id"] });
    assert_eq!(shown["incoming"]["error"], failed(1, Value::Null, &why));
    assert_eq!(shown["stuck_on"], "Commande C-1");
    assert!(sales.orders().await.is_empty());
    assert_eq!(sales.lines(&orders[0]).await.len(), 1);

    // Back, it is found again.
    let restore = format!("{one}/restore");
    sales.recette.ok("POST", &restore, Value::Null).await;
    sales.done(&order("C-1", &[("Pose", 1.0)])).await;
    assert_eq!(sales.lines(&orders[0]).await.len(), 2);

    // Someone made another one with the same number: nobody knows which one is meant.
    let twin = json!({ "name": "Doublon", "assigned_user_id": null,
                       "extended": { "number": "C-1" } });
    sales.recette.ok("POST", ORDERS, twin).await;
    let error = sales.stuck(&order("C-1", &[("Transport", 1.0)])).await;
    assert_eq!(error, failed(1, Value::Null, &json!({ "why": "several" })));
    assert_eq!(sales.lines(&orders[0]).await.len(), 2);
}

#[sqlx::test(migrations = false)]
async fn what_a_script_does_not_give_stays_and_null_empties(pool: PgPool) {
    let script = r#"{ "number": $.event.numero, "note": $.event.note }"#;
    let steps = json!([step(ORDER, "modify", &["number"], script)]);
    let sales = Sales::working(&pool, &steps).await;
    let error = sales.stuck(&order("C-1", &[])).await;
    assert_eq!(error, failed(1, Value::Null, &json!({ "why": "missing" })));

    let known = json!({ "name": "Toiture", "assigned_user_id": null,
        "extended": { "number": "C-1", "note": "Fragile", "origin": "web" } });
    let known = sales.recette.ok("POST", ORDERS, known).await;
    let mut urgent = order("C-1", &[]);
    urgent["note"] = json!("Urgent");
    sales.done(&urgent).await;
    let now = sales.orders().await.remove(0);
    assert_eq!((&now["id"], &now["name"]), (&known["id"], &known["name"]));
    let expected = json!({ "number": "C-1", "note": "Urgent", "origin": "web" });
    assert_eq!(now["extended"], expected);
    // What the message does not have is not touched, and nothing is told.
    sales.done(&order("C-1", &[])).await;
    assert_eq!(sales.orders().await, [now]);
    // Null empties.
    urgent["note"] = Value::Null;
    sales.done(&urgent).await;
    let now = sales.orders().await.remove(0);
    assert_eq!(now["extended"], json!({ "number": "C-1", "origin": "web" }));
}

#[sqlx::test(migrations = false)]
async fn a_message_that_lacks_a_field_erases_nothing(pool: PgPool) {
    // In the rows of a list, from a variable, and what is computed.
    let first = r#"{ "client:": $.event.client, "name": "Commande", "number": $.event.numero,
        "note": client:$.nom, "day": $.event.date, "origin": $.event.origine ?? null }"#;
    let steps = json!([
        step(ORDER, "upsert", &["number"], first),
        step(LINES, "upsert", &["article"], SECOND)
    ]);
    let sales = Sales::working(&pool, &steps).await;
    let mut whole = order("C-1", &[("Lampe", 2.0), ("Vase", 3.0)]);
    whole["client"] = json!({ "email": "claire.morvan@example.com", "nom": "Morvan" });
    sales.done(&whole).await;
    let made = sales.orders().await.remove(0);
    let expected = json!({ "number": "C-1", "day": "2026-10-12", "origin": "web",
        "note": "Morvan" });
    assert_eq!(made["extended"], expected);

    let lines = json!([{ "article": "Lampe" }, { "article": "Vase", "quantite": 4 }]);
    let short = json!({ "_type": "commande.creee", "numero": "C-1",
        "client": { "email": "claire.morvan@example.com" }, "lignes": lines });
    sales.done(&short).await;
    let now = sales.orders().await.remove(0);
    let expected = json!({ "number": "C-1", "day": "2026-10-12", "note": "Morvan" });
    assert_eq!(now["extended"], expected);
    let left = articles(&sales.lines(&now).await);
    assert_eq!(left, owned(&[("Lampe", 2.0), ("Vase", 4.0)]));

    // A new one only has what is given.
    let mut other = short.clone();
    other["numero"] = json!("C-2");
    other["lignes"] = json!([]);
    sales.done(&other).await;
    let orders = sales.orders().await;
    let mut all = orders.iter();
    let new = all.find(|one| one["extended"]["number"] == "C-2").unwrap();
    assert_eq!(new["extended"], json!({ "number": "C-2" }));

    // A key that is not there still finds nothing.
    let mut lost = short;
    lost["lignes"] = json!([{ "quantite": 1 }]);
    let error = sales.stuck(&lost).await;
    let why = json!({ "why": "key_empty", "field": "article" });
    assert_eq!(error, failed(2, json!(1), &why));

    // The trial says the same.
    open(&sales.recette).await;
    other["numero"] = json!("C-1");
    other["date"] = Value::Null;
    let input = trial(&sales.made, &steps, &other);
    let tried = sales.recette.ok("POST", TRIAL, input).await;
    let (before, after) = (&tried["rows"][0]["before"], &tried["rows"][0]["after"]);
    assert_eq!(before["day"], "2026-10-12");
    let expected = json!({ "name": "Commande", "number": "C-1", "note": "Morvan" });
    assert_eq!(after, &expected, "{tried}");
}

#[sqlx::test(migrations = false)]
async fn the_next_steps_read_what_those_before_gave(pool: PgPool) {
    let third = r#"{ "number": $.step_1.number,
        "note": $.step_1.id + " " + $.step_2[1].article + " " + $.event._sender }"#;
    let steps = json!([
        step(ORDER, "upsert", &["number"], FIRST),
        step(LINES, "add", &[], SECOND),
        // The record that the first one makes, in the same message.
        step(ORDER, "modify", &["number"], third)
    ]);
    let sales = Sales::working(&pool, &steps).await;
    let body = order("C-1", &[("Tuiles", 1.0), ("Pose", 2.0)]);
    sales.done(&body).await;
    let orders = sales.orders().await;
    assert_eq!(orders.len(), 1);
    let note = format!("{} Pose boutique-en-ligne", id(&orders[0]));
    assert_eq!(orders[0]["extended"]["note"], note);
    // The same once it is there. The lines have no key: they are added each time.
    sales.done(&body).await;
    let orders = sales.orders().await;
    assert_eq!(orders.len(), 1);
    assert_eq!(orders[0]["extended"]["note"], note);
    assert_eq!(sales.lines(&orders[0]).await.len(), 4);
}

#[sqlx::test(migrations = false)]
async fn two_messages_at_once_make_one_record(pool: PgPool) {
    let sales = Sales::working(&pool, &both()).await;
    let other = registry().dispatcher(db_of(&pool, &registry()).await);
    for round in 0..4 {
        for quantity in [1.0, 2.0, 3.0] {
            let body = order(&format!("C-{round}"), &[("Tuiles", quantity)]);
            sales.shop.kept(&body.to_string()).await;
        }
        let (one, two) = tokio::join!(sales.work.run_pending(), other.run_pending());
        one.unwrap();
        two.unwrap();
    }
    sales.work.run_pending().await.unwrap();
    let orders = sales.orders().await;
    assert_eq!(orders.len(), 4, "{orders:?}");
    for order in &orders {
        // The last one that came is the last one done.
        let lines = sales.lines(order).await;
        assert_eq!(articles(&lines), owned(&[("Tuiles", 3.0)]));
    }
}

#[sqlx::test(migrations = false)]
async fn a_message_that_nothing_is_for_stays_in_the_journal(pool: PgPool) {
    let sales = Sales::working(&pool, &both()).await;
    let other = json!({ "_type": "client.modifie", "email": "claire.morvan@example.com" });
    let shown = sales.order(&other).await;
    assert_eq!(shown["incoming"]["error"], Value::Null);
    assert_eq!(shown["incoming"]["processing"], false);
    assert_eq!(shown["incoming"]["processed"], false);
    assert!(sales.orders().await.is_empty());
}

#[sqlx::test(migrations = false)]
async fn nothing_is_done_while_the_settings_change(pool: PgPool) {
    let sales = Sales::ready(&pool).await;
    sales.saved(&both()).await;
    let kept = sales.shop.kept(&order("C-1", &[]).to_string()).await;
    sales.work.run_pending().await.unwrap();
    let shown = event(&sales.recette, &kept).await;
    assert_eq!(shown["incoming"]["processing"], true, "{shown}");
    assert_eq!(shown["incoming"]["error"], Value::Null);
    ended_batch(&sales.recette).await;
    sales.work.run_pending().await.unwrap();
    let shown = event(&sales.recette, &kept).await;
    assert_eq!(shown["incoming"]["processed"], true, "{shown}");
    assert_eq!(sales.orders().await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn a_message_waits_while_the_crm_cannot_run_scripts(pool: PgPool) {
    let sales = Sales::working(&pool, &both()).await;
    let broken = crm_app::registry().unwrap();
    let broken = broken.with_scripts(Runner::new("/nowhere"));
    let failing = broken.dispatcher(db_of(&pool, &broken).await);
    let kept = sales.shop.kept(&order("C-1", &[]).to_string()).await;
    failing.run_pending().await.unwrap();
    let shown = event(&sales.recette, &kept).await;
    assert_eq!(shown["incoming"]["processing"], true, "{shown}");
    assert_eq!(shown["incoming"]["error"], Value::Null);
    assert!(sales.orders().await.is_empty());
    let inside = sales.inside(&pool).await;
    let soon: bool = sqlx::query_scalar(
        "SELECT process_at BETWEEN now() AND now() + interval '1 minute' FROM kernel.incoming",
    )
    .fetch_one(&inside)
    .await
    .unwrap();
    assert!(soon);

    sqlx::query("UPDATE kernel.incoming SET process_at = now()")
        .execute(&inside)
        .await
        .unwrap();
    sales.work.run_pending().await.unwrap();
    let shown = event(&sales.recette, &kept).await;
    assert_eq!(shown["incoming"]["processed"], true, "{shown}");
    assert_eq!(sales.orders().await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn only_what_can_be_done_is_saved(pool: PgPool) {
    let sales = Sales::ready(&pool).await;
    let recette = &sales.recette;
    let refused = async |steps: Value| {
        let answer = recette
            .send("POST", SALES, input(&sales.made, &steps))
            .await;
        assert!(answer.0.is_client_error(), "{}", answer.1);
        answer
    };
    for (steps, field, reason) in [
        (json!([]), "steps", "transaction_without_step"),
        // The module does not say that it needs the accounts and the contacts.
        (
            json!([step("accounts", "upsert", &["name"], "{}")]),
            "steps[0].table",
            "object_out_of_reach",
        ),
        (
            json!([step("m_sales.ghost", "add", &[], "{}")]),
            "steps[0].table",
            "transaction_table",
        ),
        (
            json!([step("m_sales.order; DROP TABLE", "add", &[], "{}")]),
            "steps[0].table",
            "transaction_table",
        ),
        (
            json!([step(LINES, "add", &[], "{}")]),
            "steps[0].table",
            "transaction_parent",
        ),
        (
            json!([step(ORDER, "upsert", &[], "{}")]),
            "steps[0].key",
            "required",
        ),
        (
            json!([step(ORDER, "upsert", &["ghost"], "{}")]),
            "steps[0].key",
            "transaction_key",
        ),
        // Deleting needs to know which one, and gives its record to no row.
        (
            json!([step(ORDER, "delete", &[], "{}")]),
            "steps[0].key",
            "required",
        ),
        (
            json!([
                step(ORDER, "delete", &["number"], "{}"),
                step(LINES, "add", &[], "{}")
            ]),
            "steps[1].table",
            "transaction_parent",
        ),
        // Only the rows of a record can be missing from its message.
        (
            json!([{ "table": ORDER, "action": "upsert", "key": ["number"], "script": FIRST,
                     "missing": "delete" }]),
            "steps[0].missing",
            "transaction_missing",
        ),
        (
            json!([step(ORDER, "add", &[], "  ")]),
            "steps[0].script",
            "required",
        ),
        (
            json!([step(ORDER, "add", &[], r#"{ "name": $.step_1.id }"#)]),
            "steps[0].script",
            "transaction_reads",
        ),
    ] {
        let answer = refused(steps).await;
        assert_eq!(why(&answer), refusal(422, field, reason), "{}", answer.1);
    }
    // A badly written script says where.
    let broken = "{ \"name\": $.event.numero\n  \"number\": 1 }";
    let steps = json!([
        step(ORDER, "upsert", &["number"], FIRST),
        step(LINES, "add", &[], broken)
    ]);
    let answer = refused(steps).await;
    let expected = refusal(422, "steps[1].script", "transaction_script");
    assert_eq!(why(&answer), expected);
    assert_eq!(answer.1["error"]["line"], 2, "{}", answer.1);
    assert!(answer.1["error"]["column"].is_number(), "{}", answer.1);

    let mut ghost = input(&sales.made, &both());
    ghost["method"] = json!("commande.annulee");
    let answer = recette.send("POST", SALES, ghost).await;
    assert_eq!(why(&answer), refusal(422, "method", "transaction_method"));

    // One only for each method, and nobody writes over what they did not read.
    let made = sales.saved(&both()).await;
    assert_eq!(made["service"], "Boutique en ligne");
    assert_eq!(made["exposed"], true);
    let answer = refused(both()).await;
    assert_eq!(why(&answer), refusal(409, "method", "transaction_exists"));
    assert_eq!(answer.1["error"]["module"]["fr"], "Ventes");
    let path = format!("{SALES}/{}", id(&made));
    let one = json!([step(ORDER, "upsert", &["number"], FIRST)]);
    let change = json!({ "version": 1, "steps": one });
    let saved = recette.ok("PUT", &path, change.clone()).await;
    assert_eq!(saved["version"], 2);
    let answer = recette.send("PUT", &path, change).await;
    assert_eq!(why(&answer), refusal(409, "-", "transaction_changed"));
    let all = get(recette, SETTINGS).await;
    assert_eq!(all, json!([saved]));
    recette.ok("DELETE", &path, Value::Null).await;
    assert_eq!(get(recette, SETTINGS).await, json!([]));
}

#[sqlx::test(migrations = false)]
async fn what_a_transaction_uses_is_not_taken_away(pool: PgPool) {
    let sales = Sales::ready(&pool).await;
    let recette = &sales.recette;
    sales.saved(&both()).await;
    let named = "commande.creee · Boutique en ligne";
    let schema = schema_of(recette, ORDER).await;
    let fields = get(recette, "/schemas").await;
    let text = fields.to_string();
    assert!(text.contains("\"number\""), "{text}");
    let schemas = fields.as_array().unwrap().iter();
    let mut all = schemas.flat_map(|one| one["fields"].as_array().unwrap().clone());
    let mut of = |key: &str| all.find(|field| field["key"] == key).unwrap();
    // The key of a step, and what its script gives.
    for key in ["number", "day"] {
        let path = format!("{schema}/{}", id(&of(key)));
        let answer = recette.send("DELETE", &path, Value::Null).await;
        assert_eq!(answer.0, 409, "{}", answer.1);
        assert!(answer.1.to_string().contains(named), "{}", answer.1);
    }
    // Nothing writes in this one.
    let path = format!("{schema}/{}", id(&of("note")));
    recette.ok("DELETE", &path, Value::Null).await;

    // The method, and the service.
    let now = get(recette, &at(&sales.made, "")).await;
    let fewer = with(&now, json!({ "exposed": ["client.modifie"] }));
    let answer = recette.send("PUT", &at(&sales.made, ""), fewer).await;
    assert_eq!(why(&answer), refusal(409, "exposed", "webhook_method_used"));
    assert!(answer.1.to_string().contains(named), "{}", answer.1);
    let path = at(&sales.made, "");
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "webhook_service_used"));
    assert!(answer.1.to_string().contains(named), "{}", answer.1);

    // The module goes with its transactions, and nothing needs the service any more.
    let module = format!("{MODULES}/sales");
    recette.ok("DELETE", &module, Value::Null).await;
    assert_eq!(get(recette, SETTINGS).await, json!([]));
    recette.ok("DELETE", &path, Value::Null).await;
}

#[sqlx::test(migrations = false)]
async fn it_goes_to_production_where_nobody_changes_it(pool: PgPool) {
    let sales = Sales::ready(&pool).await;
    let Sales {
        norelia,
        copy,
        recette,
        ..
    } = &sales;
    let claire = &norelia.client;
    let made = sales.saved(&both()).await;
    let shown = get(recette, "/environments/batch").await;
    let shown = lines(&shown);
    let named = |line: &String| line.contains("Transaction") && line.contains(CREATED);
    assert!(shown.iter().any(named), "{shown:?}");
    apply(norelia, copy, recette, "erase").await;

    // The same one is there, and its file tells it.
    let there = get(claire, SETTINGS).await;
    assert_eq!(there[0]["id"], made["id"]);
    assert_eq!(there[0]["steps"], made["steps"]);
    let files = files(&pool, norelia).await;
    let files = files.as_object().unwrap();
    let told = |(path, file): (&String, &Value)| {
        path.contains("sales") && file.to_string().contains(CREATED)
    };
    assert!(files.iter().any(told), "{:?}", files.keys());

    // Settings are not changed in production.
    let path = format!("{SALES}/{}", id(&made));
    let change = json!({ "version": made["version"], "steps": [] });
    let steps = json!([step(ORDER, "upsert", &["number"], FIRST)]);
    for (method, path, body) in [
        ("POST", SALES, input(&sales.made, &steps)),
        ("PUT", path.as_str(), change),
        ("DELETE", path.as_str(), Value::Null),
    ] {
        let answer = claire.send(method, path, body).await;
        assert_eq!(why(&answer).2, "settings_locked", "{method}: {}", answer.1);
    }
}

#[sqlx::test(migrations = false)]
async fn only_those_who_make_modules_change_it(pool: PgPool) {
    let sales = Sales::ready(&pool).await;
    let recette = &sales.recette;
    let made = sales.saved(&both()).await;
    let (hugo, _) = hugo(recette, json!(["m_sales:order.read"])).await;
    assert_eq!(get(&hugo, SETTINGS).await[0]["id"], made["id"]);
    let path = format!("{SALES}/{}", id(&made));
    let again = json!({ "version": 1, "steps": both() });
    for (method, path, body) in [
        ("POST", SALES, input(&sales.made, &both())),
        ("PUT", path.as_str(), again),
        ("DELETE", path.as_str(), Value::Null),
    ] {
        let answer = hugo.send(method, path, body).await;
        let expected = refusal(403, "-", "missing_permission");
        assert_eq!(why(&answer), expected, "{method}");
    }
}

#[sqlx::test(migrations = false)]
async fn a_module_put_aside_does_nothing(pool: PgPool) {
    let sales = Sales::ready(&pool).await;
    sales.saved(&both()).await;
    let Sales { norelia, copy, .. } = &sales;
    apply(norelia, copy, &sales.recette, "erase").await;
    // Taken away in the copy, it is put aside in the production, where it has records.
    let claire = &norelia.client;
    let order = json!({ "name": "Toiture", "assigned_user_id": null });
    claire.ok("POST", ORDERS, order).await;
    open(&sales.recette).await;
    let path = format!("{MODULES}/sales");
    sales.recette.ok("DELETE", &path, Value::Null).await;
    assert_eq!(get(&sales.recette, SETTINGS).await, json!([]));
    apply(norelia, copy, &sales.recette, "keep").await;
    assert_eq!(get(claire, SETTINGS).await, json!([]));
    let inside = inside(&pool, "Norélia").await;
    assert_eq!(count(&inside, "transactions.transactions").await, 1);
}

#[sqlx::test(migrations = false)]
async fn a_missing_line_is_kept_unless_the_step_deletes_it(pool: PgPool) {
    let sales = Sales::ready(&pool).await;
    let made = sales.saved(&both()).await;
    // What is usual is not said: the steps set before say the same.
    assert_eq!(made["steps"], both());
    ended_batch(&sales.recette).await;
    let three = [("Cadre", 1.0), ("Lampe", 2.0), ("Vase", 3.0)];
    let two = [("Lampe", 5.0), ("Vase", 3.0)];
    sales.done(&order("C-1", &three)).await;
    sales.done(&order("C-2", &three)).await;
    sales.done(&order("C-1", &two)).await;
    let orders = sales.orders().await;
    let of = |number: &str| {
        let mut all = orders.iter();
        let found = all.find(|one| one["extended"]["number"] == number);
        found.unwrap().clone()
    };
    let (first, second) = (of("C-1"), of("C-2"));
    let kept = owned(&[("Cadre", 1.0), ("Lampe", 5.0), ("Vase", 3.0)]);
    assert_eq!(articles(&sales.lines(&first).await), kept);
    assert_eq!(articles(&sales.lines(&second).await), owned(&three));

    open(&sales.recette).await;
    let path = format!("{SALES}/{}", id(&made));
    let change = json!({ "version": 1, "steps": exact() });
    let saved = sales.recette.ok("PUT", &path, change).await;
    assert_eq!(saved["steps"], exact());
    ended_batch(&sales.recette).await;
    sales.done(&order("C-1", &two)).await;
    assert_eq!(articles(&sales.lines(&first).await), owned(&two));
    assert_eq!(articles(&sales.lines(&second).await), owned(&three));
    // Really removed, and the history keeps what it held.
    let history = format!("{ORDERS}/{}/history", id(&first));
    let history = get(&sales.recette, &history).await;
    let changes = history[0]["changes"].as_array().unwrap();
    let mut removed = changes.iter().filter(|one| one["action"] == "delete");
    let removed = removed.next().unwrap_or_else(|| panic!("{history}"));
    assert_eq!(removed["before"]["x_article"], "Cadre", "{history}");
    assert_eq!(history[0]["actor"], "sender:boutique-en-ligne");

    // The same message again changes nothing more.
    sales.done(&order("C-1", &two)).await;
    assert_eq!(articles(&sales.lines(&first).await), owned(&two));

    // Nothing says what the lines are.
    let mut silent = order("C-1", &[]);
    silent.as_object_mut().unwrap().remove("lignes");
    sales.done(&silent).await;
    assert_eq!(articles(&sales.lines(&first).await), owned(&two));
    // An empty list says that there is none.
    sales.done(&order("C-1", &[])).await;
    assert!(sales.lines(&first).await.is_empty());
    assert_eq!(articles(&sales.lines(&second).await), owned(&three));

    // Null, for a list that its contract lets be so, is the same as absent.
    open(&sales.recette).await;
    let mut steps = exact();
    steps[1]["script"] = json!(SECOND.replace("$.event.lignes", "$.event.articles"));
    let change = json!({ "version": 2, "steps": steps });
    sales.recette.ok("PUT", &path, change).await;
    ended_batch(&sales.recette).await;
    silent["numero"] = json!("C-2");
    silent["articles"] = Value::Null;
    sales.done(&silent).await;
    assert_eq!(articles(&sales.lines(&second).await), owned(&three));
}

#[sqlx::test(migrations = false)]
async fn no_line_is_deleted_without_its_record(pool: PgPool) {
    // The record comes from a step that gives none when its number is missing.
    let first = r#"[ { "$source": $.event.commandes, "name": "Commande", "number": $.numero } ]"#;
    let mut steps = exact();
    steps[0]["script"] = json!(first);
    let sales = Sales::working(&pool, &steps).await;
    let body = |orders: Value, lines: &[(&str, f64)]| {
        let mut body = order("-", lines);
        body["commandes"] = orders;
        body
    };
    let one = json!([{ "numero": "C-1" }]);
    sales.done(&body(one.clone(), &[("Lampe", 1.0)])).await;
    let orders = sales.orders().await;
    for lines in [&[][..], &[("Vase", 1.0)]] {
        let error = sales.stuck(&body(json!([]), lines)).await;
        let why = json!({ "why": "no_parent" });
        assert_eq!(error, failed(2, Value::Null, &why));
    }
    let two = json!([{ "numero": "C-1" }, { "numero": "C-2" }]);
    let error = sales.stuck(&body(two, &[])).await;
    let why = json!({ "why": "several_parents" });
    assert_eq!(error, failed(2, Value::Null, &why));
    assert_eq!(sales.orders().await.len(), 1);
    assert_eq!(sales.lines(&orders[0]).await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn a_message_deletes(pool: PgPool) {
    let gone = r#"[ { "$source": $.event.retirees, "article": $.article } ]"#;
    let steps = json!([
        step(ORDER, "upsert", &["number"], FIRST),
        step(LINES, "upsert", &["article"], SECOND),
        step(LINES, "delete", &["article"], gone),
        step(
            ORDER,
            "delete",
            &["number"],
            r#"[ { "$source": $.event.annulees, "number": $.numero } ]"#
        )
    ]);
    let sales = Sales::working(&pool, &steps).await;
    let body = |number: &str, removed: Value, cancelled: Value| {
        let mut body = order(number, &[("Lampe", 1.0), ("Vase", 2.0)]);
        body["retirees"] = removed;
        body["annulees"] = cancelled;
        body
    };
    sales.done(&body("C-1", Value::Null, Value::Null)).await;
    let first = sales.orders().await.remove(0);
    // One that is there, one that is not, and the same twice: no error.
    let removed = json!([{ "article": "Vase" }, { "article": "Cadre" }, { "article": "Vase" }]);
    sales.done(&body("C-1", removed, Value::Null)).await;
    let left = articles(&sales.lines(&first).await);
    assert_eq!(left, owned(&[("Lampe", 1.0)]));

    // An object is archived, as on its screen: it can come back with its lines.
    let cancelled = json!([{ "numero": "C-1" }, { "numero": "C-9" }]);
    sales
        .done(&body("C-2", Value::Null, cancelled.clone()))
        .await;
    let orders = sales.orders().await;
    assert_eq!(orders.len(), 1);
    assert_eq!(orders[0]["extended"]["number"], "C-2");
    let path = format!("{ORDERS}/{}", id(&first));
    let history = get(&sales.recette, &format!("{path}/history")).await;
    let kind = &history[0]["kind"];
    assert_eq!(kind, "m_sales:order.archived", "{history}");
    assert_eq!(history[0]["actor"], "sender:boutique-en-ligne");
    // Already archived: nothing happens, and nothing more is told.
    sales.done(&body("C-2", Value::Null, cancelled)).await;
    let again = get(&sales.recette, &format!("{path}/history")).await;
    assert_eq!(again, history);
    let restore = format!("{path}/restore");
    sales.recette.ok("POST", &restore, Value::Null).await;
    assert_eq!(sales.orders().await.len(), 2);
    assert_eq!(sales.lines(&first).await.len(), 1);

    // Made and archived by one message.
    let cancelled = json!([{ "numero": "C-3" }]);
    sales.done(&body("C-3", Value::Null, cancelled)).await;
    assert_eq!(sales.orders().await.len(), 2);
}

#[sqlx::test(migrations = false)]
async fn the_next_steps_see_what_was_deleted(pool: PgPool) {
    let again = r#"[ { "$source": $.event.encore, "article": $.article, "quantity": 9 } ]"#;
    let mut steps = exact().as_array().unwrap().clone();
    steps.push(step(LINES, "modify", &["article"], again));
    let sales = Sales::working(&pool, &json!(steps)).await;
    let body = |lines: &[(&str, f64)], again: Value| {
        let mut body = order("C-1", lines);
        body["encore"] = again;
        body
    };
    let two = [("Lampe", 1.0), ("Vase", 2.0)];
    sales.done(&body(&two, Value::Null)).await;
    let first = sales.orders().await.remove(0);
    // It was deleted by the step before: it is not there any more. And as this step fails,
    // nothing is deleted.
    let gone = json!([{ "article": "Vase" }]);
    let error = sales.stuck(&body(&[("Lampe", 4.0)], gone)).await;
    assert_eq!(error, failed(3, json!(1), &json!({ "why": "missing" })));
    assert_eq!(articles(&sales.lines(&first).await), owned(&two));
    let lamp = json!([{ "article": "Lampe" }]);
    sales.done(&body(&[("Lampe", 4.0)], lamp)).await;
    let left = articles(&sales.lines(&first).await);
    assert_eq!(left, owned(&[("Lampe", 9.0)]));
}

pub fn trial(service: &Value, steps: &Value, message: &Value) -> Value {
    let mut input = input(service, steps);
    input["message"] = json!(message.to_string());
    input
}

/// All that a tenant has, by table: what is in the others is not for a trial.
async fn everything(pool: &PgPool) -> Vec<(String, Option<String>)> {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT format('%I.%I', schemaname, tablename) FROM pg_tables
         WHERE schemaname NOT IN ('pg_catalog', 'information_schema') ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let mut all = Vec::new();
    for table in tables {
        let sql = format!("SELECT md5(string_agg(t::text, ',' ORDER BY t::text)) FROM {table} t");
        let held = sqlx::query_scalar(sqlx::AssertSqlSafe(sql));
        all.push((table, held.fetch_one(pool).await.unwrap()));
    }
    all
}

fn effects(tried: &Value) -> Vec<(&str, &str)> {
    let rows = tried["rows"]
        .as_array()
        .unwrap_or_else(|| panic!("{tried}"));
    let effect = |row: &Value| row["effect"].as_str().unwrap().to_owned();
    let rows = rows.iter().map(|row| {
        let table = if row["table"] == ORDER {
            "order"
        } else {
            "line"
        };
        let effect = effect(row);
        let known = ["added", "changed", "unchanged", "archived", "removed"];
        (table, *known.iter().find(|one| **one == effect).unwrap())
    });
    rows.collect()
}

pub const TRIAL: &str = "/transactions/sales/trial";

#[sqlx::test(migrations = false)]
async fn a_trial_shows_what_would_be_written_and_keeps_nothing(pool: PgPool) {
    let sales = Sales::working(&pool, &both()).await;
    let recette = &sales.recette;
    let there = order("C-1042", &[("Cadre", 1.0), ("Lampe", 1.0)]);
    sales.done(&there).await;
    sales.done(&order("C-7", &[("Cadre", 1.0)])).await;
    open(recette).await;
    // As a workflow would: whatever happens here would be told to this one.
    let inside = sales.inside(&pool).await;
    sqlx::raw_sql(
        "INSERT INTO kernel.listeners (name, kinds, chosen_by) VALUES
             ('test.one', '{m_sales:order.created,m_sales:order.updated}', NULL)",
    )
    .execute(&inside)
    .await
    .unwrap();
    let before = everything(&inside).await;

    // As they are on the screen: these steps are not the ones that are saved.
    let mut steps = exact();
    let named = FIRST.replace("\"Commande \"", "\"Achat \"");
    steps[0]["script"] = json!(named);
    let message = order("C-1042", &[("Lampe", 2.0), ("Vase", 3.0)]);
    let tried = recette
        .ok("POST", TRIAL, trial(&sales.made, &steps, &message))
        .await;
    assert_eq!(tried["error"], Value::Null, "{tried}");
    let expected = [
        ("order", "changed"),
        ("line", "changed"),
        ("line", "added"),
        ("line", "removed"),
    ];
    assert_eq!(effects(&tried), expected, "{tried}");
    let rows = &tried["rows"];
    assert_eq!(rows[0]["before"]["name"], "Commande C-1042");
    let after = json!({ "name": "Achat C-1042", "number": "C-1042", "day": "2026-10-12",
                        "origin": "web" });
    assert_eq!(rows[0]["after"], after);
    let line = |article: &str, quantity: f64| json!({ "article": article, "quantity": quantity });
    assert_eq!(rows[1]["before"], line("Lampe", 1.0));
    assert_eq!(rows[1]["after"], line("Lampe", 2.0));
    assert_eq!(rows[2]["after"], line("Vase", 3.0));
    assert_eq!(rows[3]["before"], line("Cadre", 1.0));
    assert_eq!(rows[3]["after"], Value::Null);
    assert_eq!((&rows[1]["step"], &tried["more"]), (&json!(2), &json!(0)));

    // What is there already, and what is put aside.
    let mut steps = both().as_array().unwrap().clone();
    let number = r#"{ "number": "C-7" }"#;
    steps.push(step(ORDER, "delete", &["number"], number));
    let tried = recette
        .ok("POST", TRIAL, trial(&sales.made, &json!(steps), &there))
        .await;
    let expected = [
        ("order", "unchanged"),
        ("line", "unchanged"),
        ("line", "unchanged"),
        ("order", "archived"),
    ];
    assert_eq!(effects(&tried), expected, "{tried}");
    assert_eq!(everything(&inside).await, before);

    // The next message finds all as it was.
    // Nothing was changed in this copy either: there is no version to give.
    let closed = recette.ok("POST", crate::batches::CLOSE, json!({ "name": "Essais" }));
    assert_eq!(closed.await["number"], Value::Null);
    sales.done(&message).await;
    let orders = sales.orders().await;
    let mut names: Vec<_> = orders.iter().map(|one| one["name"].clone()).collect();
    names.sort_by_key(ToString::to_string);
    assert_eq!(names, ["Commande C-1042", "Commande C-7"]);
}

#[sqlx::test(migrations = false)]
async fn a_trial_checks_a_message_as_if_it_came(pool: PgPool) {
    let sales = Sales::ready(&pool).await;
    let recette = &sales.recette;
    let expression = "$.reference";
    let now = get(recette, &at(&sales.made, "")).await;
    let change = json!({ "identifiers": { CREATED: {
        "expression": expression, "shorten": true } } });
    let made = recette
        .ok("PUT", &at(&sales.made, ""), with(&now, change))
        .await;
    let inside = sales.inside(&pool).await;
    let before = everything(&inside).await;
    let script = r#"{ "name": $.event._external_id_full, "number": $.event._sender,
        "note": $.event._source }"#;
    let steps = json!([step(ORDER, "upsert", &["number"], script)]);
    let send = async |message: String| {
        let mut input = input(&made, &steps);
        input["message"] = json!(message);
        recette.send("POST", TRIAL, input).await
    };
    let mut good = order("C-1", &[]);
    good["reference"] = json!("Toiture");
    // What a sender writes there is replaced.
    good["_sender"] = json!("me");
    let tried = send(good.to_string()).await.1;
    assert_eq!(tried["error"], Value::Null, "{tried}");
    let after = json!({ "name": "Toiture", "number": "boutique-en-ligne",
                        "note": "boutique-en-ligne/v1/commande.creee" });
    assert_eq!(tried["rows"][0]["after"], after);

    let mut wrong = good.clone();
    wrong["numero"] = Value::Null;
    wrong["lignes"] = json!("aucune");
    let mut unknown = good.clone();
    unknown["_type"] = json!("commande.perdue");
    let mut silent = good.clone();
    silent.as_object_mut().unwrap().remove("_type");
    let mut nobody = good.clone();
    nobody.as_object_mut().unwrap().remove("reference");
    for (message, error) in [
        (
            wrong,
            json!({ "reason": "off_contract", "faults": [
                { "field": "numero", "wrong": "type" }, { "field": "lignes", "wrong": "type" }
            ] }),
        ),
        (
            unknown,
            json!({ "reason": "method_unknown", "method": "commande.perdue" }),
        ),
        (silent, json!({ "reason": "method_missing" })),
        (nobody, json!({ "reason": "identifier_empty" })),
    ] {
        let tried = send(message.to_string()).await;
        let expected = json!({ "error": error, "rows": [], "more": 0,
                                 "warnings": { "told": [], "more": 0 } });
        assert_eq!(tried, (200.try_into().unwrap(), expected));
    }
    let mut other = good.clone();
    other["_type"] = json!("client.modifie");
    let large = " ".repeat(1024 * 1024 + 1);
    for (message, reason) in [
        (other.to_string(), "transaction_message_other"),
        ("{ \"numero\": ".to_owned(), "transaction_message"),
        ("[]".to_owned(), "transaction_message"),
        ("{ \"numero\": 1e999999 }".to_owned(), "transaction_message"),
        (large, "transaction_message_too_large"),
    ] {
        let answer = send(message).await;
        assert_eq!(why(&answer), refusal(422, "message", reason));
    }
    assert_eq!(everything(&inside).await, before);
}

#[sqlx::test(migrations = false)]
async fn a_trial_tells_the_step_that_fails_and_what_was_before(pool: PgPool) {
    let sales = Sales::ready(&pool).await;
    let recette = &sales.recette;
    let inside = sales.inside(&pool).await;
    let before = everything(&inside).await;
    let send = async |steps: &Value, message: &Value| {
        recette
            .ok("POST", TRIAL, trial(&sales.made, steps, message))
            .await
    };
    // Refused by the field, while it is written.
    let bad = order("C-1", &[("Lampe", 1.0), ("Vase", 0.0)]);
    let tried = send(&both(), &bad).await;
    let error = &tried["error"];
    assert_eq!((&error["step"], &error["row"]), (&json!(2), &json!(2)));
    assert_eq!(error["failure"]["field"], "quantity", "{error}");
    assert_eq!(effects(&tried), [("order", "added")]);
    assert_eq!(tried["rows"][0]["after"]["number"], "C-1");

    // Its script does not work with this message, or takes too long.
    let mut steps = both();
    let lines = [("Lampe", 1.0)];
    steps[1]["script"] = json!(r#"{ "article": "a", "quantity": $.event.numero #integer }"#);
    let tried = send(&steps, &order("C-1", &lines)).await;
    let data = failed(2, Value::Null, &json!({ "why": "data" }));
    assert_eq!(tried["error"], data);
    assert_eq!(effects(&tried), [("order", "added")]);
    steps[1]["script"] = json!(ENDLESS);
    let tried = send(&steps, &order("C-1", &lines)).await;
    let heavy = failed(2, Value::Null, &json!({ "why": "too_heavy" }));
    assert_eq!(tried["error"], heavy);
    assert_eq!(effects(&tried), [("order", "added")]);

    // Nothing was before the first one.
    let tried = send(&both(), &order(" ", &[])).await;
    assert_eq!(tried["error"]["step"], 1);
    assert_eq!(tried["rows"], json!([]));
    assert_eq!(everything(&inside).await, before);

    // What cannot be saved cannot be tried either.
    let steps = json!([step(ORDER, "upsert", &[], FIRST)]);
    let input = trial(&sales.made, &steps, &order("C-1", &[]));
    let answer = recette.send("POST", TRIAL, input).await;
    assert_eq!(why(&answer), refusal(422, "steps[0].key", "required"));
    let steps = json!([step(ORDER, "add", &[], "{ \"name\" 1 }")]);
    let input = trial(&sales.made, &steps, &order("C-1", &[]));
    let answer = recette.send("POST", TRIAL, input).await;
    let expected = refusal(422, "steps[0].script", "transaction_script");
    assert_eq!(why(&answer), expected);
}

#[sqlx::test(migrations = false)]
async fn a_trial_is_for_those_who_change_the_module(pool: PgPool) {
    let sales = Sales::working(&pool, &both()).await;
    let recette = &sales.recette;
    let there = order("C-1", &[("Lampe", 1.0), ("Vase", 1.0)]);
    sales.done(&there).await;
    let noted = json!({ "name": "Toiture", "assigned_user_id": null,
        "extended": { "number": "C-2", "note": "Confidentiel" } });
    recette.ok("POST", ORDERS, noted).await;
    let message = order("C-1", &[("Lampe", 2.0)]);
    let steps = exact();
    // The settings are finished: nothing changes, and nothing is tried. Nor in production.
    for client in [recette, &sales.norelia.client] {
        let input = trial(&sales.made, &steps, &message);
        let answer = client.send("POST", TRIAL, input).await;
        assert_eq!(why(&answer).2, "settings_locked", "{}", answer.1);
    }
    open(recette).await;
    let (hugo, role) = hugo(recette, json!(["m_sales:order.read"])).await;
    let input = trial(&sales.made, &steps, &message);
    let answer = hugo.send("POST", TRIAL, input.clone()).await;
    assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));

    // Makes modules, without seeing the orders: only what the message gives is told.
    let path = format!("/roles/{}", id(&role));
    let role = json!({ "name": "Métier",
        "permissions": ["schemas.write", "schemas.create_modules"] });
    recette.ok("PUT", &path, role).await;
    let tried = hugo.ok("POST", TRIAL, input).await;
    assert_eq!(tried["error"], Value::Null, "{tried}");
    let rows = tried["rows"].as_array().unwrap();
    assert!(rows.iter().all(|row| row["hidden"] == true), "{tried}");
    assert!(rows.iter().all(|row| row["before"].is_null()), "{tried}");
    assert_eq!(rows.last().unwrap()["effect"], "removed");
    assert!(!tried.to_string().contains("Vase"), "{tried}");
    let number = r#"{ "number": "C-2", "day": $.event.date }"#;
    let steps = json!([step(ORDER, "modify", &["number"], number)]);
    let tried = hugo
        .ok("POST", TRIAL, trial(&sales.made, &steps, &message))
        .await;
    let after = json!({ "number": "C-2", "day": "2026-10-12" });
    assert_eq!(tried["rows"][0]["after"], after, "{tried}");
}

#[sqlx::test(migrations = false)]
async fn a_trial_does_not_wait_for_long(pool: PgPool) {
    let sales = Sales::ready(&pool).await;
    let inside = sales.inside(&pool).await;
    let mut held = inside.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('transactions:' || $1, 0))")
        .bind(ORDER)
        .execute(&mut *held)
        .await
        .unwrap();
    let input = trial(&sales.made, &both(), &order("C-1", &[]));
    let start = std::time::Instant::now();
    let answer = sales.recette.send("POST", TRIAL, input.clone()).await;
    assert_eq!(answer.0, 503, "{}", answer.1);
    assert!(start.elapsed() < std::time::Duration::from_secs(10));
    held.rollback().await.unwrap();
    // Several at once wait for each other.
    let (one, two) = tokio::join!(
        sales.recette.send("POST", TRIAL, input.clone()),
        sales.recette.send("POST", TRIAL, input)
    );
    for answer in [one, two] {
        assert_eq!(effects(&answer.1), [("order", "added")]);
    }
}

/// What only some lines have is given with the others, under the key of each.
#[sqlx::test(migrations = false)]
async fn a_message_fills_what_only_some_lines_have(pool: PgPool) {
    let sales = Sales::ready(&pool).await;
    let tables = format!("{MODULES}/sales/linked_tables");
    let glass = json!({ "object": ORDER, "host": LINES, "key": "glass", "kind": "specialization",
        "labels": { "fr": "Verre" }, "guard": "lamp" });
    let lamp = crate::specializations::when("extended.article", "Lampe");
    crate::specializations::guard(&sales.recette, "lamp", "Lampe", LINES, lamp).await;
    sales.recette.ok("POST", &tables, glass).await;
    let fields = schema_of(&sales.recette, &format!("{ORDER}__glass")).await;
    let color = field("color", "Couleur", "text");
    sales.recette.ok("POST", &fields, color).await;
    let second = r#"[ { "$source": $.event.lignes, "article": $.article,
        "quantity": $.quantite,
        "specializations": { "glass": { "color": $.couleur } } } ]"#;
    let steps = json!([
        step(ORDER, "upsert", &["number"], FIRST),
        step(LINES, "upsert", &["article"], second)
    ]);
    sales.saved(&steps).await;
    ended_batch(&sales.recette).await;
    let mut body = order("C-1", &[("Lampe", 1.0)]);
    for color in ["Bleu", "Vert"] {
        body["lignes"][0]["couleur"] = json!(color);
        sales.done(&body).await;
        let made = sales.orders().await.remove(0);
        let lines = sales.lines(&made).await;
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["specializations"][0]["extended"]["color"], color);
    }
    let mut vase = order("C-2", &[("Vase", 1.0)]);
    vase["lignes"][0]["couleur"] = json!("Bleu");
    sales.stuck(&vase).await;
    assert_eq!(sales.orders().await.len(), 1);
}
