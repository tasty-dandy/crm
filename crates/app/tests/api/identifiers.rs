//! What a message received is about: the identifier that a script of the tenant works out.

use crm_kernel::events::Dispatcher;
use crm_scripts::Runner;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use crate::batches::{norelia, open};
use crate::common::{Client, db_of, inside, registry};
use crate::copies::Company;
use crate::incoming::{SECRET, SERVICES, Shop, at, event, give, received, service, with};
use crate::modules::{refusal, why};
use crate::removal::ended_batch;
use crate::updates::{ended, update_of};

const CREATED: &str = "commande.creee";
const CLIENT: &str = "#/components/schemas/Client";

/// Norelia, a copy of it where the settings are being changed, and what works for them.
async fn ready(pool: &PgPool) -> (Company, Value, Client, Dispatcher) {
    let registry = registry();
    let db = db_of(pool, &registry).await;
    let norelia = norelia(&db).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    open(&recette).await;
    (norelia, copy, recette, registry.dispatcher(db))
}

fn by(expression: &str, shorten: bool) -> Value {
    json!({ "identifiers": { CREATED: { "expression": expression, "shorten": shorten } } })
}

/// A shop whose orders are identified in this way.
async fn shop(recette: &Client, name: &str, expression: &str, shorten: bool) -> (Value, Shop) {
    let made = service(recette, name, by(expression, shorten)).await;
    give(recette, &made, SECRET).await;
    let shop = Shop::of(recette, &made, SECRET).await;
    (made, shop)
}

fn order(number: &str) -> String {
    json!({ "_type": CREATED, "numero": number, "boutique": "paris" }).to_string()
}

async fn change(recette: &Client, made: &Value, changes: Value) -> Value {
    let now = recette.ok("GET", &at(made, ""), Value::Null).await;
    let input = with(&now, changes);
    recette.ok("PUT", &at(made, ""), input).await
}

fn short(full: &str) -> String {
    hex::encode(Sha256::digest(full))[..16].to_owned()
}

#[sqlx::test(migrations = false)]
async fn each_message_says_what_it_is_about(pool: PgPool) {
    let (_, _, recette, work) = ready(&pool).await;
    let (made, shop) = shop(&recette, "Boutique", "$.numero", false).await;
    let kept = shop.kept(&order("C-1042")).await;

    // The shop did not wait for it, and it is not in error meanwhile.
    let shown = event(&recette, &kept).await;
    assert_eq!(shown["incoming"]["identifying"], true);
    assert_eq!(shown["incoming"]["error"], Value::Null);
    assert!(shown["received"].get("_external_id").is_none());
    work.run_pending().await.unwrap();
    let shown = event(&recette, &kept).await;
    assert_eq!(shown["incoming"]["identifying"], false);
    assert_eq!(shown["incoming"]["error"], Value::Null);
    assert_eq!(shown["received"]["_external_id"], "C-1042");
    assert!(shown["received"].get("_external_id_full").is_none());

    // It names the order, not the message: both are kept.
    let again = shop.kept(&order("C-1042")).await;
    assert_ne!(again, kept);
    work.run_pending().await.unwrap();
    let shown = event(&recette, &again).await;
    assert_eq!(shown["received"]["_external_id"], "C-1042");
    assert_eq!(shown["incoming"]["error"], Value::Null);

    // Nothing was asked for the others, which is no error.
    let other = r#"{ "_type": "client.modifie", "email": "claire@example.com" }"#;
    let other = shop.kept(other).await;
    work.run_pending().await.unwrap();
    let shown = event(&recette, &other).await;
    assert_eq!(shown["incoming"]["error"], Value::Null);
    assert_eq!(shown["incoming"]["identifying"], false);
    assert!(shown["received"].get("_external_id").is_none());

    // Each figure of a whole number counts, and what a message kept never changes.
    change(&recette, &made, by("$.total", false)).await;
    let body =
        format!(r#"{{ "_type": "{CREATED}", "numero": "C-1", "total": 900719925474099317 }}"#);
    let precise = shop.kept(&body).await;
    work.run_pending().await.unwrap();
    let shown = event(&recette, &precise).await;
    assert_eq!(shown["received"]["_external_id"], "900719925474099317");
    let shown = event(&recette, &kept).await;
    assert_eq!(shown["received"]["_external_id"], "C-1042");
}

#[sqlx::test(migrations = false)]
async fn joined_fields_are_not_mixed_up(pool: PgPool) {
    let (_, _, recette, work) = ready(&pool).await;
    let (_, shop) = shop(&recette, "Boutique", "[$.boutique, $.numero]", false).await;
    let send = |boutique: &str, numero: &str| {
        json!({ "_type": CREATED, "boutique": boutique, "numero": numero }).to_string()
    };
    let one = shop.kept(&send("A", "BC")).await;
    let other = shop.kept(&send("AB", "C")).await;
    work.run_pending().await.unwrap();
    let one = event(&recette, &one).await;
    let other = event(&recette, &other).await;
    assert_eq!(one["received"]["_external_id"], "A/BC");
    assert_eq!(other["received"]["_external_id"], "AB/C");
}

#[sqlx::test(migrations = false)]
async fn a_short_identifier_is_the_same_everywhere(pool: PgPool) {
    let (norelia, copy, recette, work) = ready(&pool).await;
    let (made, shop) = shop(&recette, "Boutique", "$.numero", true).await;
    let first = shop.kept(&order("C-1042")).await;
    work.run_pending().await.unwrap();
    let held = event(&recette, &first).await["received"].clone();
    assert_eq!(held["_external_id"], short("C-1042"));
    assert_eq!(held["_external_id"].as_str().unwrap().len(), 16);
    assert_eq!(held["_external_id_full"], "C-1042");

    // The program starts again.
    let registry = registry();
    let work = registry.dispatcher(db_of(&pool, &registry).await);
    let second = shop.kept(&order("C-1042")).await;
    work.run_pending().await.unwrap();
    let shown = event(&recette, &second).await;
    assert_eq!(shown["received"]["_external_id"], held["_external_id"]);
    assert_eq!(shown["incoming"]["error"], Value::Null);

    // The setting goes to production with the others, through git.
    let version = ended_batch(&recette).await;
    let claire = &norelia.client;
    let input = json!({ "version": version, "choices": {} });
    claire.ok("POST", &update_of(&copy), input).await;
    let done = ended(claire).await;
    assert_eq!(done["update"]["failure"], Value::Null, "{done}");
    let there = claire.ok("GET", &at(&made, ""), Value::Null).await;
    assert_eq!(there["identifiers"], made["identifiers"]);
    // Nothing came there yet.
    assert_eq!(there["received"], json!([]));
    give(claire, &made, SECRET).await;
    let real = Shop::of(claire, &made, SECRET).await;
    let third = real.kept(&order("C-1042")).await;
    work.run_pending().await.unwrap();
    let shown = event(claire, &third).await;
    assert_eq!(shown["received"]["_external_id"], held["_external_id"]);
}

#[sqlx::test(migrations = false)]
async fn two_originals_with_the_same_short_form_are_told(pool: PgPool) {
    let (_, _, recette, work) = ready(&pool).await;
    let (_, shop) = shop(&recette, "Boutique", "$.numero", true).await;
    let first = shop.kept(&order("C-1")).await;
    work.run_pending().await.unwrap();
    // Nobody finds two such originals: the first one is given another.
    let own = inside(&pool, "Recette").await;
    sqlx::query(r#"UPDATE kernel.incoming SET content = content || '{"_external_id_full": "X"}'"#)
        .execute(&own)
        .await
        .unwrap();
    let before = event(&recette, &first).await;
    let second = shop.kept(&order("C-1")).await;
    work.run_pending().await.unwrap();

    let shown = event(&recette, &second).await;
    let error = json!({ "reason": "identifier_taken", "event_id": first });
    assert_eq!(shown["incoming"]["error"], error);
    // Nothing can take it for the other, which is as it was.
    assert!(shown["received"].get("_external_id").is_none());
    assert_eq!(shown["received"]["_external_id_full"], "C-1");
    assert_eq!(event(&recette, &first).await, before);

    // Another sender has its own.
    let (_, lyon) = self::shop(&recette, "Lyon", "$.numero", true).await;
    let third = lyon.kept(&order("C-1")).await;
    work.run_pending().await.unwrap();
    let shown = event(&recette, &third).await;
    assert_eq!(shown["incoming"]["error"], Value::Null);
    assert_eq!(shown["received"]["_external_id"], short("C-1"));
}

#[sqlx::test(migrations = false)]
async fn a_message_without_identifier_is_kept_with_its_reason(pool: PgPool) {
    let (_, _, recette, work) = ready(&pool).await;
    let (made, shop) = shop(&recette, "Boutique", "$.numero", false).await;
    let long = "9".repeat(201);
    for (expression, number, error) in [
        ("$.numero", "", json!({ "reason": "identifier_empty" })),
        ("$.absent", "C-1", json!({ "reason": "identifier_empty" })),
        (
            "[$.numero, $.absent]",
            "C-1",
            json!({ "reason": "identifier_empty" }),
        ),
        (
            "{ \"a\": $.numero }",
            "C-1",
            json!({ "reason": "identifier_not_simple" }),
        ),
        (
            "$.numero #integer",
            "C-1",
            json!({ "reason": "identifier_data" }),
        ),
        (
            "$.numero",
            &long,
            json!({ "reason": "identifier_too_long", "max": 200 }),
        ),
    ] {
        change(&recette, &made, by(expression, false)).await;
        let kept = shop.kept(&order(number)).await;
        work.run_pending().await.unwrap();
        let shown = event(&recette, &kept).await;
        assert_eq!(shown["incoming"]["error"], error, "{expression}");
        assert_eq!(shown["incoming"]["identifying"], false);
        assert_eq!(shown["received"]["numero"], number);
        assert!(shown["received"].get("_external_id").is_none());
    }
    // What was wrong already is what is told. It is known all the same.
    change(&recette, &made, by("$.boutique", false)).await;
    let wrong = json!({ "_type": CREATED, "boutique": "paris" }).to_string();
    let kept = shop.kept(&wrong).await;
    work.run_pending().await.unwrap();
    let shown = event(&recette, &kept).await;
    assert_eq!(shown["incoming"]["error"]["reason"], "off_contract");
    assert_eq!(shown["received"]["_external_id"], "paris");
}

#[sqlx::test(migrations = false)]
async fn a_message_waits_as_long_as_the_crm_cannot_run_scripts(pool: PgPool) {
    let (_, _, recette, work) = ready(&pool).await;
    let (_, shop) = shop(&recette, "Boutique", "$.numero", false).await;
    let kept = shop.kept(&order("C-7")).await;

    // The same CRM, whose scripts cannot run.
    let broken = crm_app::registry().unwrap();
    let broken = broken.with_scripts(Runner::new("/nowhere"));
    let failing = broken.dispatcher(db_of(&pool, &broken).await);
    failing.run_pending().await.unwrap();
    let shown = event(&recette, &kept).await;
    assert_eq!(shown["incoming"]["identifying"], true);
    assert_eq!(shown["incoming"]["error"], Value::Null);
    // Not again at once.
    work.run_pending().await.unwrap();
    assert_eq!(
        event(&recette, &kept).await["incoming"]["identifying"],
        true
    );
    let own = inside(&pool, "Recette").await;
    let soon: bool = sqlx::query_scalar(
        "SELECT identify_at BETWEEN now() AND now() + interval '1 minute' FROM kernel.incoming",
    )
    .fetch_one(&own)
    .await
    .unwrap();
    assert!(soon);

    sqlx::query("UPDATE kernel.incoming SET identify_at = now()")
        .execute(&own)
        .await
        .unwrap();
    work.run_pending().await.unwrap();
    let shown = event(&recette, &kept).await;
    assert_eq!(shown["received"]["_external_id"], "C-7");
    assert_eq!(shown["incoming"]["identifying"], false);
}

#[sqlx::test(migrations = false)]
async fn several_at_once_are_each_identified_once(pool: PgPool) {
    let (_, _, recette, work) = ready(&pool).await;
    let (_, shop) = shop(&recette, "Boutique", "$.numero", true).await;
    for number in 0..12 {
        shop.kept(&order(&format!("C-{}", number % 4))).await;
    }
    // As two programs would, each in the background.
    let registry = registry();
    let other = registry.dispatcher(db_of(&pool, &registry).await);
    let (one, other) = (work.start(), other.start());
    let own = inside(&pool, "Recette").await;
    let mut left = 12_i64;
    for _ in 0..200 {
        left = sqlx::query_scalar(
            "SELECT count(*) FROM kernel.incoming WHERE identify_at IS NOT NULL",
        )
        .fetch_one(&own)
        .await
        .unwrap();
        if left == 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(left, 0);
    one.stop().await;
    other.stop().await;
    let (distinct, errors): (i64, i64) = sqlx::query_as(
        "SELECT count(DISTINCT content ->> '_external_id'), count(error) FROM kernel.incoming",
    )
    .fetch_one(&own)
    .await
    .unwrap();
    assert_eq!((distinct, errors), (4, 0));
}

#[sqlx::test(migrations = false)]
async fn an_expression_that_cannot_be_used_is_refused(pool: PgPool) {
    let (_, _, recette, _) = ready(&pool).await;
    let made = service(&recette, "Boutique", json!({})).await;
    assert_eq!(made["identifiers"], json!({}));
    let refused = async |changes: Value| {
        let answer = recette
            .send("PUT", &at(&made, ""), with(&made, changes))
            .await;
        (why(&answer), answer.1["error"].clone())
    };
    let (why, error) = refused(by("[\n  $.numero,\n  $.\n]", false)).await;
    assert_eq!(why, refusal(422, "identifiers", "identifier_script"));
    assert_eq!(error["method"], CREATED);
    assert!(error["line"].as_u64().unwrap() >= 3, "{error}");
    assert!(error["column"].as_u64().is_some(), "{error}");
    for changing in ["uuid()", "concat($.numero, now())", "$._event_id"] {
        let (why, _) = refused(by(changing, false)).await;
        assert_eq!(why, refusal(422, "identifiers", "identifier_changes"));
    }
    let (why, _) = refused(by("  ", false)).await;
    assert_eq!(why, refusal(422, "identifiers", "required"));
    let (why, _) = refused(by(&"$".repeat(4001), false)).await;
    assert_eq!(why, refusal(422, "identifiers", "too_long"));
    let unknown = json!({ "commande.payee": { "expression": "$.a", "shorten": false } });
    let (why, _) = refused(json!({ "identifiers": unknown })).await;
    assert_eq!(why, refusal(422, "identifiers", "unknown_method"));
    let now = recette.ok("GET", &at(&made, ""), Value::Null).await;
    assert_eq!(now, made);
}

#[sqlx::test(migrations = false)]
async fn an_identifier_made_from_personal_data_is_personal(pool: PgPool) {
    let (_, _, recette, work) = ready(&pool).await;
    let (made, shop) = shop(&recette, "Boutique", "$.client.email", true).await;
    let personal = |service: &Value| service["identifiers"][CREATED]["personal"].clone();
    assert_eq!(personal(&made), false);
    let body = json!({ "_type": CREATED, "numero": "C-1",
        "client": { "email": "claire.morvan@example.com" } });
    let before = shop.kept(&body.to_string()).await;

    // Marked afterwards, without a word of the identifier.
    let marks = json!({ "personal": { CLIENT: ["email"] } });
    let marked = change(&recette, &made, marks).await;
    assert_eq!(personal(&marked), true);
    assert_eq!(
        marked["identifiers"][CREATED]["expression"],
        "$.client.email"
    );
    let exposed = recette.ok("GET", "/webhooks/exposed", Value::Null).await;
    assert_eq!(personal(&exposed[0]), true);
    let after = shop.kept(&body.to_string()).await;
    work.run_pending().await.unwrap();
    // The short form still names the same person.
    let (before, after) = (
        event(&recette, &before).await,
        event(&recette, &after).await,
    );
    assert_eq!(after["incoming"]["identifier_personal"], true);
    assert_eq!(before["incoming"]["identifier_personal"], false);
    assert_eq!(
        after["received"]["_external_id"],
        before["received"]["_external_id"]
    );

    let plain = change(&recette, &made, by("$.numero", true)).await;
    assert_eq!(personal(&plain), false);
    // Nobody can tell what this one reads.
    let doubtful = change(&recette, &made, by("$..email", true)).await;
    assert_eq!(personal(&doubtful), true);
}

#[sqlx::test(migrations = false)]
async fn an_expression_is_tried_on_the_last_message(pool: PgPool) {
    let (_, _, recette, work) = ready(&pool).await;
    let (made, shop) = shop(&recette, "Boutique", "$.numero", false).await;
    assert_eq!(made["received"], json!([]));
    let attempt = |expression: &str, shorten: bool| json!({ "method": CREATED, "expression": expression, "shorten": shorten });
    let path = at(&made, "/identifier");
    let tried = recette.ok("POST", &path, attempt("$.numero", false)).await;
    let nothing = json!({ "event_id": null, "external_id": null, "external_id_full": null,
        "error": null });
    assert_eq!(tried, nothing);

    shop.kept(&order("C-1")).await;
    let last = shop.kept(&order("C-2")).await;
    work.run_pending().await.unwrap();
    // The screen warns before the way of identifying them changes.
    let now = recette.ok("GET", &at(&made, ""), Value::Null).await;
    assert_eq!(now["received"], json!([CREATED]));
    let tried = recette.ok("POST", &path, attempt("$.numero", true)).await;
    assert_eq!(tried["event_id"], last);
    assert_eq!(tried["external_id"], short("C-2"));
    assert_eq!(tried["external_id_full"], "C-2");
    let tried = recette.ok("POST", &path, attempt("$.absent", false)).await;
    assert_eq!(tried["error"], json!({ "reason": "identifier_empty" }));
    let answer = recette.send("POST", &path, attempt("$.", false)).await;
    assert_eq!(
        why(&answer),
        refusal(422, "identifiers", "identifier_script")
    );
    // Nothing of it stays.
    let shown = event(&recette, &last).await;
    assert_eq!(shown["received"]["_external_id"], "C-2");
    assert_eq!(received(&recette, "").await.len(), 2);
    let gone = format!("{SERVICES}/{}/identifier", uuid::Uuid::now_v7());
    assert_eq!(
        recette.status("POST", &gone, attempt("$.a", false)).await,
        404
    );
}

/// A message as big as one can be still has its identifier.
#[sqlx::test(migrations = false)]
async fn a_big_message_is_identified(pool: PgPool) {
    let (_, _, recette, work) = ready(&pool).await;
    let (_, shop) = shop(&recette, "Boutique", "$.numero", false).await;
    let start = format!(r#"{{"_type":"{CREATED}","numero":"C-1","codes":""#);
    let room = 1024 * 1024 - start.len() - 2;
    let body = format!("{start}{}\"}}", "x".repeat(room));
    let kept = shop.kept(&body).await;
    work.run_pending().await.unwrap();
    let shown = event(&recette, &kept).await;
    assert_eq!(
        shown["received"]["_external_id"], "C-1",
        "{}",
        shown["incoming"]
    );
}
