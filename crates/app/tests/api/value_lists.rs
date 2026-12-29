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
    assert_eq!(uses, json!({ all[1]["id"].as_str().unwrap(): 1 }));
    let answer = ada.send("DELETE", &fair, Value::Null).await;
    assert_eq!(why(&answer), (409, "-", "value_used"));

    // Used no more, it can go: the history still has its name.
    let change = json!({ "version": 1, "account": account("ACME", json!({})) });
    ada.ok("PUT", &acme, change).await;
    ada.ok("DELETE", &fair, Value::Null).await;
    let former = list(&ada, "origines").await["former"].clone();
    assert_eq!(
        former,
        json!([{ "key": "fair", "labels": { "fr": "Foire" } }])
    );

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
        let role = json!({ "name": name, "permissions": [right] });
        let role = ada.ok("POST", "/roles", role).await;
        let email = format!("{name}@example.com");
        let body = json!({ "email": email, "role_id": role["id"] });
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
    editor.ok("POST", ORIGINS, value.clone()).await;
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
    let used = ada.ok("GET", "/accounts/industries", Value::Null).await;
    assert!(
        used.as_array()
            .unwrap()
            .iter()
            .all(|one| one["used"] == true)
    );
    ada.ok("POST", &format!("{shops}/archive"), Value::Null)
        .await;
    assert_eq!(save(2, json!(["bar"])).await.0, 200);
    let answer = save(3, json!(["bar", "commerce"])).await;
    let archived = (422, "extended.others[1]", "value_archived");
    assert_eq!(why(&answer), archived);
}

/// A list, its property and its values go to production, then what was taken
/// away there.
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

    // Two of them go away, and what the property can have.
    open(&recette).await;
    for key in ["salon", "presse"] {
        let path = path(&recette, ORIGINS, key).await;
        recette.ok("DELETE", &path, Value::Null).await;
    }
    recette.ok("POST", CLOSE, json!({ "name": "Moins" })).await;
    let shown = claire.ok("GET", &update, Value::Null).await;
    let used = used(&shown);
    let names: Vec<_> = used.iter().map(|one| (one.0.as_str(), one.1)).collect();
    assert_eq!(names, [("Presse", 1), ("Salon", 1)]);
    let choices = json!({ used[0].2.as_str().unwrap(): "keep",
                          used[1].2.as_str().unwrap(): "erase" });
    let shown = apply(base + 2, choices).await;
    assert_eq!(named(&shown, "Norélia")["version"]["number"], base + 3);
    let read = claire.ok("GET", &acme, Value::Null).await;
    assert_eq!(read["extended"]["origin"], json!(["site_web", "presse"]));
    let made = list(claire, "origines").await;
    let values = made["values"].as_array().unwrap().iter();
    let values: Vec<_> = values
        .map(|value| (value["key"].clone(), value["archived_at"].is_null()))
        .collect();
    assert_eq!(
        values,
        [(json!("site_web"), true), (json!("presse"), false)]
    );
    assert_eq!(made["former"][0]["key"], "salon");

    // The first was erased: what is left still counts as several, then as one.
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
