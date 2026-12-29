//! The git repository of a tenant, where the versions of its settings go.

use axum::Router;
use crm_kernel::Db;
use crm_kernel::auth::{Oidc, OidcConfig};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{app, app_with, client, db, secret_key};
use crate::git::{GitService, KEY, READER};

const REPOSITORY: &str = "/environments/repository";
const CHECK: &str = "/environments/repository/check";

/// Can reach a git service on this machine.
fn local(db: &Db) -> Router {
    let config = OidcConfig {
        public_url: "https://crm.example.com".to_owned(),
        secret_key: secret_key(),
        allow_private_network: true,
    };
    app_with(db, Oidc::new(config).unwrap())
}

#[sqlx::test(migrations = false)]
async fn a_repository_is_linked_once_the_crm_can_write_there(pool: PgPool) {
    let db = db(&pool).await;
    let app = local(&db);
    let client = client(&db, &app, "Tenant").await;
    let git = GitService::start().await;
    let url = git.repository("norelia").await;

    let shown = client.ok("GET", "/environments", Value::Null).await;
    assert_eq!(shown["repository"], Value::Null);
    assert!(!shown["connection"].as_str().unwrap().is_empty());
    assert_eq!(client.status("POST", CHECK, Value::Null).await, 404);

    let nobody = "http://127.0.0.1:1/crm".to_owned();
    for (url, key, field, reason) in [
        (&url, json!(null), "key", "required"),
        (&url, json!("wrong"), "key", "repository_key_refused"),
        (&url, json!(READER), "key", "repository_read_only"),
        (
            &format!("{}/none", git.address),
            json!(KEY),
            "url",
            "repository_not_found",
        ),
        (
            &"ssh://git@example.com/crm".to_owned(),
            json!(KEY),
            "url",
            "repository_address",
        ),
        (&nobody, json!(KEY), "url", "repository_unreachable"),
    ] {
        let input = json!({ "url": url, "username": null, "key": key });
        let (status, body) = client.send("PUT", REPOSITORY, input).await;
        assert_eq!(
            (status.as_u16(), &body["error"]["reason"]),
            (422, &json!(reason)),
            "{body}"
        );
        assert_eq!(body["error"]["field"], field);
    }
    let shown = client.ok("GET", "/environments", Value::Null).await;
    assert_eq!(shown["repository"], Value::Null);

    // The address kept is the one that answers.
    let input = json!({ "url": url, "username": " ", "key": KEY });
    let linked = client.ok("PUT", REPOSITORY, input).await;
    assert_eq!(linked["url"], format!("{url}.git"));
    assert_eq!(linked["problem"], Value::Null);
    let shown = client.ok("GET", "/environments", Value::Null).await;
    assert_eq!(shown["repository"], linked);

    // The key is nowhere to be read.
    assert!(!shown.to_string().contains(KEY));
    let stored: Vec<Vec<u8>> = {
        let id: uuid::Uuid = sqlx::query_scalar("SELECT id FROM system.tenants")
            .fetch_one(&pool)
            .await
            .unwrap();
        let mut tx = crate::common::as_tenant(&pool, id).await;
        sqlx::query_scalar("SELECT access_key FROM system.git_repository_keys")
            .fetch_all(&mut *tx)
            .await
            .unwrap()
    };
    assert_eq!(stored.len(), 1);
    assert!(!stored[0].windows(KEY.len()).any(|w| w == KEY.as_bytes()));

    // It expires: said, and the rest goes on.
    *git.key.lock().unwrap() = "new".to_owned();
    let checked = client.ok("POST", CHECK, Value::Null).await;
    assert_eq!(
        checked["problem"],
        json!({ "reason": "repository_key_refused" })
    );
    let input = json!({ "url": linked["url"], "username": null, "key": "new" });
    let changed = client.ok("PUT", REPOSITORY, input).await;
    assert_eq!(changed["problem"], Value::Null);
    // The key stays when it is not typed again.
    let input = json!({ "url": linked["url"], "username": null, "key": null });
    client.ok("PUT", REPOSITORY, input).await;
    let checked = client.ok("POST", CHECK, Value::Null).await;
    assert_eq!(checked["problem"], Value::Null);

    // It never goes to an address it was not given for.
    let input = json!({ "url": git.repository("other").await, "username": null, "key": null });
    let (_, body) = client.send("PUT", REPOSITORY, input).await;
    assert_eq!(body["error"]["reason"], "repository_key_needed");

    let events = client
        .ok("GET", "/events?object=git_repository", Value::Null)
        .await;
    let kinds: Vec<_> = events
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["event"].clone())
        .collect();
    assert_eq!(kinds.last(), Some(&json!("git_repository.linked")));
    assert!(!events.to_string().contains(KEY));
}

#[sqlx::test(migrations = false)]
async fn a_repository_belongs_to_one_tenant(pool: PgPool) {
    let db = db(&pool).await;
    let app = local(&db);
    let git = GitService::start().await;
    let first = client(&db, &app, "First").await;
    let second = client(&db, &app, "Second").await;
    let input = |url: &str| json!({ "url": url, "username": null, "key": KEY });

    let url = git.repository("shared").await;
    first.ok("PUT", REPOSITORY, input(&url)).await;
    for url in [&url, &format!("{url}.git")] {
        let (status, body) = second.send("PUT", REPOSITORY, input(url)).await;
        assert_eq!(
            (status.as_u16(), &body["error"]["reason"]),
            (409, &json!("repository_used"))
        );
    }

    // Settings of someone else, that this CRM never heard of.
    for (name, reference) in [("branch", "refs/heads/crm"), ("tag", "refs/tags/v3")] {
        let url = git.repository(name).await;
        let tree = git
            .git(name, &["hash-object", "-t", "tree", "-w", "/dev/null"])
            .await;
        let commit = git.git(name, &["commit-tree", &tree, "-m", "x"]).await;
        git.git(name, &["update-ref", "refs/heads/main", &commit])
            .await;
        git.git(name, &["update-ref", reference, &commit]).await;
        let (status, body) = second.send("PUT", REPOSITORY, input(&url)).await;
        assert_eq!(
            (status.as_u16(), &body["error"]["reason"]),
            (409, &json!("repository_used"))
        );
    }
    let shown = second.ok("GET", "/environments", Value::Null).await;
    assert_eq!(shown["repository"], Value::Null);
}

#[sqlx::test(migrations = false)]
async fn the_network_of_the_server_stays_out_of_reach(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let git = GitService::start().await;
    let url = git.repository("norelia").await;
    for (url, reason) in [
        (url, "repository_address"),
        ("https://127.0.0.1/crm".to_owned(), "repository_address"),
        (
            "https://localhost:1/crm".to_owned(),
            "repository_unreachable",
        ),
    ] {
        let input = json!({ "url": url, "username": null, "key": KEY });
        let (_, body) = client.send("PUT", REPOSITORY, input).await;
        assert_eq!(body["error"]["reason"], reason, "{url}");
    }
}
