//! Going back to a backup of a production, with the real Greenmask.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::batches::{BATCH, CLOSE, locks, norelia, open, settings};
use crate::common::{Client, as_tenant, db, inside};
use crate::copies::{Company, ENVIRONMENTS, named, reason};
use crate::updates::{change, durand, ended, prepared, update_of, used};

pub const BACKUPS: &str = "/environments/backups";

fn path_of(backup: &Value) -> String {
    format!("{BACKUPS}/{}", backup["id"].as_str().unwrap())
}

fn folder(norelia: &Company) -> PathBuf {
    let folder = std::env::temp_dir().join("crm-backups");
    folder.join(norelia.id.to_string())
}

/// Puts the version of the copy in production, without keeping anything.
pub async fn put(claire: &Client, copy: &Value, version: i64) {
    let update = update_of(copy);
    let shown = claire.ok("GET", &update, Value::Null).await;
    let choices: serde_json::Map<_, _> = used(&shown)
        .into_iter()
        .map(|(_, _, id)| (id.as_str().unwrap().to_owned(), json!("erase")))
        .collect();
    let input = json!({ "version": version, "choices": choices });
    claire.ok("POST", &update, input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
}

pub async fn go_back(claire: &Client, backup: &Value) -> Value {
    claire.ok("POST", &path_of(backup), Value::Null).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    shown
}

/// Someone invited where Claire is.
pub async fn join(claire: &Client, name: &str, profile: &Value) -> Client {
    let email = format!("{name}@example.com");
    let invited = json!({ "email": email, "profile_id": profile });
    let invited = claire.ok("POST", "/users/invitations", invited).await;
    let nobody = Client {
        app: claire.app.clone(),
        token: String::new(),
        tenant: None,
    };
    let answer = json!({ "token": invited["token"], "name": name,
                         "password": "a long enough password" });
    let session = nobody.ok("POST", "/auth/invitation", answer).await;
    Client {
        token: session["token"].as_str().unwrap().to_owned(),
        tenant: claire.tenant.clone(),
        ..nobody
    }
}

/// The same, with a profile of its own for this role.
pub async fn join_as(claire: &Client, name: &str, role: &Value) -> Client {
    let profile = json!({ "name": name, "role_id": role });
    let profile = claire.ok("POST", "/profiles", profile).await;
    join(claire, name, &profile["id"]).await
}

async fn names(client: &Client) -> Vec<String> {
    let found = client.ok("GET", "/accounts", Value::Null).await;
    let accounts = found["items"].as_array().or(found.as_array()).unwrap();
    let mut names: Vec<_> = accounts
        .iter()
        .map(|account| account["name"].as_str().unwrap().to_owned())
        .collect();
    names.sort();
    names
}

/// How many databases the tenant has on the server.
async fn databases(pool: &PgPool, id: Uuid) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM pg_database
         WHERE shobj_description(oid, 'pg_database')
               = concat_ws(' ', 'crm', current_database(), $1)",
    )
    .bind(id.to_string())
    .fetch_one(pool)
    .await
    .unwrap()
}

/// The database that no longer serves goes away just after the end is told.
async fn one_database_left(pool: &PgPool, id: Uuid) {
    for _ in 0..200 {
        let spares: i64 = sqlx::query_scalar("SELECT count(*) FROM system.spare_databases")
            .fetch_one(pool)
            .await
            .unwrap();
        if spares == 0 {
            assert_eq!(databases(pool, id).await, 1);
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("a database that no longer serves remains");
}

#[sqlx::test(migrations = false)]
async fn a_production_goes_back_and_forth(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy) = prepared(&db).await;
    let claire = &norelia.client;
    let recette = norelia.within(&copy);
    let base = copy["version"]["number"].as_i64().unwrap();
    assert_eq!(claire.ok("GET", BACKUPS, Value::Null).await, json!([]));
    let answer = recette.send("GET", BACKUPS, Value::Null).await;
    assert_eq!(reason(&answer), (409, "copy_refuses"));
    let nowhere = format!("{BACKUPS}/{}", Uuid::now_v7());
    assert_eq!(claire.status("GET", &nowhere, Value::Null).await, 404);
    assert_eq!(claire.status("POST", &nowhere, Value::Null).await, 404);

    let durand = durand(claire).await;
    let before = claire.ok("GET", &durand, Value::Null).await;
    let first_settings = settings(claire).await;
    let profiles = claire.ok("GET", "/profiles", Value::Null).await;
    assert_eq!(profiles[1]["builtin"], "default");
    let default = profiles[1]["id"].clone();
    let gaelle = join(claire, "gaelle", &default).await;
    assert_eq!(gaelle.status("GET", BACKUPS, Value::Null).await, 403);
    change(&pool, &recette).await;
    put(claire, &copy, base + 1).await;
    let last_settings = settings(claire).await;

    // Work goes on, then someone regrets it.
    claire.create("Forges", None).await;
    let paul = join(claire, "paul", &default).await;
    paul.create("Verrier", None).await;
    let members = claire.ok("GET", "/users", Value::Null).await;
    let id_of = |name: &str| {
        let member = members.as_array().unwrap().iter();
        let member = member.clone().find(|member| member["name"] == name);
        member.unwrap()["id"].as_str().unwrap().to_owned()
    };
    let gone = format!("/users/{}", id_of("gaelle"));
    claire.ok("DELETE", &gone, Value::Null).await;
    let made = claire.ok("GET", BACKUPS, Value::Null).await;
    assert_eq!(made.as_array().unwrap().len(), 1);
    let first = made[0].clone();
    assert_eq!(first["before"]["number"], base + 1);
    assert_eq!(first["before_backup"], Value::Null);
    assert!(first["bytes"].as_u64().unwrap() > 1000);
    assert_eq!(paul.status("GET", &path_of(&first), Value::Null).await, 403);
    assert_eq!(
        paul.status("POST", &path_of(&first), Value::Null).await,
        403
    );
    let shown = claire.ok("GET", &path_of(&first), Value::Null).await;
    assert_eq!(shown["from"]["number"], base + 1);
    assert_eq!(shown["to"]["number"], base);
    assert_eq!(
        shown["lost"],
        json!([{ "object_type": "account", "count": 2 }])
    );
    assert_eq!(shown["people"], 2);

    let shown = go_back(claire, &first).await;
    assert_eq!(shown["update"]["restored_id"], first["id"]);
    assert_eq!(shown["update"]["restored_at"], first["made_at"]);
    assert_eq!(shown["update"]["author"], "Claire");
    assert_eq!(named(&shown, "Norélia")["version"]["number"], base);
    assert_eq!(named(&shown, "Recette")["version"]["number"], base + 1);
    assert_eq!(names(claire).await, ["Aciéries Durand"]);
    assert_eq!(claire.ok("GET", &durand, Value::Null).await, before);
    assert_eq!(settings(claire).await, first_settings);
    assert_eq!(locks(claire).await, (json!(true), json!(false)));
    one_database_left(&pool, norelia.id).await;
    // Going back changes nothing to who may enter.
    let members = claire.ok("GET", "/users", Value::Null).await;
    assert!(members.to_string().contains("paul"), "{members}");
    paul.create("Moulins", None).await;
    assert_ne!(gaelle.status("GET", "/accounts", Value::Null).await, 200);

    // It can be undone. Only what came after the first return is lost.
    let made = claire.ok("GET", BACKUPS, Value::Null).await;
    assert_eq!(made.as_array().unwrap().len(), 2);
    assert_eq!(made[1], first);
    let second = made[0].clone();
    assert_eq!(second["before"], Value::Null);
    assert_eq!(second["before_backup"], first["made_at"]);
    let shown = claire.ok("GET", &path_of(&second), Value::Null).await;
    assert_eq!(shown["to"]["number"], base + 1);
    assert_eq!(
        shown["lost"],
        json!([{ "object_type": "account", "count": 1 }])
    );
    assert_eq!(shown["people"], 1);
    let shown = go_back(claire, &second).await;
    assert_eq!(named(&shown, "Norélia")["version"]["number"], base + 1);
    assert_eq!(
        names(claire).await,
        ["Aciéries Durand", "Forges", "Verrier"]
    );
    assert_eq!(settings(claire).await, last_settings);

    // The version that was given up can be put again.
    go_back(claire, &first).await;
    put(claire, &copy, base + 1).await;
    assert_eq!(settings(claire).await, last_settings);
    // Five are kept.
    put_nothing_more(claire, &copy).await;
    let latest = claire.ok("GET", BACKUPS, Value::Null).await[0].clone();
    go_back(claire, &latest).await;
    let made = claire.ok("GET", BACKUPS, Value::Null).await;
    assert_eq!(made.as_array().unwrap().len(), 5);
    let oldest = made[4].clone();
    // Even the oldest one, that leaves as soon as it has served.
    go_back(claire, &oldest).await;
    one_database_left(&pool, norelia.id).await;
    let made = claire.ok("GET", BACKUPS, Value::Null).await;
    assert_eq!(made.as_array().unwrap().len(), 5);
    assert_eq!(std::fs::read_dir(folder(&norelia)).unwrap().count(), 5);
    assert_eq!(
        claire.status("GET", &path_of(&oldest), Value::Null).await,
        404
    );
}

async fn put_nothing_more(claire: &Client, copy: &Value) {
    let answer = claire.send("GET", &update_of(copy), Value::Null).await;
    assert_eq!(reason(&answer), (409, "nothing_to_apply"));
}

#[sqlx::test(migrations = false)]
async fn a_return_that_fails_changes_nothing(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy) = prepared(&db).await;
    let claire = &norelia.client;
    let base = copy["version"]["number"].as_i64().unwrap();
    change(&pool, &norelia.within(&copy)).await;
    put(claire, &copy, base + 1).await;
    claire.create("Forges", None).await;
    let backup = claire.ok("GET", BACKUPS, Value::Null).await[0].clone();

    // The disk lost a part of it.
    let place = folder(&norelia).join(backup["id"].as_str().unwrap());
    let aside = place.with_extension("aside");
    std::fs::rename(&place, &aside).unwrap();
    std::fs::create_dir(&place).unwrap();
    claire.ok("POST", &path_of(&backup), Value::Null).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], "unexpected", "{shown}");
    assert_eq!(shown["update"]["restored_id"], backup["id"]);
    assert_eq!(named(&shown, "Norélia")["version"]["number"], base + 1);
    assert_eq!(names(claire).await, ["Forges"]);
    one_database_left(&pool, norelia.id).await;
    claire.create("Verrier", None).await;
    std::fs::remove_dir_all(&place).unwrap();
    std::fs::rename(&aside, &place).unwrap();

    // A program stopped while it was put back: another one ends it.
    let mut tx = as_tenant(&pool, norelia.id).await;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO system.running_updates (update_id, tenant_id, step)
         SELECT id, tenant_id, 'apply' FROM system.settings_updates ORDER BY id DESC LIMIT 1
         RETURNING update_id",
    )
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    let production = inside(&pool, "Norélia").await;
    sqlx::query("UPDATE kernel.settings_lock SET update_id = $1")
        .bind(id)
        .execute(&production)
        .await
        .unwrap();
    let mut again = norelia.input("Encore");
    again["source_id"] = json!(norelia.id);
    for answer in [
        claire.send("POST", &path_of(&backup), Value::Null).await,
        claire.send("POST", ENVIRONMENTS, again).await,
    ] {
        assert_eq!(reason(&answer), (409, "update_in_progress"));
    }
    crm_kernel::finish_updates(&db).await.unwrap();
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], "stopped");
    claire.create("Moulins", None).await;

    go_back(claire, &backup).await;
    assert_eq!(names(claire).await, Vec::<String>::new());
}

/// The profiles are those of the backup: whoever administers through one that
/// gave less then still can.
#[sqlx::test(migrations = false)]
async fn going_back_leaves_an_administrator(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let roles = claire.ok("GET", "/roles", Value::Null).await;
    let input = |role: &Value| json!({ "name": "Direction", "role_id": role["id"] });
    let profile = claire.ok("POST", "/profiles", input(&roles[1])).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let base = copy["version"]["number"].as_i64().unwrap();
    let recette = norelia.within(&copy);
    open(&recette).await;
    let path = format!("/profiles/{}", profile["id"].as_str().unwrap());
    recette.ok("PUT", &path, input(&roles[0])).await;
    recette.ok("GET", BATCH, Value::Null).await;
    recette
        .ok("POST", CLOSE, json!({ "name": "Direction" }))
        .await;
    put(claire, &copy, base + 1).await;

    let own = async || claire.ok("GET", "/users", Value::Null).await[0].clone();
    let member = format!("/users/{}", own().await["id"].as_str().unwrap());
    let given = json!({ "profile_id": profile["id"] });
    claire.ok("PUT", &member, given).await;
    let made = claire.ok("GET", BACKUPS, Value::Null).await;
    go_back(claire, &made[0]).await;

    let profiles = claire.ok("GET", "/profiles", Value::Null).await;
    assert_eq!(profiles[2]["role_id"], roles[1]["id"]);
    assert_eq!(profiles[0]["builtin"], "admin");
    assert_eq!(own().await["profile_id"], profiles[0]["id"]);
}
