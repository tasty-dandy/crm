//! Putting in production what was tried in a copy, with the real Supabase and
//! Greenmask.

use std::time::Duration;

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{
    BATCH, CLOSE, add_field, hold, lines, locks, norelia, open, schema, schema_of, settings,
};
use crate::common::{Client, as_tenant, db, inside};
use crate::copies::{Company, ENVIRONMENTS, count, named, reason};

/// Gives the last version to the copy where it is asked.
const LAST: &str = "/environments/version";

/// Waits until the last update is over.
pub async fn ended(client: &Client) -> Value {
    for _ in 0..600 {
        let shown = client.ok("GET", ENVIRONMENTS, Value::Null).await;
        if !shown["update"]["ended_at"].is_null() {
            return shown;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the update never ends");
}

pub fn update_of(copy: &Value) -> String {
    format!("{ENVIRONMENTS}/{}/update", copy["id"].as_str().unwrap())
}

/// What goes away and is used, by name: how many have it, and its id.
pub fn used(shown: &Value) -> Vec<(String, i64, Value)> {
    let changes = shown["changes"].as_array().unwrap();
    let mut used: Vec<_> = changes
        .iter()
        .filter(|change| !change["used"].is_null())
        .map(|change| {
            let title = &change["title"];
            let title = title["fr"].as_str().or(title.as_str()).unwrap();
            let used = &change["used"];
            (
                title.to_owned(),
                used["count"].as_i64().unwrap(),
                used["id"].clone(),
            )
        })
        .collect();
    used.sort_by(|a, b| a.0.cmp(&b.0));
    used
}

/// Takes values away from a copy, as the programs that deleted them did: their
/// versions can still have to be applied.
pub async fn erase(pool: &PgPool, copy: &str, names: &[&str]) {
    let mut tx = inside(pool, copy).await.begin().await.unwrap();
    sqlx::query(
        "SELECT set_config('app.actor', 'migration', true),
                set_config('app.operation_id', gen_random_uuid()::text, true)",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    let gone = "DELETE FROM schemas.list_values WHERE labels ->> 'fr' = ANY ($1)";
    let gone = sqlx::query(gone)
        .bind(names)
        .execute(&mut *tx)
        .await
        .unwrap();
    assert_eq!(gone.rows_affected(), names.len() as u64);
    tx.commit().await.unwrap();
}

/// Everything but the budget goes away from this copy, called « Recette ».
pub async fn change(pool: &PgPool, recette: &Client) {
    open(recette).await;
    let accounts = schema(recette).await;
    add_field(recette, &accounts, "budget", "Budget annuel", "number").await;
    let path = schema_of(recette).await;
    let detail = recette.ok("GET", &path, Value::Null).await;
    for field in detail["fields"].as_array().unwrap() {
        let id = field["id"].as_str().unwrap();
        match field["key"].as_str().unwrap() {
            "headcount" => {
                let field = format!("{path}/fields/{id}");
                recette.ok("DELETE", &field, Value::Null).await;
            }
            "site" => {
                let nested = field["nested_schema_id"].as_str().unwrap();
                let nested = format!("/schemas/{nested}");
                let inner = recette.ok("GET", &nested, Value::Null).await;
                let surface = inner["fields"][0]["id"].as_str().unwrap();
                let surface = format!("{nested}/fields/{surface}");
                recette.ok("DELETE", &surface, Value::Null).await;
            }
            _ => {}
        }
    }
    erase(pool, "Recette", &["Bâtiment", "Usine"]).await;
    let made = json!({ "name": "Budget annuel" });
    recette.ok("POST", CLOSE, made).await;
}

/// Has the branches sent if they were not, then looks where they are.
async fn assert_branches(norelia: &Company, expected: [(&str, i64); 2]) {
    let check = "/environments/repository/check";
    let checked = norelia.client.ok("POST", check, Value::Null).await;
    assert_eq!(checked["problem"], Value::Null);
    for (branch, version) in expected {
        let at = norelia.git.git("norelia", &["rev-parse", branch]).await;
        let tag = format!("v{version}");
        let tag = norelia.git.git("norelia", &["rev-parse", &tag]).await;
        assert_eq!(at, tag, "{branch}");
    }
}

/// Durand, that has all that goes away.
pub async fn durand(claire: &Client) -> String {
    let industries = claire.ok("GET", "/accounts/industries", Value::Null).await;
    let account = json!({
        "name": "Aciéries Durand", "status": "customer", "industry": industries[0]["key"],
        "extended": { "headcount": 312, "site": { "surface": 40, "city": "Lyon" } },
    });
    let durand = claire.ok("POST", "/accounts", account).await["id"].clone();
    let path = format!("/accounts/{}", durand.as_str().unwrap());
    let address = json!({ "kind": "usine", "line1": "1 rue du Port", "city": "Lyon",
                          "country": "FR" });
    claire
        .ok("POST", &format!("{path}/addresses"), address)
        .await;
    path
}

pub async fn prepared(db: &crm_kernel::Db) -> (Company, Value) {
    let norelia = norelia(db).await;
    let claire = &norelia.client;
    let site = json!({ "name": "Site" });
    let site = claire.ok("POST", "/schemas", site).await["id"].clone();
    add_field(claire, &site, "surface", "Surface", "number").await;
    add_field(claire, &site, "city", "Ville", "text").await;
    let accounts = schema(claire).await;
    let field = json!({ "key": "site", "labels": { "fr": "Site" }, "type": "object",
                        "nested_schema_id": site });
    let path = format!("/schemas/{}/fields", accounts.as_str().unwrap());
    claire.ok("POST", &path, field).await;
    let kind = json!({ "labels": { "fr": "Usine" } });
    claire.ok("POST", "/accounts/address-types", kind).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    (norelia, copy)
}

#[sqlx::test(migrations = false)]
async fn what_was_tried_goes_to_production(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy) = prepared(&db).await;
    let claire = &norelia.client;
    let recette = norelia.within(&copy);
    let update = update_of(&copy);
    let base = copy["version"]["number"].as_i64().unwrap();
    let answer = claire.send("GET", &update, Value::Null).await;
    assert_eq!(reason(&answer), (409, "nothing_to_apply"));
    change(&pool, &recette).await;
    let durand = durand(claire).await;
    // Each environment has its branch, at its own version.
    assert_eq!(copy["branch"], "norelia-recette");
    assert_branches(&norelia, [("crm", base), ("norelia-recette", base + 1)]).await;

    let shown = claire.ok("GET", &update, Value::Null).await;
    assert_eq!(shown["from"]["number"], base);
    assert_eq!(shown["to"]["number"], base + 1);
    assert_eq!(lines(&shown).len(), 5, "{shown}");
    let used = used(&shown);
    let names: Vec<_> = used.iter().map(|one| (one.0.as_str(), one.1)).collect();
    let expected = [
        ("Bâtiment", 1),
        ("Effectif", 1),
        ("Surface", 1),
        ("Usine", 1),
    ];
    assert_eq!(names, expected);
    let id = |name: &str| {
        let one = used.iter().find(|one| one.0 == name).unwrap();
        one.2.as_str().unwrap().to_owned()
    };

    // Nothing is erased without someone saying so.
    let input = json!({ "version": base + 1, "choices": {} });
    let answer = claire.send("POST", &update, input).await;
    assert_eq!(reason(&answer), (409, "used_settings"));
    let input = json!({ "version": base, "choices": {} });
    let answer = claire.send("POST", &update, input).await;
    assert_eq!(reason(&answer), (409, "version_changed"));
    let answer = recette.send("GET", &update, Value::Null).await;
    assert_eq!(reason(&answer), (409, "copy_refuses"));

    let choices = json!({ id("Effectif"): "keep", id("Bâtiment"): "erase",
                          id("Surface"): "erase", id("Usine"): "erase" });
    let input = json!({ "version": base + 1, "choices": choices });
    claire.ok("POST", &update, input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    assert_eq!(shown["update"]["step"], Value::Null);
    assert_eq!(shown["update"]["author"], "Claire");
    assert_branches(&norelia, [("crm", base + 2), ("norelia-recette", base + 2)]).await;
    // What is kept makes a version, that both have.
    for name in ["Norélia", "Recette"] {
        let version = &named(&shown, name)["version"];
        assert_eq!(version["number"], base + 2);
        assert_eq!(version["name"], "Budget annuel");
    }
    assert_eq!(settings(claire).await.len(), settings(&recette).await.len());

    let account = claire.ok("GET", &durand, Value::Null).await;
    let production = inside(&pool, "Norélia").await;
    let kept: i64 = sqlx::query_scalar("SELECT sum(x_headcount)::bigint FROM accounts.accounts")
        .fetch_one(&production)
        .await
        .unwrap();
    assert_eq!(kept, 312);
    assert_eq!(account["extended"]["site"], json!({ "city": "Lyon" }));
    assert_eq!(account["industry"], Value::Null);
    assert_eq!(account["addresses"], json!([]));
    let detail = claire
        .ok("GET", &schema_of(claire).await, Value::Null)
        .await;
    let archived = |key: &str| {
        let fields = detail["fields"].as_array().unwrap();
        let field = fields.iter().find(|field| field["key"] == key).unwrap();
        !field["archived_at"].is_null()
    };
    assert!(archived("headcount") && !archived("budget"));
    // People work again, and the settings stay locked.
    assert_eq!(locks(claire).await, (json!(true), json!(false)));
    claire.create("Forges", None).await;
    let answer = claire.send("GET", &update, Value::Null).await;
    assert_eq!(reason(&answer), (409, "nothing_to_apply"));
    // The version really is the one that the files describe: another copy
    // starts from it, and gives no new one.
    let essais = norelia.copy(norelia.input("Essais")).await;
    assert_eq!(essais["version"]["number"], base + 2);

    let folder = std::env::temp_dir().join("crm-backups");
    let backups = std::fs::read_dir(folder.join(norelia.id.to_string())).unwrap();
    assert_eq!(backups.count(), 1);
    // And again from the same copy.
    open(&recette).await;
    let accounts = schema(&recette).await;
    add_field(&recette, &accounts, "nickname", "Surnom", "text").await;
    recette.ok("POST", CLOSE, json!({ "name": "Surnom" })).await;
    let input = json!({ "version": base + 3, "choices": {} });
    claire.ok("POST", &update, input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    assert_eq!(named(&shown, "Norélia")["version"]["number"], base + 3);
}

#[sqlx::test(migrations = false)]
async fn a_failure_changes_nothing(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy) = prepared(&db).await;
    let claire = &norelia.client;
    let recette = norelia.within(&copy);
    let update = update_of(&copy);
    let base = copy["version"]["number"].as_i64().unwrap();
    change(&pool, &recette).await;
    let before = settings(claire).await;
    let production = inside(&pool, "Norélia").await;
    // Something that the CRM does not know needs the column that goes.
    sqlx::raw_sql("CREATE VIEW public.report AS SELECT x_headcount FROM accounts.accounts")
        .execute(&production)
        .await
        .unwrap();
    let input = json!({ "version": base + 1, "choices": {} });
    claire.ok("POST", &update, input.clone()).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], "unexpected", "{shown}");
    assert_eq!(named(&shown, "Norélia")["version"]["number"], base);
    assert_eq!(settings(claire).await, before);
    claire.create("Forges", None).await;

    // A program stopped while it was applied: the records wait, until another
    // program brings it to its end.
    let mut tx = as_tenant(&pool, norelia.id).await;
    let id: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO system.running_updates (update_id, tenant_id, step)
         SELECT id, tenant_id, 'apply' FROM system.settings_updates ORDER BY id DESC LIMIT 1
         RETURNING update_id",
    )
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    sqlx::query("UPDATE kernel.settings_lock SET update_id = $1")
        .bind(id)
        .execute(&production)
        .await
        .unwrap();
    let account = json!({ "name": "Verrier", "status": "customer", "extended": {} });
    let answer = claire.send("POST", "/accounts", account.clone()).await;
    assert_eq!(reason(&answer), (409, "records_paused"));
    claire.ok("GET", "/accounts", Value::Null).await;
    let answer = claire.send("POST", &update, input.clone()).await;
    assert_eq!(reason(&answer), (409, "update_in_progress"));
    crm_kernel::finish_updates(&db).await.unwrap();
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], "stopped");
    claire.ok("POST", "/accounts", account).await;

    // Someone keeps an account for too long.
    let mut busy = production.begin().await.unwrap();
    sqlx::query("LOCK TABLE accounts.accounts IN ROW EXCLUSIVE MODE")
        .execute(&mut *busy)
        .await
        .unwrap();
    claire.ok("POST", &update, input.clone()).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], "busy", "{shown}");
    busy.rollback().await.unwrap();

    // The same version, once nothing prevents it.
    sqlx::raw_sql("DROP VIEW public.report")
        .execute(&production)
        .await
        .unwrap();
    claire.ok("POST", &update, input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    assert_eq!(named(&shown, "Norélia")["version"]["number"], base + 1);
    assert_eq!(
        count(
            &production,
            "schemas.list_values WHERE list = 'accounts.industries'"
        )
        .await,
        0
    );
}

/// Waits until the update that runs is there.
async fn reaches(claire: &Client, step: &str) {
    for _ in 0..600 {
        let shown = claire.ok("GET", ENVIRONMENTS, Value::Null).await;
        assert!(shown["update"]["ended_at"].is_null(), "{shown}");
        if shown["update"]["step"] == step {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the update never gets there");
}

#[sqlx::test(migrations = false)]
async fn people_work_during_the_backup(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy) = prepared(&db).await;
    let claire = &norelia.client;
    let update = update_of(&copy);
    let base = copy["version"]["number"].as_i64().unwrap();
    change(&pool, &norelia.within(&copy)).await;
    let input = json!({ "version": base + 1, "choices": {} });
    let production = inside(&pool, "Norélia").await;
    // A backup waits for whoever keeps a table for themselves.
    sqlx::raw_sql("CREATE TABLE public.kept ()")
        .execute(&production)
        .await
        .unwrap();
    let keep = async || {
        let mut kept = production.begin().await.unwrap();
        sqlx::query("LOCK TABLE public.kept IN ACCESS EXCLUSIVE MODE")
            .execute(&mut *kept)
            .await
            .unwrap();
        kept
    };

    // Someone writes what is going away: nothing is applied.
    let kept = keep().await;
    claire.ok("POST", &update, input.clone()).await;
    reaches(claire, "backup").await;
    durand(claire).await;
    kept.rollback().await.unwrap();
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], "used", "{shown}");
    assert_eq!(named(&shown, "Norélia")["version"]["number"], base);
    let shown = claire.ok("GET", &update, Value::Null).await;
    let choices: serde_json::Map<_, _> = used(&shown)
        .into_iter()
        .map(|(_, _, id)| (id.as_str().unwrap().to_owned(), json!("erase")))
        .collect();
    let input = json!({ "version": base + 1, "choices": choices });

    let kept = keep().await;
    claire.ok("POST", &update, input).await;
    reaches(claire, "backup").await;
    claire.create("Forges", None).await;
    // Someone reads the accounts: the version waits for them.
    let mut reads = production.begin().await.unwrap();
    sqlx::query("SELECT FROM accounts.accounts")
        .execute(&mut *reads)
        .await
        .unwrap();
    kept.rollback().await.unwrap();
    reaches(claire, "apply").await;
    let account = json!({ "name": "Verrier", "status": "customer", "extended": {} });
    let mut answer = claire.send("POST", "/accounts", account.clone()).await;
    if answer.0 == 201 {
        // Just before it began to wait.
        tokio::time::sleep(Duration::from_secs(1)).await;
        answer = claire.send("POST", "/accounts", account).await;
    }
    assert_eq!(reason(&answer), (409, "records_paused"));
    reads.rollback().await.unwrap();
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    assert_eq!(named(&shown, "Norélia")["version"]["number"], base + 1);
    let kept = "accounts.accounts WHERE name = 'Forges'";
    assert_eq!(count(&production, kept).await, 1);

    // It is not in the backup.
    let backups = claire.ok("GET", "/environments/backups", Value::Null).await;
    let path = format!(
        "/environments/backups/{}",
        backups[0]["id"].as_str().unwrap()
    );
    let shown = claire.ok("GET", &path, Value::Null).await;
    assert_eq!(shown["lost"][0]["object_type"], "account", "{shown}");
}

#[sqlx::test(migrations = false)]
async fn those_who_lose_their_profile_get_the_default_one(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let sales = claire.profile("Ventes", &["accounts.read"]).await["id"].clone();
    let copy = norelia.copy(norelia.input("Recette")).await;
    let base = copy["version"]["number"].as_i64().unwrap();
    let recette = norelia.within(&copy);
    let invited = json!({ "email": "paul@example.com", "profile_id": sales });
    claire.ok("POST", "/users/invitations", invited).await;
    open(&recette).await;
    let path = format!("/profiles/{}", sales.as_str().unwrap());
    recette.ok("DELETE", &path, Value::Null).await;
    recette.ok("GET", BATCH, Value::Null).await;
    recette
        .ok("POST", CLOSE, json!({ "name": "Profils" }))
        .await;

    let update = update_of(&copy);
    let shown = claire.ok("GET", &update, Value::Null).await;
    assert_eq!(used(&shown)[0].1, 1);
    assert_eq!(shown["changes"][0]["used"]["held"], "profile");
    let input = json!({ "version": base + 1, "choices": { sales.as_str().unwrap(): "erase" } });
    claire.ok("POST", &update, input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    let profiles = claire.ok("GET", "/profiles", Value::Null).await;
    assert_eq!(profiles[1]["builtin"], "default");
    let pending = claire.ok("GET", "/users/invitations", Value::Null).await;
    assert_eq!(pending[0]["profile_id"], profiles[1]["id"], "{pending}");
}

#[sqlx::test(migrations = false)]
async fn a_version_carries_the_teams(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let role = claire.ok("GET", "/roles", Value::Null).await[1]["id"].clone();
    let input = |team: &Value| json!({ "name": "Ventes", "role_id": role, "team_id": team });
    let old = claire.ok("POST", "/teams", json!({ "name": "Nord" })).await["id"].clone();
    let sales = claire.ok("POST", "/profiles", input(&old)).await["id"].clone();
    let copy = norelia.copy(norelia.input("Recette")).await;
    let base = copy["version"]["number"].as_i64().unwrap();
    let recette = norelia.within(&copy);
    open(&recette).await;
    // Another team takes the name of the one that goes away.
    let path = format!("/teams/{}", old.as_str().unwrap());
    recette.ok("DELETE", &path, Value::Null).await;
    let new = recette
        .ok("POST", "/teams", json!({ "name": "Nord" }))
        .await["id"]
        .clone();
    let path = format!("/profiles/{}", sales.as_str().unwrap());
    recette.ok("PUT", &path, input(&new)).await;
    recette.ok("GET", BATCH, Value::Null).await;
    recette
        .ok("POST", CLOSE, json!({ "name": "Équipes" }))
        .await;

    let update = update_of(&copy);
    let choices = json!({ "version": base + 1, "choices": {} });
    claire.ok("POST", &update, choices).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    let teams = claire.ok("GET", "/teams", Value::Null).await;
    assert_eq!(teams, json!([{ "id": new, "name": "Nord" }]));
    let profiles = claire.ok("GET", "/profiles", Value::Null).await;
    assert_eq!(profiles[2]["team_id"], new);
}

/// What a profile gives changes with a version: someone must still be able to
/// administer the company.
#[sqlx::test(migrations = false)]
async fn a_version_leaves_an_administrator(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let roles = claire.ok("GET", "/roles", Value::Null).await;
    let boss = json!({ "name": "Direction", "role_id": roles[0]["id"] });
    let boss = claire.ok("POST", "/profiles", boss).await["id"].clone();
    let members = claire.ok("GET", "/users", Value::Null).await;
    let claires = format!("/users/{}", members[0]["id"].as_str().unwrap());
    let given = json!({ "profile_id": boss });
    claire.ok("PUT", &claires, given).await;

    let copy = norelia.copy(norelia.input("Recette")).await;
    let base = copy["version"]["number"].as_i64().unwrap();
    let recette = norelia.within(&copy);
    open(&recette).await;
    let path = format!("/profiles/{}", boss.as_str().unwrap());
    let weaker = json!({ "name": "Direction", "role_id": roles[1]["id"] });
    recette.ok("PUT", &path, weaker).await;
    recette.ok("GET", BATCH, Value::Null).await;
    recette
        .ok("POST", CLOSE, json!({ "name": "Profils" }))
        .await;

    let update = update_of(&copy);
    let input = json!({ "version": base + 1, "choices": {} });
    let answer = claire.send("POST", &update, input.clone()).await;
    assert_eq!(reason(&answer), (409, "last_administrator"));
    let profiles = claire.ok("GET", "/profiles", Value::Null).await;
    let admin = json!({ "profile_id": profiles[0]["id"] });
    claire.ok("PUT", &claires, admin).await;
    claire.ok("POST", &update, input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    assert_eq!(
        claire.ok("GET", "/profiles", Value::Null).await[2]["role_id"],
        roles[1]["id"]
    );
}

#[sqlx::test(migrations = false)]
async fn a_copy_left_behind_takes_the_last_version(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy) = prepared(&db).await;
    let claire = &norelia.client;
    let base = copy["version"]["number"].as_i64().unwrap();
    let essais = norelia.copy(norelia.input("Essais")).await;
    let recette = norelia.within(&copy);
    let late = norelia.within(&essais);
    let answer = late.send("POST", LAST, Value::Null).await;
    assert_eq!(reason(&answer), (409, "nothing_to_apply"));
    let answer = claire.send("POST", LAST, Value::Null).await;
    assert_eq!(answer.0, 404);

    // Someone tries an account there, with settings that go away elsewhere.
    let durand = durand(&late).await;
    change(&pool, &recette).await;
    let answer = late.send("POST", BATCH, Value::Null).await;
    assert_eq!(reason(&answer), (409, "copy_behind"));
    // The only one that has them can go: they are not lost.
    let gone = format!("{ENVIRONMENTS}/{}", copy["id"].as_str().unwrap());
    claire.ok("DELETE", &gone, Value::Null).await;

    late.ok("POST", LAST, Value::Null).await;
    let shown = ended(&late).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    assert_eq!(shown["update"]["version"], base + 1);
    assert_eq!(shown["update"]["author"], "Claire");
    assert_eq!(named(&shown, "Essais")["version"]["number"], base + 1);
    assert_eq!(named(&shown, "Norélia")["version"]["number"], base);
    let account = late.ok("GET", &durand, Value::Null).await;
    assert_eq!(account["industry"], Value::Null);
    assert_eq!(account["addresses"], json!([]));
    assert_eq!(account["extended"], json!({ "site": { "city": "Lyon" } }));
    assert_eq!(locks(&late).await, (json!(false), json!(false)));
    late.create("Forges", None).await;
    // The production was not touched, and does not tell it as its own.
    let shown = claire.ok("GET", ENVIRONMENTS, Value::Null).await;
    assert_eq!(shown["update"], Value::Null);
    let folder = std::env::temp_dir().join("crm-backups");
    assert!(!folder.join(essais["id"].as_str().unwrap()).exists());

    // Everything goes on from there, up to the production.
    open(&late).await;
    let accounts = schema(&late).await;
    add_field(&late, &accounts, "nickname", "Surnom", "text").await;
    late.ok("POST", CLOSE, json!({ "name": "Surnom" })).await;
    let input = json!({ "version": base + 2, "choices": {} });
    claire.ok("POST", &update_of(&essais), input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    assert_eq!(named(&shown, "Norélia")["version"]["number"], base + 2);
    // What is off in one is off in the other.
    hold(&pool, "Essais").await;
    assert_eq!(settings(claire).await, settings(&late).await);
}

#[sqlx::test(migrations = false)]
async fn a_copy_that_stops_half_way_works_again(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy) = prepared(&db).await;
    let claire = &norelia.client;
    let essais = norelia.copy(norelia.input("Essais")).await;
    let late = norelia.within(&essais);
    let base = copy["version"]["number"].as_i64().unwrap();
    change(&pool, &norelia.within(&copy)).await;
    let essais_db = inside(&pool, "Essais").await;
    sqlx::raw_sql("CREATE VIEW public.report AS SELECT x_headcount FROM accounts.accounts")
        .execute(&essais_db)
        .await
        .unwrap();
    late.ok("POST", LAST, Value::Null).await;
    let shown = ended(&late).await;
    assert_eq!(shown["update"]["failure"], "unexpected", "{shown}");
    assert_eq!(named(&shown, "Essais")["version"]["number"], base);

    // A program stopped while it was applied: nobody deletes nor copies it
    // until another program brings it to its end.
    let mut tx = as_tenant(&pool, norelia.id).await;
    sqlx::query(
        "INSERT INTO system.running_updates (update_id, tenant_id, step)
         SELECT id, source_id, 'apply' FROM system.settings_updates",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    let id = &essais["id"];
    let path = format!("{ENVIRONMENTS}/{}", id.as_str().unwrap());
    let mut again = norelia.input("Encore");
    again["source_id"] = id.clone();
    for answer in [
        claire.send("DELETE", &path, Value::Null).await,
        claire.send("POST", ENVIRONMENTS, again).await,
        late.send("POST", LAST, Value::Null).await,
    ] {
        assert_eq!(reason(&answer), (409, "update_in_progress"));
    }
    crm_kernel::finish_updates(&db).await.unwrap();
    let shown = ended(&late).await;
    assert_eq!(shown["update"]["failure"], "stopped");

    sqlx::raw_sql("DROP VIEW public.report")
        .execute(&essais_db)
        .await
        .unwrap();
    late.ok("POST", LAST, Value::Null).await;
    let shown = ended(&late).await;
    assert_eq!(named(&shown, "Essais")["version"]["number"], base + 1);
}
