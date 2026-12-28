//! The industries of the accounts, a tree chosen by each tenant.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, app, client, db};

const INDUSTRIES: &str = "/accounts/industries";

fn named(name: &str, parent: Option<&str>) -> Value {
    json!({ "labels": { "fr": name }, "parent_id": parent })
}

/// Adds an industry and returns its id.
async fn add(client: &Client, name: &str, parent: Option<&str>) -> String {
    let all = client.ok("POST", INDUSTRIES, named(name, parent)).await;
    let all = all.as_array().unwrap();
    let new = |i: &&Value| i["labels"]["fr"] == name && i["parent_id"].as_str() == parent;
    all.iter().find(new).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Names of those of a parent, in order.
async fn below(client: &Client, parent: Option<&str>) -> Vec<String> {
    let all = client.ok("GET", INDUSTRIES, Value::Null).await;
    let all = all.as_array().unwrap().iter();
    all.filter(|i| i["parent_id"].as_str() == parent)
        .map(|i| i["labels"]["fr"].as_str().unwrap().to_owned())
        .collect()
}

fn account(name: &str, industry: Option<&str>) -> Value {
    json!({ "name": name, "status": "prospect", "industry_id": industry })
}

#[sqlx::test(migrations = false)]
async fn a_tree_of_its_own(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let one = client(&db, &app, "One").await;
    let two = client(&db, &app, "Two").await;
    let shops = add(&one, "Commerce", None).await;
    let builders = add(&one, "Bâtiment", None).await;
    let bars = add(&one, "Bar", Some(&shops)).await;
    add(&one, "Autre", Some(&shops)).await;
    // The same name can be elsewhere in the tree, not twice in one place.
    add(&one, "Autre", Some(&builders)).await;
    let twice = named("AUTRE ", Some(&shops));
    assert_eq!(one.status("POST", INDUSTRIES, twice).await, 409);
    assert_eq!(one.status("POST", INDUSTRIES, named(" ", None)).await, 422);
    assert!(below(&two, None).await.is_empty());
    let theirs = named("Bar", Some(&shops));
    assert_eq!(two.status("POST", INDUSTRIES, theirs).await, 422);
    assert_eq!(
        two.status("POST", "/accounts", account("A", Some(&bars)))
            .await,
        422
    );

    let order = format!("{INDUSTRIES}/order");
    let swapped = json!({ "parent_id": null, "industries": [builders, shops] });
    one.ok("PUT", &order, swapped).await;
    assert_eq!(below(&one, None).await, ["Bâtiment", "Commerce"]);
    let stale = json!({ "parent_id": null, "industries": [builders, bars] });
    assert_eq!(one.status("PUT", &order, stale).await, 409);

    // Moved with what is below it, but never into itself.
    let shops_path = format!("{INDUSTRIES}/{shops}");
    for inside in [&shops, &bars] {
        let moved = named("Commerce", Some(inside));
        assert_eq!(one.status("PUT", &shops_path, moved).await, 422);
    }
    one.ok("PUT", &shops_path, named("Commerces", Some(&builders)))
        .await;
    assert_eq!(below(&one, None).await, ["Bâtiment"]);
    assert_eq!(below(&one, Some(&builders)).await, ["Autre", "Commerces"]);
    assert_eq!(below(&one, Some(&shops)).await, ["Bar", "Autre"]);

    // Five levels at most, also when moving.
    let four = add(&one, "4", Some(&bars)).await;
    let five = add(&one, "5", Some(&four)).await;
    let six = named("6", Some(&five));
    assert_eq!(one.status("POST", INDUSTRIES, six).await, 422);
    let root = add(&one, "Racine", None).await;
    let deeper = named("Bâtiment", Some(&root));
    let path = format!("{INDUSTRIES}/{builders}");
    assert_eq!(one.status("PUT", &path, deeper).await, 422);
}

#[sqlx::test(migrations = false)]
async fn accounts_have_an_industry(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let shops = add(&client, "Commerce", None).await;
    let bars = add(&client, "Bar", Some(&shops)).await;
    let other = add(&client, "Bâtiment", None).await;
    let kept = client
        .ok("POST", "/accounts", account("A", Some(&bars)))
        .await;
    client
        .ok("POST", "/accounts", account("B", Some(&shops)))
        .await;
    client.create("C", None).await;

    // A whole branch at once.
    for (industry, total) in [(&shops, 2), (&bars, 1), (&other, 0)] {
        let found = client
            .get(&format!("/accounts?industry_id={industry}"))
            .await;
        assert_eq!(found.1["total"], total);
    }

    let path = |id: &str| format!("{INDUSTRIES}/{id}");
    for used in [&shops, &bars] {
        assert_eq!(client.status("DELETE", &path(used), Value::Null).await, 409);
    }
    client.ok("DELETE", &path(&other), Value::Null).await;

    // Archived with what is below it: kept by the accounts, no longer given.
    client
        .ok("POST", &format!("{}/archive", path(&shops)), Value::Null)
        .await;
    for industry in [&shops, &bars] {
        let refused = account("D", Some(industry));
        assert_eq!(client.status("POST", "/accounts", refused).await, 422);
    }
    let under = named("Hôtel", Some(&bars));
    assert_eq!(client.status("POST", INDUSTRIES, under).await, 422);
    let saved = format!("/accounts/{}", kept["id"].as_str().unwrap());
    let renamed = json!({ "version": 1, "account": account("A2", Some(&bars)) });
    client.ok("PUT", &saved, renamed).await;
    client
        .ok("POST", &format!("{}/restore", path(&shops)), Value::Null)
        .await;
    client
        .ok("POST", "/accounts", account("D", Some(&bars)))
        .await;
}
