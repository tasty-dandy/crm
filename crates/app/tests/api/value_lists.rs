//! The properties whose values are in a list, and the lists that tenants make.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{BATCH, CLOSE, add_field, lines, norelia, open, schema};
use crate::common::{Client, app, as_tenant, client, db, fill, inside};
use crate::copies::{named, reason};
use crate::updates::{ended, update_of, used};

const ORIGINS: &str = "/schemas/lists/origines/values";

/// A property of the accounts, with a new list called "Origines".
async fn origin(client: &Client, multiple: bool) -> (String, Value) {
    let path = format!("/schemas/{}/fields", schema(client).await.as_str().unwrap());
    let field = json!({ "key": "origin", "labels": { "fr": "Origine" }, "type": "list",
                        "multiple": multiple, "new_list": { "labels": { "fr": "Origines" } } });
    let field = client.ok("POST", &path, field).await;
    (format!("{path}/{}", field["id"].as_str().unwrap()), field)
}

fn account(name: &str, extended: Value) -> Value {
    json!({ "name": name, "status": "customer", "extended": extended })
}

async fn create(client: &Client, name: &str, extended: Value) -> String {
    let account = client
        .ok("POST", "/accounts", account(name, extended))
        .await;
    format!("/accounts/{}", account["id"].as_str().unwrap())
}

/// Field and reason of an error.
fn why((status, body): &(StatusCode, Value)) -> (u16, &str, &str) {
    let text = |key: &str| body["error"][key].as_str().unwrap_or("-");
    (status.as_u16(), text("field"), text("reason"))
}

async fn list(client: &Client, key: &str) -> Value {
    let lists = client.ok("GET", "/schemas/lists", Value::Null).await;
    let mut lists = lists.as_array().unwrap().iter();
    lists.find(|list| list["key"] == key).unwrap().clone()
}

async fn path(client: &Client, list: &str, key: &str) -> String {
    let values = client.ok("GET", list, Value::Null).await;
    let mut values = values.as_array().unwrap().iter();
    let value = values.find(|value| value["key"] == key).unwrap();
    format!("{list}/{}", value["id"].as_str().unwrap())
}

#[sqlx::test(migrations = false)]
async fn a_property_comes_with_its_list(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = client(&db, &app, "One").await;
    let two = client(&db, &app, "Two").await;
    let (_, field) = origin(&ada, false).await;
    assert_eq!(field["list"], "origines");
    let made = list(&ada, "origines").await;
    assert_eq!(made["labels"], json!({ "fr": "Origines" }));
    assert_eq!((&made["own"], &made["tree"]), (&json!(true), &json!(false)));
    assert_eq!(made["values"], json!([]));
    assert_eq!(two.status("GET", ORIGINS, Value::Null).await, 404);
    let events = ada.ok("GET", "/events", Value::Null).await;
    for name in ["list.created", "schema.field_added"] {
        assert!(events.to_string().contains(name), "{events}");
    }

    // Its key can be chosen, once.
    let value = |name: &str, key: Value| {
        let mut value = json!({ "labels": { "fr": name } });
        if !key.is_null() {
            value["key"] = key;
        }
        value
    };
    ada.ok("POST", ORIGINS, value("Site web", Value::Null))
        .await;
    let all = ada.ok("POST", ORIGINS, value("Salon", json!("fair"))).await;
    let keys: Vec<_> = all.as_array().unwrap().iter().map(|v| &v["key"]).collect();
    assert_eq!(keys, ["site_web", "fair"]);
    for (body, expected) in [
        (value("Foire", json!("fair")), (409, "key", "key_taken")),
        (
            value("Foire", json!("Une foire")),
            (422, "key", "value_key_format"),
        ),
        (
            value("SALON ", Value::Null),
            (409, "labels.fr", "value_exists"),
        ),
        // It is not a tree.
        (
            json!({ "labels": { "fr": "x" }, "parent_id": all[0]["id"] }),
            (422, "parent_id", "unknown_value"),
        ),
    ] {
        assert_eq!(why(&ada.send("POST", ORIGINS, body).await), expected);
    }
    let fair = path(&ada, ORIGINS, "fair").await;
    let body = value("Salon", json!("other"));
    assert_eq!(ada.status("PUT", &fair, body).await, 422);

    // The records have the key, whatever the name becomes.
    let acme = create(&ada, "ACME", json!({ "origin": "fair" })).await;
    ada.ok("PUT", &fair, value("Foire", Value::Null)).await;
    let read = ada.ok("GET", &acme, Value::Null).await;
    assert_eq!(read["extended"]["origin"], "fair");
    assert_eq!(read["version"], 1);
    let wrong = account("B", json!({ "origin": "Foire" }));
    let answer = ada.send("POST", "/accounts", wrong).await;
    assert_eq!(why(&answer), (422, "extended.origin", "unknown_value"));
    let uses = ada.ok("GET", &format!("{ORIGINS}/uses"), Value::Null).await;
    let one = json!([{ "table": "accounts.accounts", "count": 1, "with_parts": 1 }]);
    assert_eq!(uses, json!({ all[1]["id"].as_str().unwrap(): one }));

    // The lists of the modules are not changed here, nor these there.
    let industries = "/schemas/lists/accounts.industries/values";
    assert_eq!(ada.status("GET", industries, Value::Null).await, 404);
}

#[sqlx::test(migrations = false)]
async fn those_who_change_properties_change_their_lists(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = client(&db, &app, "Tenant").await;
    origin(&ada, false).await;
    let member = async |name: &str, right: &str| {
        let profile = ada.profile(name, &[right]).await;
        let email = format!("{name}@example.com");
        let body = json!({ "email": email, "profile_id": profile["id"] });
        let invited = ada.ok("POST", "/users/invitations", body).await;
        let body = json!({ "token": invited["token"], "name": name,
                           "password": "a long enough password" });
        let session = ada.ok("POST", "/auth/invitation", body).await;
        Client {
            app: app.clone(),
            token: session["token"].as_str().unwrap().to_owned(),
            tenant: session["tenants"][0]["id"].as_str().map(str::to_owned),
        }
    };
    let reader = member("reader", "accounts.read").await;
    let editor = member("editor", "schemas.write").await;
    let value = json!({ "labels": { "fr": "Salon" } });
    reader.ok("GET", "/schemas/lists", Value::Null).await;
    assert_eq!(reader.status("POST", ORIGINS, value.clone()).await, 403);
    assert_eq!(reader.status("PUT", ORIGIN_LIST, value.clone()).await, 403);
    let refused = reader.status("DELETE", ORIGIN_LIST, Value::Null).await;
    assert_eq!(refused, 403);
    editor.ok("POST", ORIGINS, value.clone()).await;
    editor.ok("PUT", ORIGIN_LIST, value.clone()).await;
    let types = "/accounts/address-types";
    assert_eq!(editor.status("POST", types, value).await, 403);
}

#[sqlx::test(migrations = false)]
async fn several_values_of_a_tree(pool: PgPool) {
    let db = db(&pool).await;
    let ada = client(&db, &app(&db), "Tenant").await;
    // A list of a module, that the accounts use already.
    let industry = async |name: &str, parent: Value| {
        let body = json!({ "labels": { "fr": name }, "parent_id": parent });
        ada.ok("POST", "/accounts/industries", body).await
    };
    let shops = industry("Commerce", Value::Null).await[0]["id"].clone();
    industry("Bar", shops.clone()).await;
    let fields = format!("/schemas/{}/fields", schema(&ada).await.as_str().unwrap());
    let field = json!({ "key": "others", "labels": { "fr": "Autres secteurs" }, "type": "list",
                        "multiple": true, "list": "accounts.industries" });
    let mut unknown = field.clone();
    unknown["list"] = json!("nowhere");
    let answer = ada.send("POST", &fields, unknown).await;
    assert_eq!(why(&answer), (422, "list", "list_mismatch"));
    ada.ok("POST", &fields, field).await;

    let acme = create(&ada, "ACME", json!({ "others": ["commerce", "bar"] })).await;
    let save = async |version: i32, others: Value| {
        let account = account("ACME", json!({ "others": others }));
        let change = json!({ "version": version, "account": account });
        ada.send("PUT", &acme, change).await
    };
    let answer = save(1, json!(["bar", "bar"])).await;
    let twice = (422, "extended.others[1]", "duplicate_value");
    assert_eq!(why(&answer), twice);
    // Each place goes through the value of another.
    let answer = save(1, json!(["bar", "commerce"])).await;
    assert_eq!(answer.0, 200, "{}", answer.1);
    assert_eq!(
        answer.1["extended"]["others"],
        json!(["bar", "commerce"]),
        "{}",
        answer.1
    );
    let tenant = inside(&pool, "Tenant").await;
    let twice = "INSERT INTO accounts.x_others (parent_id, position, value)
                 SELECT parent_id, 3, value FROM accounts.x_others WHERE position = 1";
    let refused = sqlx::query(twice).execute(&tenant).await.unwrap_err();
    assert!(refused.to_string().contains("unique"), "{refused}");
    let nowhere = "UPDATE accounts.x_others SET value = 'billing' WHERE position = 1";
    let refused = sqlx::query(nowhere).execute(&tenant).await.unwrap_err();
    assert!(refused.to_string().contains("foreign key"), "{refused}");

    // Withdrawn with the one above it: kept where it is, no longer given.
    let shops = format!("/accounts/industries/{}", shops.as_str().unwrap());
    ada.ok("POST", &format!("{shops}/archive"), Value::Null)
        .await;
    assert_eq!(save(2, json!(["bar"])).await.0, 200);
    let answer = save(3, json!(["bar", "commerce"])).await;
    let archived = (422, "extended.others[1]", "value_archived");
    assert_eq!(why(&answer), archived);
}

/// A list, its property and its values go to production, then what was withdrawn
/// there. The versions after it do not put it back.
#[sqlx::test(migrations = false)]
async fn a_list_goes_to_production(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    let base = copy["version"]["number"].as_i64().unwrap();
    let value = json!({ "labels": { "fr": "Salon" } });
    open(&recette).await;
    origin(&recette, true).await;
    fill(&recette, "origines", &["Salon", "Site web", "Presse"]).await;
    let mut told = lines(&recette.ok("GET", BATCH, Value::Null).await);
    told.sort();
    let expected = [
        "added Liste de valeurs Origines",
        "added Propriété Origine",
        "added Valeur d'une liste Presse",
        "added Valeur d'une liste Salon",
        "added Valeur d'une liste Site web",
    ];
    assert_eq!(told, expected);
    recette
        .ok("POST", CLOSE, json!({ "name": "Origine" }))
        .await;
    let update = update_of(&copy);
    let apply = async |version: i64, choices: Value| {
        let input = json!({ "version": version, "choices": choices });
        claire.ok("POST", &update, input).await;
        let shown = ended(claire).await;
        assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
        shown
    };
    apply(base + 1, json!({})).await;

    // The settings of the production are locked.
    let answer = claire.send("POST", ORIGINS, value).await;
    assert_eq!(answer.0, 409, "{}", answer.1);
    let several = json!({ "origin": ["salon", "site_web", "presse"] });
    let acme = create(claire, "ACME", several).await;

    // Two of them are withdrawn: nothing is asked, the records keep them.
    open(&recette).await;
    for key in ["salon", "presse"] {
        let path = path(&recette, ORIGINS, key).await;
        recette
            .ok("POST", &format!("{path}/archive"), Value::Null)
            .await;
    }
    let told = lines(&recette.ok("GET", BATCH, Value::Null).await);
    assert_eq!(told.len(), 2, "{told:?}");
    recette.ok("POST", CLOSE, json!({ "name": "Moins" })).await;
    let shown = claire.ok("GET", &update, Value::Null).await;
    assert!(used(&shown).is_empty(), "{shown}");
    let shown = apply(base + 2, json!({})).await;
    assert_eq!(named(&shown, "Norélia")["version"]["number"], base + 2);
    let read = claire.ok("GET", &acme, Value::Null).await;
    assert_eq!(
        read["extended"]["origin"],
        json!(["salon", "site_web", "presse"])
    );
    let offered = async || {
        let made = list(claire, "origines").await;
        let values = made["values"].as_array().unwrap().iter();
        values
            .filter(|value| value["archived_at"].is_null())
            .map(|value| value["key"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(offered().await, ["site_web"]);
    // Who did it is known there too.
    let detail = claire.ok("GET", ORIGINS, Value::Null).await;
    assert_eq!(detail[0]["archived_by"], "Claire");

    // A version that adds others does not bring them back.
    open(&recette).await;
    fill(&recette, "origines", &["Partenaire"]).await;
    recette.ok("POST", CLOSE, json!({ "name": "Plus" })).await;
    apply(base + 3, json!({})).await;
    assert_eq!(offered().await, ["site_web", "partenaire"]);
    assert_eq!(list(claire, "origines").await["former"], json!([]));

    // What is withdrawn still counts as several, then as one.
    open(&recette).await;
    let (field, detail) = {
        let path = format!("/schemas/{}", schema(&recette).await.as_str().unwrap());
        let detail = recette.ok("GET", &path, Value::Null).await;
        let fields = detail["fields"].as_array().unwrap();
        let field = fields.iter().find(|field| field["key"] == "origin");
        let field = field.unwrap().clone();
        (
            format!("{path}/fields/{}", field["id"].as_str().unwrap()),
            field,
        )
    };
    let single = json!({ "labels": detail["labels"], "multiple": false, "required": false,
                         "position": detail["position"] });
    recette.ok("PUT", &field, single).await;
    recette
        .ok("POST", CLOSE, json!({ "name": "Une seule" }))
        .await;
    let input = json!({ "version": base + 4, "choices": {} });
    let answer = claire.send("POST", &update, input).await;
    assert_eq!(reason(&answer), (409, "several_values_of"));
    let change = json!({ "version": read["version"],
                         "account": account("ACME", json!({ "origin": ["presse"] })) });
    claire.ok("PUT", &acme, change).await;
    apply(base + 4, json!({})).await;
    let read = claire.ok("GET", &acme, Value::Null).await;
    assert_eq!(read["extended"]["origin"], "presse");
}

/// A version kept by a former program, when the properties had choices, still
/// makes copies.
#[sqlx::test(migrations = false)]
async fn a_former_version_still_makes_copies(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let accounts = schema(&norelia.client).await;
    add_field(&norelia.client, &accounts, "size", "Taille", "text").await;
    let first = norelia.copy(norelia.input("Recette")).await;
    let mut tx = as_tenant(&pool, norelia.id).await;
    let (id, mut files): (uuid::Uuid, Value) =
        sqlx::query_as("SELECT version_id, files FROM system.settings_version_files")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    let fields = "settings/schemas.fields.json";
    let mut rows: Value = serde_json::from_str(files[fields].as_str().unwrap()).unwrap();
    for row in rows.as_array_mut().unwrap() {
        let row = row.as_object_mut().unwrap();
        row.remove("list").unwrap();
        row.insert("options".to_owned(), json!([]));
        if row["type"] == "text" {
            row.insert("type".to_owned(), json!("choice"));
            row["options"] = json!([{ "value": "a", "labels": { "fr": "A" } }]);
        }
    }
    files[fields] = json!(rows.to_string());
    files["crm.json"] = json!("{}");
    let files = files.as_object_mut().unwrap();
    files.remove("settings/schemas.lists.json").unwrap();
    sqlx::query(
        "UPDATE system.settings_version_files SET files = $2, migration = 'SELECT gone();'
         WHERE version_id = $1",
    )
    .bind(id)
    .bind(sqlx::types::Json(&*files))
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let copy = norelia.copy(norelia.input("Essais")).await;
    // It is still the one that the production has.
    assert_eq!(copy["version"], first["version"]);
    let essais = norelia.within(&copy);
    create(&essais, "ACME", json!({ "size": "a", "headcount": 1 })).await;
}

const ORIGIN_LIST: &str = "/schemas/lists/origines";

/// Its key can be told, such as one made from its name in another language.
#[sqlx::test(migrations = false)]
async fn a_new_list_has_the_key_asked_for(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = client(&db, &app, "One").await;
    let fields = format!("/schemas/{}/fields", schema(&ada).await.as_str().unwrap());
    let field = |key: &str, list_key: &str| {
        json!({ "key": key, "labels": { "fr": key }, "type": "list",
                "new_list": { "key": list_key, "labels": { "fr": format!("Liste {key}") } } })
    };
    let made = ada.ok("POST", &fields, field("loss", "loss_reasons")).await;
    assert_eq!(made["list"], "loss_reasons");
    for (key, expected) in [
        ("loss_reasons", (409, "new_list.key", "key_taken")),
        ("Loss", (422, "new_list.key", "value_key_format")),
        ("accounts.mine", (422, "new_list.key", "value_key_format")),
    ] {
        let answer = ada.send("POST", &fields, field("other", key)).await;
        assert_eq!(why(&answer), expected);
    }
}

#[sqlx::test(migrations = false)]
async fn a_list_gets_another_name(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = client(&db, &app, "One").await;
    let two = client(&db, &app, "Two").await;
    origin(&ada, false).await;
    fill(&ada, "origines", &["Salon"]).await;
    let acme = create(&ada, "ACME", json!({ "origin": "salon" })).await;
    let fields = format!("/schemas/{}/fields", schema(&ada).await.as_str().unwrap());
    let other = json!({ "key": "loss", "labels": { "fr": "Motif" }, "type": "list",
                        "new_list": { "labels": { "fr": "Motifs de perte" } } });
    ada.ok("POST", &fields, other).await;

    let names = json!({ "labels": { "fr": "Origines des clients", "en": "Customer origins" } });
    ada.ok("PUT", ORIGIN_LIST, names.clone()).await;
    let renamed = list(&ada, "origines").await;
    assert_eq!(renamed["labels"], names["labels"]);
    let read = ada.ok("GET", &acme, Value::Null).await;
    assert_eq!(
        (&read["extended"]["origin"], &read["version"]),
        (&json!("salon"), &json!(1))
    );
    let events = ada.ok("GET", "/events", Value::Null).await.to_string();
    assert!(events.contains("list.renamed"), "{events}");

    let named = |labels: Value| json!({ "labels": labels });
    for (labels, expected) in [
        (
            json!({ "fr": "motifs de perte" }),
            (409, "labels.fr", "list_exists"),
        ),
        // One of the CRM.
        (
            json!({ "fr": "Origines", "en": "Address types" }),
            (409, "labels.en", "list_exists"),
        ),
        (json!({ "en": "Origins" }), (422, "labels.fr", "required")),
    ] {
        let answer = ada.send("PUT", ORIGIN_LIST, named(labels)).await;
        assert_eq!(why(&answer), expected);
    }
    assert_eq!(list(&ada, "origines").await["labels"], names["labels"]);
    // Its own name, written otherwise.
    ada.ok("PUT", ORIGIN_LIST, named(json!({ "fr": "ORIGINES" })))
        .await;

    // Neither those of the CRM, nor those of the others.
    for (who, key) in [(&ada, "accounts.address_types"), (&two, "origines")] {
        let path = format!("/schemas/lists/{key}");
        let body = named(json!({ "fr": "Autre" }));
        assert_eq!(who.status("PUT", &path, body).await, 404);
        assert_eq!(who.status("DELETE", &path, Value::Null).await, 404);
    }
}

#[sqlx::test(migrations = false)]
async fn a_list_that_no_property_has_is_deleted(pool: PgPool) {
    let db = db(&pool).await;
    let ada = client(&db, &app(&db), "Tenant").await;
    let (field, _) = origin(&ada, false).await;
    fill(&ada, "origines", &["Salon", "Presse"]).await;
    let refused = async || {
        let answer = ada.send("DELETE", ORIGIN_LIST, Value::Null).await;
        assert_eq!(why(&answer), (409, "-", "list_used"));
    };
    refused().await;
    ada.ok("POST", &format!("{field}/archive"), Value::Null)
        .await;
    refused().await;
    ada.ok("DELETE", &field, Value::Null).await;

    // In a group.
    let accounts = schema(&ada).await;
    let sites = add_field(&ada, &accounts, "sites", "Sites", "object").await;
    let path = format!("/schemas/{}", accounts.as_str().unwrap());
    let detail = ada.ok("GET", &path, Value::Null).await;
    let nested = detail["fields"][0]["nested_schema_id"].as_str().unwrap();
    let inner = json!({ "key": "origin", "labels": { "fr": "Origine" }, "type": "list",
                        "list": "origines" });
    ada.ok("POST", &format!("/schemas/{nested}/fields"), inner)
        .await;
    refused().await;
    let sites = format!("{path}/fields/{}", sites.as_str().unwrap());
    ada.ok("DELETE", &sites, Value::Null).await;
    assert_eq!(list(&ada, "origines").await["values"][1]["key"], "presse");

    assert_eq!(
        ada.status("DELETE", ORIGIN_LIST, Value::Null).await,
        204,
        "nothing has it any more"
    );
    let lists = ada.ok("GET", "/schemas/lists", Value::Null).await;
    assert!(!lists.to_string().contains("origines"), "{lists}");
    assert_eq!(ada.status("DELETE", ORIGIN_LIST, Value::Null).await, 404);
    assert_eq!(ada.status("GET", ORIGINS, Value::Null).await, 404);
    let tenant = inside(&pool, "Tenant").await;
    let told: Vec<(String, i64)> = sqlx::query_as(
        "SELECT kind, count(*) FROM kernel.events WHERE kind LIKE 'list%.deleted'
         GROUP BY kind ORDER BY kind",
    )
    .fetch_all(&tenant)
    .await
    .unwrap();
    let expected = [("list.deleted", 1), ("list_value.deleted", 2)];
    assert_eq!(told, expected.map(|(kind, count)| (kind.to_owned(), count)));
    // The history still has its name.
    let events = ada.ok("GET", "/events", Value::Null).await.to_string();
    assert!(events.contains("Origines"), "{events}");

    // The name can be used again.
    origin(&ada, false).await;
    assert_eq!(list(&ada, "origines").await["values"], json!([]));
}

/// Whoever comes first, a property never has a list that is gone.
#[sqlx::test(migrations = false)]
async fn a_list_is_not_deleted_while_a_property_takes_it(pool: PgPool) {
    let db = db(&pool).await;
    let ada = client(&db, &app(&db), "Tenant").await;
    let fields = format!("/schemas/{}/fields", schema(&ada).await.as_str().unwrap());
    for _ in 0..8 {
        let (field, _) = origin(&ada, false).await;
        ada.ok("DELETE", &field, Value::Null).await;
        let again = json!({ "key": "again", "labels": { "fr": "Encore" }, "type": "list",
                            "list": "origines" });
        let (deleted, added) = tokio::join!(
            ada.send("DELETE", ORIGIN_LIST, Value::Null),
            ada.send("POST", &fields, again),
        );
        if deleted.0 == StatusCode::NO_CONTENT {
            assert_eq!(why(&added), (422, "list", "list_mismatch"));
            continue;
        }
        assert_eq!(why(&deleted), (409, "-", "list_used"));
        assert_eq!(added.0, StatusCode::CREATED, "{}", added.1);
        let field = format!("{fields}/{}", added.1["id"].as_str().unwrap());
        ada.ok("DELETE", &field, Value::Null).await;
        ada.ok("DELETE", ORIGIN_LIST, Value::Null).await;
    }
}

/// Renamed, deleted and made again in a copy, while the production uses it.
#[sqlx::test(migrations = false)]
async fn a_list_deleted_in_a_copy_is_asked_about(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let (_, field) = origin(claire, false).await;
    fill(claire, "origines", &["Salon", "Presse"]).await;
    // Another one, that nothing has.
    let fields = format!("/schemas/{}/fields", schema_id(&field));
    let unused = json!({ "key": "loss", "labels": { "fr": "Motif" }, "type": "list",
                         "new_list": { "labels": { "fr": "Motifs" } } });
    let unused = claire.ok("POST", &fields, unused).await["id"].clone();
    let unused = format!("{fields}/{}", unused.as_str().unwrap());
    claire.ok("DELETE", &unused, Value::Null).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    let base = copy["version"]["number"].as_i64().unwrap();
    let acme = create(claire, "ACME", json!({ "origin": "salon" })).await;
    let names = json!({ "labels": { "fr": "Origines des clients" } });
    for who in [claire, &recette] {
        for (method, body) in [("PUT", names.clone()), ("DELETE", Value::Null)] {
            let answer = who.send(method, "/schemas/lists/motifs", body).await;
            assert_eq!(why(&answer), (409, "-", "settings_locked"));
        }
    }
    let told = async || {
        let mut told = lines(&recette.ok("GET", BATCH, Value::Null).await);
        told.sort();
        told
    };
    let update = update_of(&copy);
    let apply = async |version: i64, choices: Value| {
        let input = json!({ "version": version, "choices": choices });
        claire.ok("POST", &update, input).await;
        let shown = ended(claire).await;
        assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    };

    open(&recette).await;
    recette.ok("PUT", ORIGIN_LIST, names.clone()).await;
    let expected = ["changed Liste de valeurs Origines des clients (Origines)"];
    assert_eq!(told().await, expected);
    recette.ok("POST", CLOSE, json!({ "name": "Nom" })).await;
    apply(base + 1, json!({})).await;
    assert_eq!(list(claire, "origines").await["labels"], names["labels"]);

    let path = format!(
        "/schemas/{}/fields/{}",
        schema_id(&field),
        field["id"].as_str().unwrap()
    );
    let delete = async || {
        recette.ok("DELETE", &path, Value::Null).await;
        recette.ok("DELETE", ORIGIN_LIST, Value::Null).await;
        let expected = [
            "removed Liste de valeurs Origines des clients",
            "removed Propriété Origine",
            "removed Valeur d'une liste Presse",
            "removed Valeur d'une liste Salon",
        ];
        assert_eq!(told().await, expected);
    };
    // Given up: it is there again, with its values.
    open(&recette).await;
    delete().await;
    recette.ok("DELETE", BATCH, Value::Null).await;
    let back = list(&recette, "origines").await;
    assert_eq!(back["labels"], names["labels"]);
    assert_eq!(back["values"].as_array().unwrap().len(), 2);

    open(&recette).await;
    delete().await;
    recette.ok("POST", CLOSE, json!({ "name": "Moins" })).await;
    let shown = claire.ok("GET", &update, Value::Null).await;
    let asked = used(&shown);
    let names_of: Vec<_> = asked.iter().map(|one| (one.0.as_str(), one.1)).collect();
    assert_eq!(names_of, [("Origine", 1), ("Salon", 1)]);
    let input = json!({ "version": base + 2, "choices": {} });
    let answer = claire.send("POST", &update, input).await;
    assert_eq!(reason(&answer), (409, "used_settings"));
    let choices = json!({ asked[0].2.as_str().unwrap(): "keep",
                          asked[1].2.as_str().unwrap(): "keep" });
    apply(base + 2, choices).await;
    // Both have it, with what the records need, put aside.
    for who in [claire, &recette] {
        let kept = list(who, "origines").await;
        assert_eq!(kept["labels"], names["labels"]);
        let values = kept["values"].as_array().unwrap();
        assert_eq!(values.len(), 1);
        assert_eq!(values[0]["key"], "salon");
        assert_ne!(values[0]["archived_at"], Value::Null);
    }
    let production = inside(&pool, "Norélia").await;
    let held = "SELECT x_origin FROM accounts.accounts WHERE x_origin IS NOT NULL";
    let held: String = sqlx::query_scalar(held)
        .fetch_one(&production)
        .await
        .unwrap();
    assert_eq!(held, "salon");

    // Deleted again, and another takes its name: this time it is erased.
    open(&recette).await;
    recette.ok("DELETE", &path, Value::Null).await;
    recette.ok("DELETE", ORIGIN_LIST, Value::Null).await;
    let again = json!({ "key": "source", "labels": { "fr": "Source" }, "type": "list",
                        "new_list": { "labels": { "fr": "Origines" } } });
    recette.ok("POST", &fields, again).await;
    fill(&recette, "origines", &["Salon"]).await;
    recette.ok("POST", CLOSE, json!({ "name": "Encore" })).await;
    let shown = claire.ok("GET", &update, Value::Null).await;
    let asked = used(&shown);
    assert_eq!((asked.len(), asked[0].0.as_str()), (1, "Origine"));
    let choices = json!({ asked[0].2.as_str().unwrap(): "erase" });
    apply(base + 4, choices).await;
    assert_eq!(
        list(claire, "origines").await["labels"],
        json!({ "fr": "Origines" })
    );
    let read = claire.ok("GET", &acme, Value::Null).await;
    assert_eq!(read["extended"], json!({}));
}

fn schema_id(field: &Value) -> &str {
    field["schema_id"].as_str().unwrap()
}

#[sqlx::test(migrations = false)]
async fn a_list_is_made_before_any_property(pool: PgPool) {
    const LISTS: &str = "/schemas/lists";
    let db = db(&pool).await;
    let (_, _, recette) = crate::objects::ready(&db).await;
    let actions = json!({ "module": "sales", "list": {
        "key": "action_types", "labels": { "fr": "Types d'action" } } });
    let made = recette.ok("POST", LISTS, actions.clone()).await;
    assert_eq!(made, json!({ "key": "action_types" }));
    let made = list(&recette, "action_types").await;
    assert_eq!(
        (&made["own"], &made["module"]),
        (&json!(true), &json!("sales"))
    );
    let value = json!({ "labels": { "fr": "Appel" } });
    let values = format!("{LISTS}/action_types/values");
    recette.ok("POST", &values, value).await;

    // A property takes it afterwards.
    let fields = crate::objects::schema_of(&recette, "m_sales.deal").await;
    let field = json!({ "key": "action", "labels": { "fr": "Action" }, "type": "list",
                        "multiple": false, "list": "action_types" });
    recette.ok("POST", &fields, field).await;

    let answer = recette.send("POST", LISTS, actions).await;
    assert_eq!(why(&answer), (409, "labels.fr", "list_exists"));
    let input = |module: Value, key: &str| json!({ "module": module, "list": { "key": key, "labels": { "fr": "Motifs" } } });
    let answer = recette
        .send("POST", LISTS, input(json!("sales"), "action_types"))
        .await;
    assert_eq!(why(&answer), (409, "key", "key_taken"));
    let answer = recette
        .send("POST", LISTS, input(json!("nowhere"), "reasons"))
        .await;
    assert_eq!(answer.0, StatusCode::NOT_FOUND);
    // With the objects of the CRM.
    recette
        .ok("POST", LISTS, input(Value::Null, "reasons"))
        .await;
    assert_eq!(list(&recette, "reasons").await["module"], Value::Null);

    let role = json!({ "name": "Lecture", "permissions": ["accounts.read"] });
    let role = recette.ok("POST", "/roles", role).await;
    let paul = crate::backups::join_as(&recette, "paul", &role["id"]).await;
    let answer = paul.send("POST", LISTS, input(Value::Null, "others")).await;
    assert_eq!(why(&answer), (403, "-", "missing_permission"));
}
