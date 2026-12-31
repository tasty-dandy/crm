//! Copies that go away, with their database and nothing else.

use crm_kernel::auth;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{BATCH, CLOSE, add_field, locks, norelia, open, schema};
use crate::common::{as_tenant, db, inside};
use crate::copies::{Company, ENVIRONMENTS, awaken, count, named, reason, silent_server};

async fn has_database(pool: &PgPool, name: &Value) -> bool {
    sqlx::query_scalar("SELECT EXISTS (SELECT FROM pg_database WHERE datname = $1)")
        .bind(name.as_str().unwrap())
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Those of the repository, once it is up to date.
async fn branches(norelia: &Company) -> String {
    let check = "/environments/repository/check";
    let checked = norelia.client.ok("POST", check, Value::Null).await;
    assert_eq!(checked["problem"], Value::Null);
    let list = ["branch", "--list", "--format=%(refname:short)"];
    norelia.git.git("norelia", &list).await
}

#[sqlx::test(migrations = false)]
async fn a_copy_goes_away_and_its_versions_stay(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let recette = norelia.copy(norelia.input("Recette")).await;
    let there = norelia.within(&recette);
    open(&there).await;
    let schema = schema(&there).await;
    add_field(&there, &schema, "budget", "Budget", "number").await;
    there.ok("POST", CLOSE, json!({ "name": "Budget" })).await;
    let mut input = norelia.input("Essai");
    input["source_id"] = recette["id"].clone();
    let essai = norelia.copy(input).await;

    // All that a tenant can have of its own.
    let profiles = there.ok("GET", "/profiles", Value::Null).await;
    let invitation = json!({ "email": "bob@example.com", "profile_id": profiles[0]["id"] });
    there.ok("POST", "/users/invitations", invitation).await;
    let id: uuid::Uuid = recette["id"].as_str().unwrap().parse().unwrap();
    let token = auth::create_token(&db, id, "test").await.unwrap();
    auth::set_slug(&db, id, "norelia-tests").await.unwrap();
    open(&there).await;
    add_field(&there, &schema, "perdu", "Perdu", "text").await;

    // Only from the production, and never the production itself.
    let path = |id: &Value| format!("{ENVIRONMENTS}/{}", id.as_str().unwrap());
    assert_eq!(
        claire
            .status("DELETE", &path(&json!(norelia.id)), Value::Null)
            .await,
        404
    );
    for one in [&recette, &essai] {
        let answer = there.status("DELETE", &path(&one["id"]), Value::Null).await;
        assert_eq!(answer, 404);
    }

    assert!(has_database(&pool, &recette["database"]).await);
    let shown = claire
        .ok("DELETE", &path(&recette["id"]), Value::Null)
        .await;
    assert_eq!(named(&shown, "Recette"), Value::Null, "{shown}");
    assert!(!has_database(&pool, &recette["database"]).await);
    // Its branch goes too, and nothing else.
    assert_eq!(branches(&norelia).await, "crm\nnorelia-essai");
    let tags = norelia.git.git("norelia", &["tag"]).await;
    assert_eq!(tags, "v1\nv2");
    assert_eq!(shown["versions"].as_array().unwrap().len(), 2);
    assert_eq!(locks(claire).await.0, true);
    let answer = claire
        .send("DELETE", &path(&recette["id"]), Value::Null)
        .await;
    assert_eq!(answer.0, 404);

    // Nobody is in it any more, and nothing of it is left but its history.
    let answer = there.send("GET", "/accounts", Value::Null).await;
    assert_eq!(reason(&answer), (403, "no_access"));
    let mut program = norelia.within(&recette);
    program.token = token.secret;
    assert_eq!(program.status("GET", "/accounts", Value::Null).await, 401);
    let profile = claire.ok("GET", "/auth/me", Value::Null).await;
    assert!(!profile.to_string().contains("Recette"));
    let mut tx = as_tenant(&pool, id).await;
    for table in ["accesses", "invitations", "api_tokens"] {
        let query = format!("SELECT count(*) FROM system.{table}");
        let left: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(query))
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        assert_eq!(left, 0, "{table}");
    }
    let last: Vec<String> =
        sqlx::query_scalar("SELECT kind FROM system.events ORDER BY id DESC LIMIT 2")
            .fetch_all(&mut *tx)
            .await
            .unwrap();
    assert_eq!(last, ["tenant.deleted", "tenant.closed"]);
    drop(tx);

    // The copy made from it goes on, with the settings that it got there.
    let essai = named(&shown, "Essai");
    assert_eq!(essai["source_id"], recette["id"]);
    assert_eq!(essai["version"]["number"], 2);
    let there = norelia.within(&essai);
    open(&there).await;
    assert_eq!(
        there.send("DELETE", BATCH, Value::Null).await.0.as_u16(),
        204
    );
    // The name is free again.
    let recette = norelia.copy(norelia.input("Recette")).await;
    let all = "crm\nnorelia-essai\nnorelia-recette";
    assert_eq!(branches(&norelia).await, all);

    // A repository that keeps its branches is left as it is, and still works.
    let keep = ["config", "receive.denyDeletes", "true"];
    norelia.git.git("norelia", &keep).await;
    claire
        .ok("DELETE", &path(&recette["id"]), Value::Null)
        .await;
    assert_eq!(branches(&norelia).await, all);
    let waiting: i64 = sqlx::query_scalar("SELECT count(*) FROM system.git_branches_gone")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(waiting, 0);
}

#[sqlx::test(migrations = false)]
async fn a_copy_waits_for_its_server_to_go_away(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let lyon = silent_server(&pool).await;
    awaken(&pool, lyon).await;
    norelia.give(json!([norelia.main, lyon]), 4).await;
    let mut input = norelia.input("Recette");
    input["server_id"] = json!(lyon);
    let copy = norelia.copy(input).await;
    let there = norelia.within(&copy);
    let path = format!("{ENVIRONMENTS}/{}", copy["id"].as_str().unwrap());

    // While another copy is made from it.
    let pretend = |state: &'static str, source: Value| {
        let pool = pool.clone();
        async move {
            let mut tx = pool.begin().await.unwrap();
            sqlx::raw_sql("ALTER TABLE system.tenants DISABLE TRIGGER USER")
                .execute(&mut *tx)
                .await
                .unwrap();
            sqlx::query(
                "UPDATE system.tenants SET state = $1, source_id = $2 WHERE name = 'Autre'",
            )
            .bind(state)
            .bind(source.as_str().map(|id| id.parse::<uuid::Uuid>().unwrap()))
            .execute(&mut *tx)
            .await
            .unwrap();
            sqlx::raw_sql("ALTER TABLE system.tenants ENABLE TRIGGER USER")
                .execute(&mut *tx)
                .await
                .unwrap();
            tx.commit().await.unwrap();
        }
    };
    let other = norelia.copy(norelia.input("Autre")).await;
    pretend("creating", copy["id"].clone()).await;
    let answer = claire.send("DELETE", &path, Value::Null).await;
    assert_eq!(reason(&answer), (409, "copy_in_progress"));
    pretend("open", other["source_id"].clone()).await;

    // Its server does not answer: nobody enters it any more, and it still
    // counts.
    let inside_copy = inside(&pool, "Recette").await;
    assert!(count(&inside_copy, "kernel.members").await > 0);
    sqlx::query("UPDATE system.servers SET port = 1 WHERE id = $1")
        .bind(lyon)
        .execute(&pool)
        .await
        .unwrap();
    let shown = claire.ok("DELETE", &path, Value::Null).await;
    let copy = named(&shown, "Recette");
    assert_eq!(copy["deleting"], true, "{shown}");
    assert_eq!(copy["open"], false);
    assert_ne!(there.status("GET", "/accounts", Value::Null).await, 200);
    assert!(has_database(&pool, &copy["database"]).await);
    let answer = claire
        .send("POST", ENVIRONMENTS, norelia.input("Recette"))
        .await;
    assert_eq!(reason(&answer), (422, "copy_name_taken"));

    // Even with someone connected to it.
    awaken(&pool, lyon).await;
    crm_kernel::finish_deletions(&db).await.unwrap();
    assert!(!has_database(&pool, &copy["database"]).await);
    let shown = claire.ok("GET", ENVIRONMENTS, Value::Null).await;
    assert_eq!(named(&shown, "Recette"), Value::Null);
}
