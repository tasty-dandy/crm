//! Who changes a view that programs read is told before, and goes on if they want to.

use std::time::Duration;

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::api_keys::{key, profile};
use crate::backups::join_as;
use crate::common::{Client, db, inside};
use crate::modules::{refusal, why};
use crate::objects::{field, id, ready, schema_of};
use crate::removal::{SALES, ended_batch};
use crate::updates::update_of;
use crate::views::{PAGES, arranged, list, program, read};

const PAGE: &str = "/widgets/pages/sales/follow_up";
const VIEW: &str = "sales.follow_up.list";
const DEALS: &str = "/schemas/modules/sales/objects/deal";
const SEEN: [&str; 2] = ["m_sales:deal.read", "m_sales:page:follow_up.read"];

/// A page in the menu, with a list of opportunities that shows all they have. Gives the
/// last of their properties.
async fn with_view(recette: &Client) -> Value {
    let fields = schema_of(recette, "m_sales.deal").await;
    let mut last = Value::Null;
    for (key, label) in [("amount", "Montant"), ("sector", "Secteur")] {
        let field = field(key, label, "text");
        last = recette.ok("POST", &fields, field).await;
    }
    let page = json!({ "key": "follow_up", "labels": { "fr": "Suivi" } });
    recette.ok("POST", PAGES, page).await;
    change(
        recette,
        json!({ "in_menu": true }),
        json!([list("list", None)]),
    )
    .await;
    last
}

async fn change(client: &Client, more: Value, content: Value) {
    let input = arranged(client, "follow_up", more, content).await;
    client.ok("PUT", PAGE, input).await;
}

/// Reads the view, and waits until this is noted for that many connections.
async fn note(pool: &PgPool, tenant: &str, program: &Client, count: i64) {
    read(program, &format!("/{VIEW}/records")).await;
    let inside = inside(pool, tenant).await;
    for _ in 0..100 {
        let noted: i64 = sqlx::query_scalar("SELECT count(*) FROM kernel.connection_views")
            .fetch_one(&inside)
            .await
            .unwrap();
        if noted == count {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the reading is not noted");
}

/// What is told of the only view that changes.
fn told(answer: (axum::http::StatusCode, Value)) -> Value {
    assert_eq!(why(&answer), refusal(409, "-", "views_read"));
    let views = answer.1["error"]["views"].as_array().unwrap();
    assert_eq!(views.len(), 1, "{views:?}");
    assert_eq!(views[0]["name"], VIEW);
    views[0].clone()
}

fn column(label: &str) -> Value {
    json!({ "kind": "column", "labels": { "fr": label } })
}

#[sqlx::test(migrations = false)]
async fn who_changes_a_view_is_told_who_reads_it(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    with_view(&recette).await;
    let site = program(&recette, &SEEN).await;
    let all = profile(&recette, "Agent", &SEEN).await;
    let (agent, agents) = key(&recette, "Claude", &all).await;

    let amount = || json!([list("list", Some(json!(["amount"])))]);
    let less = async |client: &Client| {
        let input = arranged(client, "follow_up", json!({}), amount()).await;
        client.send("PUT", PAGE, input).await
    };
    // Nobody read it: nothing is told, and all of it can come back.
    assert!(less(&recette).await.0.is_success());
    change(&recette, json!({}), json!([list("list", None)])).await;

    note(&pool, "Recette", &site, 1).await;
    note(&pool, "Recette", &agent, 2).await;
    let view = told(less(&recette).await);
    assert_eq!(view["labels"], json!({ "fr": "Suivi" }));
    let losses = view["losses"].as_array().unwrap();
    assert_eq!(losses[0], column("Secteur"));
    let others: Vec<_> = losses[1..].iter().map(|one| &one["labels"]["fr"]).collect();
    assert_eq!(others, ["Responsable", "Créée le", "Modifiée le"]);
    assert_eq!(view["count"], 2);
    let first = &view["connections"][0];
    let expected = json!({ "id": agents["id"], "name": "Claude", "kind": "key",
                           "owner": "Claire", "days": 0 });
    assert_eq!(first, &expected);
    // It was not saved.
    let shown = read(&site, &format!("/{VIEW}")).await;
    assert_eq!(shown["columns"].as_array().unwrap().len(), 6);

    // Without the right to manage them, only how many there are.
    let role = json!({ "name": "Widgets", "permissions": ["schemas.create_modules"] });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(&recette, "hugo", &role["id"]).await;
    let view = told(less(&hugo).await);
    assert_eq!(
        (&view["count"], &view["connections"]),
        (&json!(2), &Value::Null)
    );

    // What is cut off does not count, nor what did not come back for a month.
    let cut = format!("/connections/{}", id(&agents));
    recette.ok("DELETE", &cut, Value::Null).await;
    let view = told(less(&recette).await);
    assert_eq!(view["connections"][0]["name"], "Site web");
    let inside = inside(&pool, "Recette").await;
    let age = async |days: i32| {
        sqlx::query(
            "UPDATE kernel.connection_views SET last_day =
                 (now() AT TIME ZONE (SELECT timezone FROM kernel.settings))::date - $1",
        )
        .bind(days)
        .execute(&inside)
        .await
        .unwrap();
    };
    age(3).await;
    assert_eq!(told(less(&recette).await)["connections"][0]["days"], 3);
    age(31).await;
    assert!(less(&recette).await.0.is_success());
}

#[sqlx::test(migrations = false)]
async fn only_what_takes_something_away_is_told(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let sector = with_view(&recette).await;
    let site = program(&recette, &SEEN).await;
    note(&pool, "Recette", &site, 1).await;

    // More, in another order, with another name or elsewhere in the menu.
    let fields = schema_of(&recette, "m_sales.deal").await;
    recette
        .ok("POST", &fields, field("city", "Ville", "text"))
        .await;
    let moved = json!([
        "record.updated_at",
        "sector",
        "amount",
        "city",
        "record.assigned_user_id",
        "record.created_at"
    ]);
    let renamed = json!({ "labels": { "fr": "Affaires" }, "follows": "account" });
    change(&recette, renamed, json!([list("list", Some(moved))])).await;

    // Each way to take it away.
    let keep = || {
        json!([list(
            "list",
            Some(json!([
                "sector",
                "record.updated_at",
                "amount",
                "city",
                "record.assigned_user_id",
                "record.created_at"
            ]))
        )])
    };
    for (more, content, expected) in [
        (
            json!({ "in_menu": false }),
            keep(),
            json!({ "kind": "menu" }),
        ),
        (json!({}), json!([]), json!({ "kind": "list" })),
    ] {
        let input = arranged(&recette, "follow_up", more, content).await;
        let view = told(recette.send("PUT", PAGE, input).await);
        assert_eq!(view["losses"], json!([expected]));
    }
    let sector = format!("{fields}/{}/archive", id(&sector));
    let view = told(recette.send("POST", &sector, Value::Null).await);
    assert_eq!(view["losses"], json!([column("Secteur")]));
    let view = told(recette.send("DELETE", PAGE, Value::Null).await);
    assert_eq!(view["losses"], json!([{ "kind": "page" }]));
    let view = told(recette.send("DELETE", DEALS, Value::Null).await);
    assert_eq!(view["losses"][0]["kind"], "object");
    assert_eq!(view["losses"][0]["labels"]["fr"], "Opportunité");
    let view = told(recette.send("DELETE", SALES, Value::Null).await);
    assert_eq!(view["losses"][0]["kind"], "module");
    assert_eq!(view["losses"][0]["labels"]["fr"], "Ventes");

    // Nothing of it was done, until it is accepted.
    read(&site, &format!("/{VIEW}")).await;
    recette.accept("DELETE", PAGE, Value::Null).await;
    let answer = site.get(&format!("/v1/views/{VIEW}")).await;
    assert_eq!(why(&answer), refusal(404, "view", "unknown_view"));
}

#[sqlx::test(migrations = false)]
async fn the_production_is_told_with_its_own_connections(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let claire = &norelia.client;
    with_view(&recette).await;
    let update = update_of(&copy);
    let apply = async || {
        let version = ended_batch(&recette).await;
        let shown = claire.ok("GET", &update, Value::Null).await;
        (shown, json!({ "version": version, "choices": {} }))
    };
    let (shown, input) = apply().await;
    assert_eq!(shown["views"], json!([]));
    claire.ok("POST", &update, input).await;
    let done = crate::updates::ended(claire).await;
    assert_eq!(done["update"]["failure"], Value::Null, "{done}");

    let site = program(claire, &SEEN).await;
    note(&pool, "Norélia", &site, 1).await;
    crate::batches::open(&recette).await;
    // Nobody reads it in the copy.
    change(
        &recette,
        json!({ "in_menu": false }),
        json!([list("list", None)]),
    )
    .await;
    let (shown, input) = apply().await;
    let view = &shown["views"][0];
    assert_eq!((&view["name"], &view["count"]), (&json!(VIEW), &json!(1)));
    assert_eq!(view["losses"], json!([{ "kind": "menu" }]));
    assert_eq!(view["connections"][0]["name"], "Site web");
    // It is told, and never prevents it.
    claire.ok("POST", &update, input).await;
    let done = crate::updates::ended(claire).await;
    assert_eq!(done["update"]["failure"], Value::Null, "{done}");
    let answer = site.get(&format!("/v1/views/{VIEW}")).await;
    assert_eq!(why(&answer), refusal(404, "view", "unknown_view"));
}
