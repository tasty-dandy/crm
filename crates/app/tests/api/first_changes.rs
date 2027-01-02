//! The first change of the settings of a copy starts a batch by itself.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join_as;
use crate::batches::{BATCH, CLOSE, add_field, locks, norelia, open, schema, settings};
use crate::common::{Client, db};
use crate::copies::{Company, ENVIRONMENTS, named, reason};

/// What everyone is told of the settings of a copy.
pub async fn standing(client: &Client) -> Value {
    let path = format!("/auth/access/{}", client.tenant.as_ref().unwrap());
    client.ok("GET", &path, Value::Null).await["copy"].clone()
}

/// Number of the version, how many changes since, and whether a version can be made of them.
async fn told(client: &Client) -> (i64, i64, bool) {
    let copy = standing(client).await;
    (
        copy["version"].as_i64().unwrap(),
        copy["changes"].as_i64().unwrap(),
        copy["save"]["key"] == "save_version",
    )
}

async fn copied(norelia: &Company, name: &str) -> Client {
    norelia.within(&norelia.copy(norelia.input(name)).await)
}

/// How many there ever were in the copies of Norélia.
async fn batches(pool: &PgPool, norelia: &Company) -> i64 {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("SELECT set_config('app.tenant_id', $1, true)")
        .bind(norelia.id.to_string())
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query_scalar("SELECT count(*) FROM system.settings_batches")
        .fetch_one(&mut *tx)
        .await
        .unwrap()
}

async fn close(client: &Client, name: &str) -> Value {
    client.ok("POST", CLOSE, json!({ "name": name })).await["number"].clone()
}

#[sqlx::test(migrations = false)]
async fn the_first_change_that_is_saved_starts_a_batch(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let recette = copied(&norelia, "Recette").await;
    let first = told(&recette).await;
    assert_eq!((first.1, first.2), (0, false));
    assert_eq!(standing(&norelia.client).await, Value::Null);

    // Nothing is locked, and looking opens nothing.
    settings(&recette).await;
    assert_eq!(locks(&recette).await, (json!(false), json!(false)));
    // Nor does what is refused.
    let role = json!({ "name": "Ventes", "permissions": ["accounts.write"] });
    let twice = json!({ "name": "Membre", "permissions": ["nobody.knows"] });
    let answer = recette.send("POST", "/roles", twice).await;
    assert!(answer.0.is_client_error(), "{}", answer.1);
    assert_eq!(batches(&pool, &norelia).await, 0);
    assert_eq!(locks(&recette).await, (json!(false), json!(false)));

    let sales = recette.ok("POST", "/roles", role.clone()).await;
    assert_eq!(told(&recette).await, (first.0, 1, true));
    assert_eq!(locks(&recette).await, (json!(false), json!(true)));
    let shown = recette.ok("GET", BATCH, Value::Null).await;
    assert_eq!(shown["opening"]["author"], "Claire");
    let schema = schema(&recette).await;
    add_field(&recette, &schema, "priority", "Priorité", "text").await;
    assert_eq!(told(&recette).await, (first.0, 2, true));
    assert_eq!(batches(&pool, &norelia).await, 1);

    // Someone without the right sees how many there are.
    let roles = recette.ok("GET", "/roles", Value::Null).await;
    let roles = roles.as_array().unwrap().iter();
    let member = roles.clone().find(|role| role["is_default"] == true);
    let hugo = join_as(&recette, "hugo", &member.unwrap()["id"]).await;
    // Their profile is a setting too.
    assert_eq!(told(&hugo).await, (first.0, 3, false));
    assert_eq!(told(&recette).await, (first.0, 3, true));

    // Saved, the next change starts again from the new version, without a word.
    assert_eq!(close(&recette, "Ventes").await, first.0 + 1);
    assert_eq!(told(&recette).await, (first.0 + 1, 0, false));
    add_field(&recette, &schema, "floor", "Étage", "text").await;
    assert_eq!(told(&recette).await, (first.0 + 1, 1, true));
    assert_eq!(batches(&pool, &norelia).await, 2);
    recette.ok("DELETE", BATCH, Value::Null).await;

    // Undone by hand, nothing changed any more, and another copy can start.
    let path = format!("/roles/{}", sales["id"].as_str().unwrap());
    let roles = recette.ok("GET", "/roles", Value::Null).await;
    let roles = roles.as_array().unwrap().iter();
    let now = roles.clone().find(|role| role["id"] == sales["id"]);
    let other = json!({ "name": "Commerce", "permissions": ["accounts.write"] });
    let version = now.unwrap()["version"].clone();
    let changed = recette
        .ok("PUT", &format!("{path}?version={version}"), other)
        .await;
    assert_eq!(told(&recette).await.1, 1);
    let version = changed["version"].clone();
    recette
        .ok("PUT", &format!("{path}?version={version}"), role)
        .await;
    assert_eq!(told(&recette).await, (first.0 + 1, 0, false));
    assert_eq!(locks(&recette).await, (json!(false), json!(false)));
}

#[sqlx::test(migrations = false)]
async fn two_people_start_a_single_batch(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let recette = copied(&norelia, "Recette").await;
    let role = |name: &str| json!({ "name": name, "permissions": ["accounts.write"] });
    let (one, two, three, four) = tokio::join!(
        recette.send("POST", "/roles", role("Ventes")),
        recette.send("POST", "/roles", role("Achats")),
        recette.send("POST", "/roles", role("Stocks")),
        recette.send("POST", BATCH, Value::Null),
    );
    for answer in [one, two, three, four] {
        assert!(answer.0.is_success(), "{} {}", answer.0, answer.1);
    }
    assert_eq!(told(&recette).await.1, 3);
    assert_eq!(batches(&pool, &norelia).await, 1);
}

#[sqlx::test(migrations = false)]
async fn what_is_in_the_way_is_told_before_any_change(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let (recette, paul) = (
        copied(&norelia, "Recette").await,
        copied(&norelia, "Essais de Paul").await,
    );
    let role = json!({ "name": "Ventes", "permissions": ["accounts.write"] });
    let account = json!({ "name": "Forges", "status": "customer", "extended": {} });
    paul.ok("POST", "/roles", role.clone()).await;

    let obstacle = standing(&recette).await["obstacle"].clone();
    assert_eq!(obstacle["reason"], "other_batch_open");
    assert_eq!(obstacle["environment"], "Essais de Paul");
    assert!(obstacle["since"].is_string());
    assert_eq!(locks(&recette).await, (json!(true), json!(false)));
    let guards = recette.ok("GET", "/guards/actions", Value::Null).await;
    for action in guards.as_array().unwrap() {
        assert_eq!(action["off"], obstacle);
    }
    let answer = recette.send("POST", "/roles", role.clone()).await;
    assert_eq!(answer.0, StatusCode::CONFLICT);
    assert_eq!(reason(&answer), (409, "other_batch_open"));
    assert_eq!(answer.1["error"]["environment"], "Essais de Paul");
    recette.ok("POST", "/accounts", account).await;

    // Once there is a version there, this copy is behind.
    let number = close(&paul, "Ventes").await;
    let obstacle = standing(&recette).await["obstacle"].clone();
    assert_eq!(
        obstacle,
        json!({ "reason": "copy_behind", "version": number })
    );
    let answer = recette.send("POST", "/roles", role.clone()).await;
    assert_eq!(reason(&answer), (409, "copy_behind"));
    assert_eq!(batches(&pool, &norelia).await, 1);
    recette
        .ok("POST", "/environments/version", Value::Null)
        .await;
    for left in (0..100).rev() {
        if standing(&recette).await["version"] == number {
            break;
        }
        assert!(left > 0, "the copy never has the last version");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let other = json!({ "name": "Achats", "permissions": ["accounts.write"] });
    recette.ok("POST", "/roles", other).await;

    // The production only changes in its copies.
    let answer = norelia.client.send("POST", "/roles", role).await;
    assert_eq!(reason(&answer), (409, "settings_locked"));
    let all = norelia.client.ok("GET", ENVIRONMENTS, Value::Null).await;
    assert!(named(&all, "Recette")["batch"].is_object());
    // Saying it before is still possible.
    open(&recette).await;
}
