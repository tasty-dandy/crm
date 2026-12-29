//! The lists of values, all in one table.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{BATCH, CLOSE, lines, norelia, open};
use crate::common::{app, client, db, inside};
use crate::updates::{ended, update_of};

const INDUSTRIES: &str = "/accounts/industries";

/// A change in several lists goes to production with the keys of the copy.
#[sqlx::test(migrations = false)]
async fn lists_go_to_production_with_their_keys(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    let base = copy["version"]["number"].as_i64().unwrap();
    open(&recette).await;
    let before = recette.ok("GET", INDUSTRIES, Value::Null).await;
    assert_eq!(before[0]["key"], "batiment");
    let path = format!("{INDUSTRIES}/{}", before[0]["id"].as_str().unwrap());
    let renamed = json!({ "labels": { "fr": "Construction" }, "parent_id": null });
    recette.ok("PUT", &path, renamed).await;
    let kind = json!({ "labels": { "fr": "Dépôt" } });
    for list in ["/accounts/address-types", "/contacts/phone-types"] {
        recette.ok("POST", list, kind.clone()).await;
    }
    let shown = recette.ok("GET", BATCH, Value::Null).await;
    let mut told = lines(&shown);
    told.sort();
    let expected = [
        "added Type d'adresse Dépôt",
        "added Type de téléphone Dépôt",
        "changed Secteur d'activité Construction (Bâtiment)",
    ];
    assert_eq!(told, expected);
    recette.ok("POST", CLOSE, json!({ "name": "Listes" })).await;

    let input = json!({ "version": base + 1, "choices": {} });
    claire.ok("POST", &update_of(&copy), input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    let after = claire.ok("GET", INDUSTRIES, Value::Null).await;
    assert_eq!(after[0]["key"], "batiment");
    assert_eq!(after[0]["labels"], json!({ "fr": "Construction" }));
    for list in ["/accounts/address-types", "/contacts/phone-types"] {
        let types = claire.ok("GET", list, Value::Null).await;
        assert_eq!(types[3]["key"], "depot", "{types}");
    }
}

/// Whatever the program does, the database keeps the lists apart.
#[sqlx::test(migrations = false)]
async fn a_value_stays_in_its_list(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    client.create("ACME", None).await;
    let tenant = inside(&pool, "Tenant").await;
    let attempt = async |sql: &str| {
        let mut tx = tenant.begin().await.unwrap();
        let script = format!(
            "SELECT set_config('app.operation_id', gen_random_uuid()::text, true),
                    set_config('app.actor', 'migration', true);
             SET CONSTRAINTS ALL DEFERRED;
             INSERT INTO schemas.list_values (id, list, key, labels, position, parent_id) VALUES
                 ('0195a2b4-0000-7000-8000-00000000000a', 'accounts.industries', 'a', '{{}}', 0,
                  '0195a2b4-0000-7000-8000-00000000000b'),
                 ('0195a2b4-0000-7000-8000-00000000000b', 'accounts.industries', 'b', '{{}}', 0,
                  NULL),
                 ('0195a2b4-0000-7000-8000-00000000000c', 'accounts.address_types', 'c', '{{}}', 9,
                  NULL);
             {sql};
             SET CONSTRAINTS ALL IMMEDIATE;"
        );
        let done = sqlx::raw_sql(sqlx::AssertSqlSafe(script)).execute(&mut *tx);
        done.await.map(drop).map_err(|error| error.to_string())
    };
    assert_eq!(attempt("SELECT 1").await, Ok(()));
    let address = |kind: &str| {
        format!(
            "INSERT INTO accounts.addresses (id, account_id, kind, line1, city, country)
             SELECT gen_random_uuid(), id, '{kind}', 'x', 'x', 'FR' FROM accounts.accounts"
        )
    };
    assert_eq!(attempt(&address("c")).await, Ok(()));
    let parent = |parent: &str, id: &str| {
        format!(
            "UPDATE schemas.list_values SET parent_id = '0195a2b4-0000-7000-8000-00000000000{parent}'
             WHERE id = '0195a2b4-0000-7000-8000-00000000000{id}'"
        )
    };
    for (sql, why) in [
        // The type of a phone, then an industry.
        (address("mobile"), "addresses_kind_fkey"),
        (address("a"), "addresses_kind_fkey"),
        (
            "UPDATE accounts.accounts SET industry_id = '0195a2b4-0000-7000-8000-00000000000c'"
                .to_owned(),
            "accounts_industry_id_fkey",
        ),
        (parent("c", "b"), "list_values_list_parent_id_fkey"),
        (parent("c", "c"), "is not a tree"),
        (parent("b", "b"), "is inside itself"),
        (parent("a", "b"), "is inside itself"),
        (
            "UPDATE schemas.lists SET tree = false WHERE key = 'accounts.industries'".to_owned(),
            "is a tree",
        ),
    ] {
        let refused = attempt(&sql).await.unwrap_err();
        assert!(refused.contains(why), "{sql}: {refused}");
    }
}

#[sqlx::test(migrations = false)]
async fn a_new_name_keeps_the_key(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let add = |name: &str| json!({ "labels": { "fr": name }, "parent_id": null });
    let first = client.ok("POST", INDUSTRIES, add("Travaux publics")).await;
    assert_eq!(first[0]["key"], "travaux_publics");
    let path = format!("{INDUSTRIES}/{}", first[0]["id"].as_str().unwrap());
    let renamed = client.ok("PUT", &path, add("Chantiers")).await;
    assert_eq!(renamed[0]["key"], "travaux_publics");
    let second = client.ok("POST", INDUSTRIES, add("Travaux publics")).await;
    assert_eq!(second[1]["key"], "travaux_publics_2");
    // Nothing that can be written in a key.
    let third = client.ok("POST", INDUSTRIES, add("木")).await;
    assert_eq!(third[2]["key"], "value");
}
