//! A message in error keeps those that came after it about the same record, until someone
//! has it done or gives it up.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::open;
use crate::common::Client;
use crate::incoming::{SECRET, Shop, at, event, give, service, with};
use crate::modules::{hugo, refusal, why};
use crate::objects::{add as add_object, field, object, schema_of};
use crate::removal::{ended_batch, get};
use crate::transactions::{CREATED, ORDER, ORDERS, SALES, Sales, step};

const BLOCKAGES: &str = "/events/blockages";
const CANCELLED: &str = "commande.annulee";
const CLIENT: &str = "client.modifie";
const CUSTOMER: &str = "m_sales.customer";

/// What a message of each method does: a number in letters is refused.
const SCRIPT: &str = r#"{ "name": "Commande " + $.event.numero, "number": $.event.numero,
    "total": $.event.total, "note": $.event._method }"#;
/// The same once it is corrected.
const CORRECTED: &str = r#"{ "name": "Commande " + $.event.numero, "number": $.event.numero,
    "total": when("" + $.event.total) { "douze": 12, "default": $.event.total }, "note": $.event._method }"#;

fn steps(script: &str) -> Value {
    json!([step(ORDER, "upsert", &["number"], script)])
}

struct Two {
    sales: Sales,
    /// What each transaction of the first shop was saved as.
    saved: Vec<Value>,
    lyon: Shop,
}

async fn transaction(recette: &Client, service: &Value, method: &str, steps: &Value) -> Value {
    let input = json!({ "service_id": service["id"], "contract_version": "v1",
                        "method": method, "steps": steps });
    recette.ok("POST", SALES, input).await
}

/// Two shops: orders by their number for two methods, and customers that have a number too.
async fn two(pool: &PgPool, shorten: bool) -> Two {
    let sales = Sales::ready(pool).await;
    let recette = &sales.recette;
    let fields = schema_of(recette, ORDER).await;
    recette
        .ok("POST", &fields, field("total", "Total", "number"))
        .await;
    add_object(recette, "sales", object("customer", "Client", "Clients")).await;
    let fields = schema_of(recette, CUSTOMER).await;
    recette
        .ok("POST", &fields, field("number", "Numéro", "text"))
        .await;
    let by = json!({ "expression": "$.numero", "shorten": shorten });
    let settings = json!({ "exposed": [CREATED, CANCELLED, CLIENT],
        "identifiers": { CREATED: by, CANCELLED: by, CLIENT: by } });
    let paris = with(&sales.made, settings.clone());
    recette.ok("PUT", &at(&sales.made, ""), paris).await;
    let other = service(recette, "Boutique de Lyon", settings).await;
    give(recette, &other, SECRET).await;
    let lyon = Shop::of(recette, &other, SECRET).await;
    let customer = json!([step(
        CUSTOMER,
        "upsert",
        &["number"],
        r#"{ "name": $.event.email, "number": $.event.numero }"#
    )]);
    let mut saved = Vec::new();
    for shop in [&sales.made, &other] {
        for method in [CREATED, CANCELLED] {
            saved.push(transaction(recette, shop, method, &steps(SCRIPT)).await);
        }
        transaction(recette, shop, CLIENT, &customer).await;
    }
    ended_batch(recette).await;
    Two { sales, saved, lyon }
}

fn sent(method: &str, number: &str, total: Value) -> String {
    json!({ "_type": method, "numero": number, "total": total, "email": "claire@example.com" })
        .to_string()
}

impl Two {
    async fn kept(&self, method: &str, number: &str, total: Value) -> String {
        self.sales.shop.kept(&sent(method, number, total)).await
    }

    async fn run(&self) {
        self.sales.work.run_pending().await.unwrap();
    }

    fn client(&self) -> &Client {
        &self.sales.recette
    }

    /// The state of each message about the same thing.
    async fn states(&self, message: &str) -> Vec<String> {
        let queue = self.queue(message).await;
        let messages = queue["messages"].as_array().unwrap().iter();
        messages
            .map(|one| one["state"].as_str().unwrap().to_owned())
            .collect()
    }

    async fn queue(&self, message: &str) -> Value {
        get(self.client(), &format!("{BLOCKAGES}/{message}")).await
    }

    async fn list(&self, filter: &str) -> Vec<Value> {
        let all = get(self.client(), &format!("{BLOCKAGES}{filter}")).await;
        all["blockages"].as_array().unwrap().clone()
    }

    /// What is told of these actions: the key, and why it is not possible.
    fn told(actions: &Value) -> Vec<(&str, &Value)> {
        let actions = actions.as_array().unwrap().iter();
        actions
            .map(|one| (one["key"].as_str().unwrap(), &one["off"]["reason"]))
            .collect()
    }

    async fn count(&self) -> Value {
        get(self.client(), &format!("{BLOCKAGES}/summary")).await["count"].clone()
    }

    async fn replay(&self, ids: &[&String]) -> Value {
        let path = format!("{BLOCKAGES}/replay");
        let answer = self.client().ok("POST", &path, json!({ "ids": ids })).await;
        self.run().await;
        answer
    }

    async fn progress(&self, ids: &[&String]) -> Value {
        let ids: Vec<&str> = ids.iter().map(|id| id.as_str()).collect();
        let path = format!("{BLOCKAGES}/progress?ids={}", ids.join(","));
        get(self.client(), &path).await
    }

    async fn abandon(&self, id: &str) -> (u16, String, String) {
        let path = format!("{BLOCKAGES}/{id}/abandon");
        let answer = self.client().send("POST", &path, Value::Null).await;
        self.run().await;
        why(&answer)
    }

    /// Gives the first method of the first shop another script.
    async fn corrected(&self, rank: usize, script: &str) {
        let recette = self.client();
        open(recette).await;
        let saved = &self.saved[rank];
        let path = format!("{SALES}/{}", saved["id"].as_str().unwrap());
        let input = json!({ "version": 1, "steps": steps(script) });
        recette.ok("PUT", &path, input).await;
        ended_batch(recette).await;
    }

    /// The total and the last method of the order with this number.
    async fn order(&self, number: &str) -> Option<(f64, String)> {
        let orders = self.sales.orders().await;
        let mut orders = orders.iter();
        let found = orders.find(|one| one["extended"]["number"] == number)?;
        let values = &found["extended"];
        let note = values["note"].as_str()?.to_owned();
        Some((values["total"].as_f64()?, note))
    }
}

#[sqlx::test(migrations = false)]
async fn one_in_error_keeps_those_about_the_same_record(pool: PgPool) {
    let two = two(&pool, false).await;
    let first = two.kept(CREATED, "C-1", json!("douze")).await;
    // Another method about the same order waits; another order does not.
    let second = two.kept(CANCELLED, "C-1", json!(2)).await;
    let other = two.kept(CREATED, "C-2", json!(3)).await;
    // A customer can have the same number, and so can an order of another shop.
    let customer = two.kept(CLIENT, "C-1", json!(4)).await;
    let lyon = two.lyon.kept(&sent(CREATED, "C-1", json!(5))).await;
    two.run().await;

    let recette = two.client();
    let shown = event(recette, &first).await;
    assert_eq!(shown["incoming"]["error"]["failure"]["why"], "refused");
    let shown = event(recette, &second).await;
    assert_eq!(shown["incoming"]["processing"], true, "{shown}");
    assert_eq!(shown["waits_for"]["id"], first, "{shown}");
    for done in [&other, &customer, &lyon] {
        let shown = event(recette, done).await;
        assert_eq!(shown["incoming"]["processed"], true, "{shown}");
        assert_eq!(shown["waits_for"], Value::Null);
    }
    let queue = two.queue(&second).await;
    let messages = queue["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2, "{queue}");
    assert_eq!(messages[1]["waits_for"]["id"], first);
    assert_eq!(two.states(&first).await, ["error", "waiting"]);
    // Nobody asks the database again and again about one that waits for someone.
    let inside = two.sales.inside(&pool).await;
    let taken: i64 =
        sqlx::query_scalar("SELECT count(*) FROM kernel.incoming WHERE taken_by IS NOT NULL")
            .fetch_one(&inside)
            .await
            .unwrap();
    assert_eq!(taken, 0);
}

#[sqlx::test(migrations = false)]
async fn one_without_identifier_keeps_nobody(pool: PgPool) {
    let sales = Sales::ready(&pool).await;
    let recette = &sales.recette;
    let fields = schema_of(recette, ORDER).await;
    recette
        .ok("POST", &fields, field("total", "Total", "number"))
        .await;
    transaction(recette, &sales.made, CREATED, &steps(SCRIPT)).await;
    ended_batch(recette).await;
    let first = sales.shop.kept(&sent(CREATED, "C-1", json!("douze"))).await;
    let unknown = sales.shop.kept(r#"{ "_type": "ghost" }"#).await;
    let second = sales.shop.kept(&sent(CREATED, "C-1", json!(2))).await;
    sales.work.run_pending().await.unwrap();
    let shown = event(recette, &second).await;
    assert_eq!(shown["incoming"]["processed"], true, "{shown}");

    // They are shown apart, and can be given up one by one.
    let all = get(recette, BLOCKAGES).await;
    let all = all["blockages"].as_array().unwrap();
    assert_eq!(all.len(), 2, "{all:?}");
    for (line, id) in all.iter().zip([&first, &unknown]) {
        assert_eq!(&line["id"], id);
        assert_eq!(
            (&line["object"], &line["waiting"]),
            (&Value::Null, &json!(0))
        );
        assert_eq!(line["identifier"], Value::Null);
    }
    let queue = get(recette, &format!("{BLOCKAGES}/{unknown}")).await;
    assert_eq!(queue["messages"].as_array().unwrap().len(), 1, "{queue}");
}

#[sqlx::test(migrations = false)]
async fn what_is_blocked_is_told_by_identifier(pool: PgPool) {
    let two = two(&pool, true).await;
    assert_eq!(two.count().await, 0);
    assert!(two.list("").await.is_empty());
    let done = two.kept(CREATED, "C-1", json!(1)).await;
    two.run().await;
    let first = two.kept(CREATED, "C-1", json!("douze")).await;
    two.kept(CANCELLED, "C-1", json!(2)).await;
    two.kept(CREATED, "C-1", json!(3)).await;
    two.kept(CREATED, "D-4", json!("douze")).await;
    let lyon = two.lyon.kept(&sent(CREATED, "C-1", json!("douze"))).await;
    two.run().await;

    let all = two.list("").await;
    assert_eq!(all.len(), 3, "{all:?}");
    assert_eq!(two.count().await, 3);
    let line = &all[0];
    // The identifier as it was before it was shortened.
    assert_eq!(
        (&line["id"], &line["identifier"]),
        (&json!(first), &json!("C-1"))
    );
    assert_eq!(line["object"], "m_sales:order");
    assert_eq!(line["object_names"]["fr"], "Commande", "{line}");
    assert_eq!(line["sender"], "boutique-en-ligne");
    assert_eq!(line["waiting"], 2);
    assert_eq!(line["error"]["reason"], "step");
    assert_eq!(line["overtaken"], false);
    let free = [("replay", &Value::Null), ("abandon", &Value::Null)];
    assert_eq!(Two::told(&line["actions"]), free);
    let page = get(two.client(), BLOCKAGES).await;
    let several = [("replay_selected", &Value::Null)];
    assert_eq!(Two::told(&page["actions"]), several);
    assert_eq!(page["actions"][0]["names"]["fr"], "Rejouer la sélection");

    // What can be asked for.
    let summary = get(two.client(), &format!("{BLOCKAGES}/summary")).await;
    assert_eq!(summary["services"].as_array().unwrap().len(), 2);
    assert_eq!(summary["objects"][0]["name"], "m_sales:order");
    let ids = |lines: Vec<Value>| {
        lines
            .iter()
            .map(|one| one["id"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(two.list("?search=d-4").await).len(), 1);
    assert_eq!(ids(two.list("?search=c-1").await).len(), 2);
    assert!(two.list("?search=%25").await.is_empty());
    let of_lyon = summary["services"].as_array().unwrap().iter();
    let of_lyon = of_lyon
        .clone()
        .find(|one| one["sender"] == "boutique-de-lyon");
    let path = format!("?service={}", of_lyon.unwrap()["id"].as_str().unwrap());
    assert_eq!(ids(two.list(&path).await), [json!(lyon)]);
    assert_eq!(two.list("?object=m_sales:order").await.len(), 3);
    assert!(two.list("?object=m_sales:customer").await.is_empty());
    assert_eq!(two.list(&format!("?after={first}")).await.len(), 2);

    // All its messages, in order, and the record.
    let queue = two.queue(&first).await;
    let messages = queue["messages"].as_array().unwrap();
    assert_eq!(messages[0]["id"], done);
    let states = ["processed", "error", "waiting", "waiting"];
    assert_eq!(two.states(&first).await, states);
    assert_eq!(messages[1]["frees"], 2, "{queue}");
    // Only the one in error has something to do.
    assert_eq!(Two::told(&messages[1]["actions"]), free);
    for other in [0, 2, 3] {
        assert_eq!(messages[other]["actions"], json!([]), "{queue}");
    }
    assert_eq!(queue["identifier"], "C-1");
    let orders = two.sales.orders().await;
    assert_eq!(queue["record"]["id"], orders[0]["id"]);
    assert_eq!(queue["record"]["title"], "Commande C-1");
    // The content as it was received.
    let shown = event(two.client(), &first).await;
    assert_eq!(shown["received"]["total"], "douze");
    let ghost = format!("{BLOCKAGES}/{}", orders[0]["id"].as_str().unwrap());
    let answer = two.client().send("GET", &ghost, Value::Null).await;
    assert_eq!(answer.0.as_u16(), 404);
}

#[sqlx::test(migrations = false)]
async fn once_corrected_all_is_done_in_order(pool: PgPool) {
    let two = two(&pool, false).await;
    let first = two.kept(CREATED, "C-1", json!("douze")).await;
    two.kept(CREATED, "C-1", json!(2)).await;
    two.kept(CANCELLED, "C-1", json!(3)).await;
    two.run().await;
    assert!(two.order("C-1").await.is_none());

    // Nothing is corrected: it is still in error, with the reason of now.
    two.replay(&[&first]).await;
    assert_eq!(two.states(&first).await, ["error", "waiting", "waiting"]);
    let empty = r#"{ "name": "Commande", "number": null }"#;
    two.corrected(0, empty).await;
    two.replay(&[&first]).await;
    let shown = event(two.client(), &first).await;
    let error = &shown["incoming"]["error"]["failure"];
    assert_eq!(error["why"], "key_empty", "{shown}");

    // The script of now is used. The last one that came is the last one done.
    let recette = two.client();
    open(recette).await;
    let path = format!("{SALES}/{}", two.saved[0]["id"].as_str().unwrap());
    let input = json!({ "version": 2, "steps": steps(CORRECTED) });
    recette.ok("PUT", &path, input).await;
    // Asked for while the settings change: it waits for the end of it.
    two.replay(&[&first]).await;
    assert_eq!(two.states(&first).await[0], "processing");
    // It was compared again and is not in error any more: nothing else can be asked for.
    let queue = two.queue(&first).await;
    assert_eq!(queue["messages"][0]["actions"], json!([]));
    let progress = two.progress(&[&first]).await;
    assert_eq!(progress, json!({ "left": 1, "done": 0, "failed": 0 }));
    ended_batch(recette).await;
    two.run().await;
    assert_eq!(two.states(&first).await, ["processed"; 3]);
    assert_eq!(two.order("C-1").await.unwrap(), (3.0, CANCELLED.to_owned()));
    assert_eq!(two.count().await, 0);

    // Done, it is not done again.
    let path = format!("{BLOCKAGES}/replay");
    let answer = recette.send("POST", &path, json!({ "ids": [first] })).await;
    assert_eq!(why(&answer), refusal(409, "-", "message_not_in_error"));
    assert_eq!(
        two.abandon(&first).await,
        refusal(409, "-", "message_not_in_error")
    );
    assert_eq!(two.sales.orders().await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn the_queue_stops_on_the_next_one_in_error(pool: PgPool) {
    let two = two(&pool, false).await;
    let first = two.kept(CREATED, "C-1", json!("douze")).await;
    let second = two.kept(CREATED, "C-1", json!(2)).await;
    let third = two.kept(CANCELLED, "C-1", json!("douze")).await;
    let last = two.kept(CREATED, "C-1", json!(4)).await;
    two.run().await;
    // Only the script of the first method is corrected.
    two.corrected(0, CORRECTED).await;
    two.replay(&[&first]).await;
    let states = ["processed", "processed", "error", "waiting"];
    assert_eq!(two.states(&first).await, states);
    let queue = two.queue(&first).await;
    assert_eq!(queue["messages"][3]["waits_for"]["id"], third);
    assert_eq!(two.order("C-1").await.unwrap().0, 2.0);
    let all = two.list("").await;
    assert_eq!(
        (&all[0]["id"], &all[0]["waiting"]),
        (&json!(third), &json!(1))
    );

    // Given up, it is never done, and the next one goes on. Who did it is told.
    assert_eq!(two.queue(&first).await["messages"][2]["frees"], 1);
    assert_eq!(two.abandon(&third).await.0, 204);
    let states = ["processed", "processed", "abandoned", "processed"];
    assert_eq!(two.states(&last).await, states);
    assert_eq!(two.order("C-1").await.unwrap(), (4.0, CREATED.to_owned()));
    let given_up = &two.queue(&second).await["messages"][2];
    assert!(given_up["abandoned_by"].is_string(), "{given_up}");
    let shown = event(two.client(), &third).await;
    assert_eq!(shown["incoming"]["abandoned"], true);
    assert_eq!(shown["incoming"]["error"]["reason"], "step");
    assert_eq!(two.count().await, 0);
    let path = format!("{BLOCKAGES}/replay");
    let again = json!({ "ids": [third] });
    let answer = two.client().send("POST", &path, again).await;
    assert_eq!(why(&answer), refusal(409, "-", "message_not_in_error"));
}

#[sqlx::test(migrations = false)]
async fn several_are_asked_for_again_at_once(pool: PgPool) {
    let two = two(&pool, false).await;
    let mut ids = Vec::new();
    for (method, number) in [(CREATED, "C-1"), (CREATED, "C-2"), (CANCELLED, "C-3")] {
        ids.push(two.kept(method, number, json!("douze")).await);
        two.kept(CREATED, number, json!(7)).await;
    }
    two.run().await;
    two.corrected(0, CORRECTED).await;
    let all: Vec<&String> = ids.iter().collect();
    let replayed = two.replay(&all).await;
    assert_eq!(replayed["ids"].as_array().unwrap().len(), 3);
    let progress = two.progress(&all).await;
    assert_eq!(progress, json!({ "left": 0, "done": 2, "failed": 1 }));
    assert_eq!(two.order("C-2").await.unwrap().0, 7.0);
    assert!(two.order("C-3").await.is_none());

    let recette = two.client();
    let path = format!("{BLOCKAGES}/replay");
    for ids in [Vec::new(), vec![&ids[0]; 101]] {
        let answer = recette.send("POST", &path, json!({ "ids": ids })).await;
        assert_eq!(why(&answer), refusal(422, "ids", "out_of_range"));
    }
}

#[sqlx::test(migrations = false)]
async fn two_people_at_once_have_it_done_once(pool: PgPool) {
    let two = two(&pool, false).await;
    let first = two.kept(CREATED, "C-1", json!("douze")).await;
    let second = two.kept(CREATED, "C-1", json!(2)).await;
    two.run().await;
    two.corrected(0, CORRECTED).await;
    let recette = two.client();
    let (path, input) = (format!("{BLOCKAGES}/replay"), json!({ "ids": [first] }));
    let (one, other) = tokio::join!(
        recette.send("POST", &path, input.clone()),
        recette.send("POST", &path, input.clone())
    );
    let mut answers = [one.0.as_u16(), other.0.as_u16()];
    answers.sort_unstable();
    assert_eq!(answers, [200, 409]);
    // Nobody gives up what someone just asked for. The actions say it as the refusals do.
    let reason = json!("message_replaying");
    let give_up = format!("{BLOCKAGES}/{first}/abandon");
    for (path, body) in [(&path, &input), (&give_up, &Value::Null)] {
        let answer = recette.send("POST", path, body.clone()).await;
        assert_eq!(why(&answer), refusal(409, "-", "message_replaying"));
    }
    let off = [("replay", &reason), ("abandon", &reason)];
    let queue = two.queue(&first).await;
    assert_eq!(Two::told(&queue["messages"][0]["actions"]), off);
    let page = get(recette, BLOCKAGES).await;
    assert_eq!(Two::told(&page["blockages"][0]["actions"]), off);
    let off = [("replay_selected", &reason)];
    assert_eq!(Two::told(&page["actions"]), off);
    // Two programs at once.
    let registry = crate::common::registry();
    let other = registry.dispatcher(crate::common::db_of(&pool, &registry).await);
    let (one, other) = tokio::join!(two.sales.work.run_pending(), other.run_pending());
    one.unwrap();
    other.unwrap();
    two.run().await;
    assert_eq!(two.states(&second).await, ["processed", "processed"]);
    assert_eq!(two.order("C-1").await.unwrap().0, 2.0);
    let orders = get(recette, ORDERS).await;
    assert_eq!(orders["items"].as_array().unwrap().len(), 1);
}

#[sqlx::test(migrations = false)]
async fn it_is_compared_again_with_the_contract_and_the_settings(pool: PgPool) {
    let two = two(&pool, false).await;
    let recette = two.client();
    // `numero` is a text in the contract. The next one waits even so.
    let body = json!({ "_type": CREATED, "numero": 7, "total": 1 }).to_string();
    let off = two.sales.shop.kept(&body).await;
    let next = two.kept(CANCELLED, "7", json!(2)).await;
    let body = json!({ "_type": "commande.payee", "numero": "C-9", "total": 9 }).to_string();
    let unknown = two.sales.shop.kept(&body).await;
    two.run().await;
    let shown = event(recette, &off).await;
    assert_eq!(shown["incoming"]["error"]["reason"], "off_contract");
    assert_eq!(two.states(&next).await, ["error", "waiting"]);
    let shown = event(recette, &unknown).await;
    assert_eq!(shown["incoming"]["error"]["reason"], "method_unknown");

    two.replay(&[&off, &unknown]).await;
    let shown = event(recette, &off).await;
    assert_eq!(shown["incoming"]["error"]["reason"], "off_contract");

    // The contract says it otherwise now, and has the other method.
    open(recette).await;
    let text = crate::webhooks::SHOP
        .replace(
            "        numero: { type: string }\n        client",
            "        client",
        )
        .replace(
            "  client.modifie:",
            "  commande.payee: { post: {} }\n  client.modifie:",
        );
    let file = json!({ "name": "boutique-5.yaml", "text": text });
    let contract = recette.ok("POST", "/webhooks/contracts", file).await;
    let now = get(recette, &at(&two.sales.made, "")).await;
    let paid = "commande.payee";
    let by = json!({ "expression": "$.numero", "shorten": false });
    let changes = json!({ "source": { "from": "space", "contract_id": contract["id"] },
        "exposed": [CREATED, CANCELLED, CLIENT, paid],
        "identifiers": { CREATED: by, CANCELLED: by, CLIENT: by, paid: by } });
    recette
        .ok("PUT", &at(&two.sales.made, ""), with(&now, changes))
        .await;
    transaction(recette, &two.sales.made, paid, &steps(SCRIPT)).await;
    let text = r#"{ "name": "Commande", "number": "" + $.event.numero,
        "total": $.event.total, "note": $.event._method }"#;
    let path = format!("{SALES}/{}", two.saved[0]["id"].as_str().unwrap());
    let input = json!({ "version": 1, "steps": steps(text) });
    recette.ok("PUT", &path, input).await;
    ended_batch(recette).await;
    two.replay(&[&off, &unknown]).await;
    assert_eq!(two.states(&off).await, ["processed", "processed"]);
    assert_eq!(two.order("7").await.unwrap(), (2.0, CANCELLED.to_owned()));
    // Now that its method is known, it has what the others have.
    let shown = event(recette, &unknown).await;
    assert_eq!(shown["incoming"]["processed"], true, "{shown}");
    assert_eq!(shown["received"]["_method"], paid);
    assert_eq!(shown["received"]["_external_id"], "C-9");
    assert_eq!(
        shown["received"]["_source"],
        "boutique-en-ligne/v1/commande.payee"
    );
    assert_eq!(two.order("C-9").await.unwrap().0, 9.0);
}

#[sqlx::test(migrations = false)]
async fn a_message_whose_transaction_is_gone_keeps_nobody(pool: PgPool) {
    let two = two(&pool, false).await;
    let recette = two.client();
    let first = two.kept(CREATED, "C-1", json!("douze")).await;
    let second = two.kept(CANCELLED, "C-1", json!(2)).await;
    two.run().await;
    assert_eq!(two.states(&first).await, ["error", "waiting"]);
    open(recette).await;
    let path = format!("{SALES}/{}", two.saved[0]["id"].as_str().unwrap());
    recette.ok("DELETE", &path, Value::Null).await;
    ended_batch(recette).await;
    two.run().await;
    let shown = event(recette, &second).await;
    assert_eq!(shown["incoming"]["processed"], true, "{shown}");
    // It is still told, apart.
    let all = two.list("").await;
    assert_eq!(
        (&all[0]["id"], &all[0]["object"]),
        (&json!(first), &Value::Null)
    );
    assert_eq!(all[0]["identifier"], "C-1");
    // Asked for again, it has nothing wrong any more, and nothing is done with it.
    two.replay(&[&first]).await;
    assert_eq!(two.states(&first).await, ["nothing"]);
    assert_eq!(two.count().await, 0);

    // Its transaction is back: nothing of it is done by surprise.
    open(recette).await;
    transaction(recette, &two.sales.made, CREATED, &steps(SCRIPT)).await;
    ended_batch(recette).await;
    two.run().await;
    assert_eq!(two.order("C-1").await.unwrap().0, 2.0);
}

#[sqlx::test(migrations = false)]
async fn one_that_came_before_those_already_done_is_told(pool: PgPool) {
    let two = two(&pool, false).await;
    let first = two.kept(CREATED, "C-1", json!("douze")).await;
    two.kept(CREATED, "C-1", json!(2)).await;
    two.run().await;
    // As before messages waited: the second one was done at once.
    let inside = two.sales.inside(&pool).await;
    sqlx::query(
        "UPDATE kernel.incoming SET process_at = NULL, processed_at = now()
         WHERE process_at IS NOT NULL",
    )
    .execute(&inside)
    .await
    .unwrap();
    let all = two.list("").await;
    assert_eq!(
        (&all[0]["id"], &all[0]["overtaken"]),
        (&json!(first), &json!(true))
    );
    assert_eq!(two.queue(&first).await["messages"][0]["overtaken"], true);
}

#[sqlx::test(migrations = false)]
async fn what_is_erased_is_given_up(pool: PgPool) {
    let two = two(&pool, false).await;
    let first = two.kept(CREATED, "C-1", json!("douze")).await;
    let second = two.kept(CREATED, "C-1", json!(2)).await;
    two.run().await;
    let inside = two.sales.inside(&pool).await;
    sqlx::query("UPDATE kernel.incoming SET content = NULL WHERE event_id = $1::uuid")
        .bind(&first)
        .execute(&inside)
        .await
        .unwrap();
    two.run().await;
    let recette = two.client();
    let shown = event(recette, &second).await;
    assert_eq!(shown["incoming"]["processed"], true, "{shown}");
    let shown = event(recette, &first).await;
    assert_eq!(shown["incoming"]["abandoned"], true, "{shown}");
    assert_eq!(two.count().await, 0);
    assert_eq!(two.abandon(&first).await.0, 409);
    let path = format!("{BLOCKAGES}/replay");
    let answer = recette.send("POST", &path, json!({ "ids": [first] })).await;
    assert_eq!(why(&answer), refusal(409, "-", "message_not_in_error"));
}

#[sqlx::test(migrations = false)]
async fn only_administrators_see_and_unblock(pool: PgPool) {
    let two = two(&pool, false).await;
    let first = two.kept(CREATED, "C-1", json!("douze")).await;
    two.run().await;
    open(two.client()).await;
    let (hugo, _) = hugo(two.client(), json!(["schemas.create_modules"])).await;
    ended_batch(two.client()).await;
    let replay = json!({ "ids": [first] });
    for (method, path, body) in [
        ("GET", BLOCKAGES.to_owned(), Value::Null),
        ("GET", format!("{BLOCKAGES}/summary"), Value::Null),
        (
            "GET",
            format!("{BLOCKAGES}/progress?ids={first}"),
            Value::Null,
        ),
        ("GET", format!("{BLOCKAGES}/{first}"), Value::Null),
        ("POST", format!("{BLOCKAGES}/replay"), replay),
        ("POST", format!("{BLOCKAGES}/{first}/abandon"), Value::Null),
    ] {
        let answer = hugo.send(method, &path, body).await;
        assert_eq!(answer.0.as_u16(), 403, "{path}");
    }
    assert_eq!(two.states(&first).await, ["error"]);
}

#[sqlx::test(migrations = false)]
async fn a_service_that_is_gone_says_so(pool: PgPool) {
    let sales = Sales::ready(&pool).await;
    let recette = &sales.recette;
    let kept = sales.shop.kept(r#"{ "_type": "commande.creee" }"#).await;
    let left = with(&sales.made, json!({ "exposed": [CLIENT] }));
    recette.ok("PUT", &at(&sales.made, ""), left).await;
    let replay = async || {
        let path = format!("{BLOCKAGES}/replay");
        recette.ok("POST", &path, json!({ "ids": [kept] })).await;
        sales.work.run_pending().await.unwrap();
        event(recette, &kept).await["incoming"]["error"].clone()
    };
    let expected = json!({ "reason": "not_exposed", "method": CREATED });
    assert_eq!(replay().await, expected);
    recette
        .ok("DELETE", &at(&sales.made, ""), Value::Null)
        .await;
    assert_eq!(replay().await, json!({ "reason": "service_gone" }));
}
