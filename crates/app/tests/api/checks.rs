//! What a script says of a message: an error stops all of it, a warning goes with it.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::incoming::event;
use crate::removal::get;
use crate::transactions::{LINES, ORDER, Sales, TRIAL, failed, order, step, trial};

const FIRST: &str = r#"{ "name": "Commande " + $.event.numero, "number": $.event.numero,
  "day": warn($.event.date, datediff($.event.date, "2027-01-01", "day") > 0, "la date est dans le futur") }"#;
const SECOND: &str = r#"[ { "$source": require($.event.lignes, "il faut des lignes"),
  "article": $.article,
  "quantity": warn(ensure($.quantite, $.quantite > 0, "la quantité de <b>" + $.article + "</b> doit être positive"),
                   $.quantite < 100, "beaucoup de " + $.article) } ]"#;

fn checked() -> Value {
    json!([
        step(ORDER, "upsert", &["number"], FIRST),
        step(LINES, "upsert", &["article"], SECOND)
    ])
}

fn late(number: &str, lines: &[(&str, f64)]) -> Value {
    let mut late = order(number, lines);
    late["date"] = json!("2027-10-12");
    late
}

fn warning(step: usize, row: Value, message: &str) -> Value {
    let table = if step == 1 { ORDER } else { LINES };
    json!({ "step": step, "table": table, "row": row, "message": message, "cut": false })
}

fn refused(row: Value, message: &str) -> Value {
    let why = json!({ "why": "check", "message": message, "cut": false });
    failed(2, row, &why)
}

#[sqlx::test(migrations = false)]
async fn a_warning_stops_nothing_and_is_kept(pool: PgPool) {
    let sales = Sales::working(&pool, &checked()).await;
    let plain = sales.done(&order("C-1", &[("Tuiles", 2.0)])).await;
    assert_eq!(plain["incoming"]["warned"], false);
    assert_eq!(plain["warnings"], Value::Null);
    let lines = [("Tuiles", 120.0), ("Pose", 1.0), ("Vis", 500.0)];
    let shown = sales.done(&late("C-2", &lines)).await;
    assert_eq!(shown["incoming"]["warned"], true);
    assert_eq!(shown["incoming"]["error"], Value::Null);
    let told = json!([
        warning(1, Value::Null, "la date est dans le futur"),
        warning(2, json!(1), "beaucoup de Tuiles"),
        warning(2, json!(3), "beaucoup de Vis"),
    ]);
    assert_eq!(shown["warnings"], json!({ "told": told, "more": 0 }));
    let orders = sales.orders().await;
    assert_eq!(orders.len(), 2);

    // The journal finds the messages that were done with one.
    sales.stuck(&late("C-3", &[("Vase", 0.0)])).await;
    let found = get(&sales.recette, "/events?warned=true").await;
    let found = found.as_array().unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["id"], shown["id"]);
}

#[sqlx::test(migrations = false)]
async fn an_error_saves_nothing_and_says_which_row(pool: PgPool) {
    let sales = Sales::working(&pool, &checked()).await;
    let body = late("C-1", &[("Tuiles", 120.0), ("Vase", 0.0)]);
    let shown = sales.order(&body).await;
    let message = "la quantité de <b>Vase</b> doit être positive";
    assert_eq!(shown["incoming"]["error"], refused(json!(2), message));
    // What came before it is told too.
    let told = json!([
        warning(1, Value::Null, "la date est dans le futur"),
        warning(2, json!(1), "beaucoup de Tuiles"),
    ]);
    assert_eq!(shown["warnings"]["told"], told);
    assert!(sales.orders().await.is_empty());
    let mut none = order("C-1", &[]);
    none.as_object_mut().unwrap().remove("lignes");
    let error = sales.stuck(&none).await;
    assert_eq!(error, refused(Value::Null, "il faut des lignes"));

    // It can be asked for again, and what the message held goes with it.
    let id = shown["id"].as_str().unwrap();
    let replay = json!({ "ids": [id] });
    let recette = &sales.recette;
    recette.ok("POST", "/events/blockages/replay", replay).await;
    sales.work.run_pending().await.unwrap();
    let again = event(recette, id).await;
    assert_eq!(again["warnings"]["told"], told);
    let inside = sales.inside(&pool).await;
    sqlx::query("UPDATE kernel.incoming SET content = NULL")
        .execute(&inside)
        .await
        .unwrap();
    let erased = event(recette, id).await;
    assert_eq!(erased["warnings"], Value::Null);
    let error = &erased["incoming"]["error"]["failure"];
    assert_eq!(
        error,
        &json!({ "why": "check", "message": null, "cut": false })
    );
}

#[sqlx::test(migrations = false)]
async fn what_is_too_long_is_cut(pool: PgPool) {
    let first = r#"{ "name": "Commande", "number": $.event.numero,
        "note": warn("x", false, $.event.numero + "é") }"#;
    let second = r#"[ { "$source": $.event.lignes, "article": $.article,
        "quantity": warn($.quantite, false, "non") } ]"#;
    let steps = json!([
        step(ORDER, "upsert", &["number"], first),
        step(LINES, "upsert", &["article"], second)
    ]);
    let sales = Sales::working(&pool, &steps).await;
    let names: Vec<String> = (0..150).map(|rank| format!("Article {rank}")).collect();
    let lines: Vec<(&str, f64)> = names.iter().map(|name| (name.as_str(), 1.0)).collect();
    let shown = sales.done(&order(&"1".repeat(400), &lines)).await;
    let told = shown["warnings"]["told"].as_array().unwrap();
    assert_eq!((told.len(), &shown["warnings"]["more"]), (100, &json!(51)));
    assert_eq!(told[0]["cut"], true);
    assert_eq!(told[0]["message"], "1".repeat(300));
}

#[sqlx::test(migrations = false)]
async fn a_trial_says_it_too(pool: PgPool) {
    let sales = Sales::ready(&pool).await;
    let tried = async |body: Value| {
        let input = trial(&sales.made, &checked(), &body);
        sales.recette.ok("POST", TRIAL, input).await
    };
    let warned = tried(late("C-1", &[("Lampe", 1.0)])).await;
    assert_eq!(warned["error"], Value::Null);
    let first = json!([warning(1, Value::Null, "la date est dans le futur")]);
    assert_eq!(warned["warnings"]["told"], first);
    assert_eq!(warned["rows"].as_array().unwrap().len(), 2);
    let stopped = tried(late("C-1", &[("Lampe", 1.0), ("Vase", 0.0)])).await;
    assert_eq!(stopped["warnings"]["told"], first);
    let message = "la quantité de <b>Vase</b> doit être positive";
    assert_eq!(stopped["error"], refused(json!(2), message));
    assert!(sales.orders().await.is_empty());

    // Checks are settings like the others: a wrong call is refused when it is saved.
    let steps = json!([step(ORDER, "add", &[], r#"{ "name": warn("x") }"#)]);
    let input = crate::transactions::input(&sales.made, &steps);
    let (status, answer) = sales
        .recette
        .send("POST", "/transactions/sales", input)
        .await;
    assert_eq!(status.as_u16(), 422, "{answer}");
}
