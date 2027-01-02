//! The git repository of a tenant, where the versions of its settings go.

use axum::Router;
use crm_kernel::Db;
use crm_kernel::auth::{Oidc, OidcConfig};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{app, app_with, client, db, inside, secret_key};
use crate::git::{GitService, KEY, READER, Trouble};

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
    assert!(
        !shown["environments"][0]["connection"]
            .as_str()
            .unwrap()
            .is_empty()
    );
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
    assert_eq!(changed["key_expires_on"], Value::Null);
    // The key stays when it is not typed again, and its last day is kept.
    let input = json!({
        "url": linked["url"], "username": null, "key": null, "key_expires_on": "2027-01-30",
    });
    client.ok("PUT", REPOSITORY, input).await;
    let checked = client.ok("POST", CHECK, Value::Null).await;
    assert_eq!(checked["problem"], Value::Null);
    assert_eq!(checked["key_expires_on"], "2027-01-30");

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
    for (name, reference, reason) in [
        ("branch", "refs/heads/crm", "repository_branch_used"),
        ("tag", "refs/tags/v3", "repository_used"),
    ] {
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
            (409, &json!(reason))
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

/// Files of a version, by path.
async fn files(git: &GitService, name: &str, version: &str) -> Vec<(String, String)> {
    let paths = git
        .git(name, &["ls-tree", "-r", "--name-only", version])
        .await;
    let mut files = Vec::new();
    for path in paths.lines() {
        let content = git.git(name, &["show", &format!("{version}:{path}")]).await;
        files.push((path.to_owned(), content));
    }
    files
}

#[sqlx::test(migrations = false)]
async fn the_settings_are_kept_as_a_first_version(pool: PgPool) {
    let db = db(&pool).await;
    let app = local(&db);
    let git = GitService::start().await;
    let norelia = client(&db, &app, "Norelia").await;

    let label = r#"L'"effectif" \ réel; -- $1"#;
    let schema = norelia
        .ok("PUT", "/schemas/tables/accounts", Value::Null)
        .await;
    let fields = format!("/schemas/{}/fields", schema["id"].as_str().unwrap());
    for (key, label, kind, multiple) in [
        ("headcount", label, "number", false),
        ("tags", "Mots", "text", true),
        ("billing", "Détails", "object", false),
    ] {
        let field =
            json!({ "key": key, "labels": { "fr": label }, "type": kind, "multiple": multiple });
        norelia.ok("POST", &fields, field).await;
    }
    let role = json!({ "name": "Ventes", "permissions": ["accounts.read"] });
    norelia.ok("POST", "/roles", role).await;
    let headcount = json!([{ "type": "information", "key": "extended.headcount" }]);
    let widget = json!({ "labels": { "fr": "Effectif" }, "component": "number", "object": "account",
                         "definition": { "places": { "value": headcount } } });
    norelia.ok("POST", "/widgets", widget).await;
    let placed = json!([{ "type": "widget", "key": "effectif", "widget": "effectif" }]);
    let section =
        json!({ "key": "top", "width": "full", "arrangement": "left", "content": placed });
    let layout = json!({ "version": null, "sections": [section] });
    norelia
        .ok("PUT", "/widgets/screens/account/layout", layout)
        .await;
    let parent = json!({ "labels": { "fr": "Industrie" }, "parent_id": null });
    let parent = norelia.ok("POST", "/accounts/industries", parent).await;
    let child = json!({ "labels": { "fr": "Acier" }, "parent_id": parent["id"] });
    norelia.ok("POST", "/accounts/industries", child).await;
    norelia.create("Aciéries Durand", None).await;

    let url = git.repository("norelia").await;
    let input = |url: &str| json!({ "url": url, "username": null, "key": KEY });
    norelia.ok("PUT", REPOSITORY, input(&url)).await;
    let shown = norelia.ok("GET", "/environments", Value::Null).await;
    assert_eq!(shown["environments"][0]["version"]["number"], 1);
    assert_eq!(shown["environments"][0]["version"]["name"], Value::Null);
    assert_eq!(shown["environments"][0]["version"]["sent"], true);
    assert_eq!(shown["repository"]["problem"], Value::Null);
    git.git("norelia", &["fsck", "--strict"]).await;
    let log = git
        .git("norelia", &["log", "--format=%D|%an|%s", "crm"])
        .await;
    assert_eq!(log, "tag: v1, crm|CRM|v1");

    let kept = files(&git, "norelia", "v1").await;
    let paths: Vec<_> = kept.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(
        paths[..28],
        [
            "crm.json",
            "settings/feed.exposed_objects.json",
            "settings/feed.views.json",
            "settings/guards.guards.json",
            "settings/kernel.profiles.json",
            "settings/kernel.roles.json",
            "settings/kernel.settings.json",
            "settings/kernel.teams.json",
            "settings/presets.presets.json",
            "settings/presets.profile_presets.json",
            "settings/refusals.rules.json",
            "settings/schemas.duplicate_rules.json",
            "settings/schemas.fields.json",
            "settings/schemas.list_values.json",
            "settings/schemas.lists.json",
            "settings/schemas.norms.json",
            "settings/schemas.personal_fields.json",
            "settings/schemas.schemas.json",
            "settings/services.categories.json",
            "settings/services.fills.json",
            "settings/territories.grid.json",
            "settings/webhooks.contracts.json",
            "settings/webhooks.former_keys.json",
            "settings/webhooks.limits.json",
            "settings/webhooks.services.json",
            "settings/webhooks.versions.json",
            "settings/widgets.layouts.json",
            "settings/widgets.widgets.json",
        ]
    );
    assert_eq!(paths.len(), 28);
    let all = kept
        .iter()
        .map(|(_, text)| text.as_str())
        .collect::<String>();
    for private in ["Durand", "Norelia", "@", KEY] {
        assert!(!all.contains(private), "{private}");
    }

    // The file alone gives the same settings to a new database.
    let copy = client(&db, &app, "Copy").await;
    let (path, migration) = kept.last().unwrap();
    assert!(path.starts_with("supabase/migrations/20") && path.ends_with("_v1.sql"));
    let database = inside(&pool, "Copy").await;
    // Its first administrator holds a profile that goes away.
    let mut tx = database.begin().await.unwrap();
    let admin = r#"SELECT id FROM jsonb_to_recordset($1) r (id uuid, builtin text) WHERE builtin = 'admin'"#;
    let profiles = kept
        .iter()
        .find(|(path, _)| path == "settings/kernel.profiles.json");
    let profiles: Value = serde_json::from_str(&profiles.unwrap().1).unwrap();
    let admin: uuid::Uuid = sqlx::query_scalar(admin)
        .bind(profiles)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(migration.clone()))
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("UPDATE kernel.members SET profile_id = $1")
        .bind(admin)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let url = git.repository("copy").await;
    copy.ok("PUT", REPOSITORY, input(&url)).await;
    let copied = files(&git, "copy", "v1").await;
    assert_eq!(copied[..18], kept[..18]);
    let id = copy.create("Forges", None).await;
    // The columns of the properties are there.
    let change = json!({ "version": 1, "account": {
        "name": "Forges", "status": "customer", "extended": { "headcount": 12, "tags": ["a"] },
    } });
    let path = format!("/accounts/{id}");
    let account = copy.ok("PUT", &path, change).await;
    assert_eq!(
        account["extended"],
        json!({ "headcount": 12, "tags": ["a"] })
    );
    let events = copy.ok("GET", "/events?object=settings", Value::Null).await;
    assert!(events.to_string().contains("settings.applied"), "{events}");
}

#[sqlx::test(migrations = false)]
async fn a_version_waits_until_the_repository_takes_it(pool: PgPool) {
    let db = db(&pool).await;
    let app = local(&db);
    let git = GitService::start().await;
    let client = client(&db, &app, "Tenant").await;
    let input = |url: &str| json!({ "url": url, "username": null, "key": KEY });
    let count = ["rev-list", "--count", "--all"];

    *git.trouble.lock().unwrap() = Trouble::Down;
    let url = git.repository("first").await;
    let linked = client.ok("PUT", REPOSITORY, input(&url)).await;
    assert_eq!(linked["problem"]["reason"], "repository_unreachable");
    let shown = client.ok("GET", "/environments", Value::Null).await;
    assert_eq!(shown["environments"][0]["version"]["number"], 1);
    assert_eq!(shown["environments"][0]["version"]["sent"], false);
    assert_eq!(git.git("first", &count).await, "0");

    *git.trouble.lock().unwrap() = Trouble::LostAnswer;
    for _ in 0..2 {
        let checked = client.ok("POST", CHECK, Value::Null).await;
        assert_eq!(checked["problem"], Value::Null);
        let shown = client.ok("GET", "/environments", Value::Null).await;
        assert_eq!(shown["environments"][0]["version"]["sent"], true);
        assert_eq!(git.git("first", &count).await, "1");
    }

    // A new repository gets all the versions, one that has them is known.
    *git.trouble.lock().unwrap() = Trouble::No;
    let second = git.repository("second").await;
    for url in [&second, &url, &second] {
        client.ok("PUT", REPOSITORY, input(url)).await;
    }
    let commit = git.git("first", &["rev-parse", "v1"]).await;
    assert_eq!(git.git("second", &["rev-parse", "crm"]).await, commit);

    // What the CRM wrote was changed: said, and left as it is.
    let tree = format!("{commit}^{{tree}}");
    let other = git.git("second", &["commit-tree", &tree, "-m", "x"]).await;
    for reference in ["refs/tags/v1", "refs/heads/crm"] {
        git.git("second", &["update-ref", reference, &other]).await;
        let checked = client.ok("POST", CHECK, Value::Null).await;
        assert_eq!(checked["problem"]["reason"], "repository_changed");
        assert_eq!(git.git("second", &["rev-parse", reference]).await, other);
        git.git("second", &["update-ref", reference, &commit]).await;
    }
    // Those that hold something else are not for the production.
    git.git("second", &["update-ref", "refs/heads/other", &other])
        .await;
    let way = json!({ "url": second, "username": null, "key": KEY });
    let branches = client
        .ok("POST", &format!("{REPOSITORY}/branches"), way)
        .await;
    assert_eq!(
        branches,
        json!([{ "name": "crm", "free": true }, { "name": "other", "free": false }])
    );
    let way = json!({ "url": second, "username": null, "key": READER });
    let (_, body) = client
        .send("POST", &format!("{REPOSITORY}/branches"), way)
        .await;
    assert_eq!(body["error"]["reason"], "repository_read_only");
    // The production takes another branch, and the former one stays.
    for (branch, reason) in [
        ("nos réglages", json!("repository_branch")),
        ("main", Value::Null),
    ] {
        let input = json!({ "url": second, "username": null, "key": KEY, "branch": branch });
        let (_, body) = client.send("PUT", REPOSITORY, input).await;
        assert_eq!(body["error"]["reason"], reason, "{body}");
    }
    let shown = client.ok("GET", "/environments", Value::Null).await;
    assert_eq!(shown["environments"][0]["branch"], "main");
    for branch in ["main", "crm"] {
        assert_eq!(git.git("second", &["rev-parse", branch]).await, commit);
    }
    // Only removed: put back.
    git.git("second", &["update-ref", "-d", "refs/tags/v1"])
        .await;
    let checked = client.ok("POST", CHECK, Value::Null).await;
    assert_eq!(checked["problem"], Value::Null);
    assert_eq!(git.git("second", &["rev-parse", "v1"]).await, commit);
}
