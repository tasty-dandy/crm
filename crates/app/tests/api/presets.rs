//! Presets: values to start with, and the profiles that give them.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{CLOSE, add_field, lines, norelia, open, schema};
use crate::common::{Client, app, client, db, inside};
use crate::guards::{id, why};
use crate::updates::{ended, update_of};
use crate::users::{accept, invite, member, tenant};

const PRESETS: &str = "/presets";
const AVAILABLE: &str = "/presets/available";

pub fn preset(target: &str, name: &str, fields: Value) -> Value {
    json!({ "target": target, "labels": { "fr": name }, "fields": constants(fields) })
}

/// Fields that are always filled with these values.
fn constants(values: Value) -> Value {
    let values = values.as_object().unwrap().iter();
    values
        .map(|(key, value)| (key.clone(), json!({ "mode": "constant", "value": value })))
        .collect()
}

fn in_france() -> Value {
    preset("accounts.addresses", "France", json!({ "country": "FR" }))
}

pub async fn make(client: &Client, input: Value) -> Value {
    client.ok("POST", PRESETS, input).await
}

fn given(presets: &[(&Value, bool)]) -> Value {
    let one = |(preset, is_default): &(&Value, bool)| json!({ "preset_id": id(preset), "is_default": is_default });
    presets.iter().map(one).collect()
}

pub async fn give(admin: &Client, profile: &Value, presets: &[(&Value, bool)]) {
    let path = format!("{PRESETS}/profiles/{}", id(profile));
    admin.ok("PUT", &path, given(presets)).await;
}

/// Names of the presets that someone can choose, `*` after those by default.
async fn offered(client: &Client) -> Vec<String> {
    let all = client.ok("GET", AVAILABLE, Value::Null).await;
    let name = |one: &Value| {
        let default = if one["is_default"] == true { "*" } else { "" };
        format!("{}{default}", one["labels"]["fr"].as_str().unwrap())
    };
    all.as_array().unwrap().iter().map(name).collect()
}

#[sqlx::test(migrations = false)]
async fn a_preset_fills_what_the_modules_and_the_tenant_have(pool: PgPool) {
    let db = db(&pool).await;
    let client = client(&db, &app(&db), "Tenant").await;
    let objects = client.ok("GET", "/presets/objects", Value::Null).await;
    let told = |object: &Value| {
        let fields = object["fields"].as_array().unwrap().iter();
        let fields: Vec<_> = fields
            .map(|field| {
                let text = |key: &str| field[key].as_str().unwrap_or_default().to_owned();
                format!("{} {} {}", text("key"), text("kind"), text("list"))
                    .trim()
                    .to_owned()
            })
            .collect();
        format!(
            "{}: {}",
            object["target"].as_str().unwrap(),
            fields.join(", ")
        )
    };
    let told: Vec<_> = objects.as_array().unwrap().iter().map(told).collect();
    // Neither the person in charge, nor another record.
    assert_eq!(
        told,
        [
            "accounts: name text, status choice, industry list accounts.industries, website text, \
             country country, registration_number text, vat_number text",
            "accounts.addresses: kind list accounts.address_types, line1 text, line2 text, \
             postal_code text, city text, country country, is_primary boolean, \
             is_verified boolean, latitude number, longitude number",
            "contacts: first_name text, last_name text",
            "contacts.emails: kind list contacts.email_types, value text",
            "contacts.phones: kind list contacts.phone_types, value text",
            "contacts.links: job_title text",
        ]
    );

    let schema = schema(&client).await;
    add_field(&client, &schema, "headcount", "Effectif", "number").await;
    let mut input = preset(
        "accounts",
        "Client",
        json!({ "status": "customer", "vat_number": " FR1 " }),
    );
    input["extended"] = constants(json!({ "headcount": 12 }));
    let made = make(&client, input.clone()).await;
    assert_eq!(
        made["fields"],
        constants(json!({ "status": "customer", "vat_number": "FR1" }))
    );
    assert_eq!(made["extended"], constants(json!({ "headcount": 12 })));
    assert_eq!(made["profiles"], json!([]));

    let with = |name: &str, fields: Value, extended: Value| {
        let mut input = preset("accounts", name, fields);
        input["extended"] = constants(extended);
        input
    };
    for (input, expected) in [
        (
            with("CLIENT", json!({ "name": "x" }), json!({})),
            (409, "labels.fr", "preset_exists"),
        ),
        (
            with("A", json!({ "website": " " }), json!({})),
            (422, "fields.website", "required"),
        ),
        (
            with("A", json!({}), json!({ "headcount": "" })),
            (422, "extended.headcount", "required"),
        ),
        (
            with("A", json!({ "status": "gone" }), json!({})),
            (422, "fields.status", "unknown_value"),
        ),
        (
            with("A", json!({ "industry": "gone" }), json!({})),
            (422, "fields.industry", "unknown_value"),
        ),
        (
            with("A", json!({ "name": 3 }), json!({})),
            (422, "fields.name", "text_expected"),
        ),
        (
            with("A", json!({ "parent_id": "x" }), json!({})),
            (422, "fields.parent_id", "unknown_property"),
        ),
        (
            with("A", json!({}), json!({ "headcount": "many" })),
            (422, "extended.headcount", "number_expected"),
        ),
        (
            with("A", json!({}), json!({ "gone": 1 })),
            (422, "extended.gone", "unknown_property"),
        ),
        (
            preset("accounts.addresses", "A", json!({ "country": "XX" })),
            (422, "fields.country", "unknown_country"),
        ),
        (
            preset("accounts.addresses", "A", json!({ "is_primary": "true" })),
            (422, "fields.is_primary", "boolean_expected"),
        ),
        (
            preset("accounts.nowhere", "A", json!({ "country": "FR" })),
            (422, "target", "unknown_preset_object"),
        ),
    ] {
        let answer = client.send("POST", PRESETS, input.clone()).await;
        assert_eq!(why(&answer), expected, "{input}");
    }

    // How it is filled is always told.
    for fill in [
        json!("customer"),
        json!({ "mode": "magic", "value": 1 }),
        json!({ "mode": "constant" }),
    ] {
        let mut input = preset("accounts", "A", json!({}));
        input["fields"] = json!({ "status": fill });
        assert_eq!(client.status("POST", PRESETS, input).await, 422);
    }
    // It is made first, then filled.
    let empty = make(&client, preset("accounts", "Vide", json!({}))).await;
    assert_eq!(empty["fields"], json!({}));

    // The same name, for another object.
    make(
        &client,
        preset("contacts.links", "Client", json!({ "job_title": "Achats" })),
    )
    .await;
    let path = format!("{PRESETS}/{}", id(&made));
    let update = json!({ "labels": { "fr": "Bon client" }, "fields": constants(json!({ "status": "customer" })) });
    let changed = client.ok("PUT", &path, update).await;
    assert_eq!(changed["labels"]["fr"], "Bon client");
    assert_eq!(changed["extended"], json!({}));
    client.ok("DELETE", &path, Value::Null).await;
    assert_eq!(client.status("DELETE", &path, Value::Null).await, 404);
    assert_eq!(offered(&client).await, Vec::<String>::new());
}

#[sqlx::test(migrations = false)]
async fn a_profile_gives_presets(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, admin) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let sales = admin.profile("Sales", &["presets.write"]).await;
    let token = invite(&admin, "bob@example.com", &sales).await;
    let bob = member(&app, &accept(&app, &token, "Bob").await.1, tenant_id);

    // Bob makes them, and does not give them.
    let france = make(&bob, in_france()).await;
    let spain = preset("accounts.addresses", "Espagne", json!({ "country": "ES" }));
    let spain = make(&bob, spain).await;
    let client = preset("accounts", "Client", json!({ "status": "customer" }));
    let client = make(&bob, client).await;
    let path = format!("{PRESETS}/profiles/{}", id(&sales));
    let refused = bob.status("PUT", &path, given(&[(&france, true)])).await;
    assert_eq!(refused, 403);
    assert_eq!(offered(&bob).await, Vec::<String>::new());

    let both = given(&[(&france, true), (&spain, true)]);
    let answer = admin.send("PUT", &path, both).await;
    assert_eq!(why(&answer), (422, "presets", "several_default_presets"));
    let unknown = json!([{ "preset_id": uuid::Uuid::now_v7(), "is_default": false }]);
    let answer = admin.send("PUT", &path, unknown).await;
    assert_eq!(why(&answer), (422, "presets", "unknown_preset"));
    let nobody = format!("{PRESETS}/profiles/{}", uuid::Uuid::now_v7());
    let answer = admin.send("PUT", &nobody, json!([])).await;
    assert_eq!(why(&answer), (422, "profile_id", "unknown_profile"));

    // One by default for each object.
    let all = [(&france, true), (&spain, false), (&client, true)];
    give(&admin, &sales, &all).await;
    assert_eq!(offered(&bob).await, ["France*", "Espagne", "Client*"]);
    assert_eq!(offered(&admin).await, Vec::<String>::new());
    give(&admin, &sales, &[(&france, false), (&spain, true)]).await;
    assert_eq!(offered(&bob).await, ["France", "Espagne*"]);
    let seen = bob.ok("GET", PRESETS, Value::Null).await;
    assert_eq!(
        seen[1]["profiles"],
        json!([{ "profile_id": sales["id"], "is_default": true }])
    );

    // The profile of the administrators cannot change, but has presets.
    let profiles = admin.ok("GET", "/profiles", Value::Null).await;
    assert_eq!(profiles[0]["builtin"], "admin");
    give(&admin, &profiles[0], &[(&france, true)]).await;
    assert_eq!(offered(&admin).await, ["France*"]);

    // What goes away takes its links with it.
    let path = format!("{PRESETS}/{}", id(&spain));
    bob.ok("DELETE", &path, Value::Null).await;
    assert_eq!(offered(&bob).await, ["France"]);
    let path = format!("/profiles/{}?successor={}", id(&sales), id(&profiles[0]));
    admin.ok("DELETE", &path, Value::Null).await;
    assert_eq!(offered(&bob).await, ["France*"]);
}

#[sqlx::test(migrations = false)]
async fn what_a_preset_fills_is_archived_and_not_deleted(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, admin) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let schema = schema(&admin).await;
    let size = add_field(&admin, &schema, "headcount", "Effectif", "number").await;
    let trade = json!({ "labels": { "fr": "Commerce" }, "parent_id": null });
    let trade = admin.ok("POST", "/accounts/industries", trade).await;
    let trade = format!("/accounts/industries/{}", id(&trade[0]));
    let mut input = preset(
        "accounts",
        "Commerce",
        json!({ "industry": "commerce", "status": "customer" }),
    );
    input["extended"] = constants(json!({ "headcount": 5 }));
    let made = make(&admin, input.clone()).await;
    let profiles = admin.ok("GET", "/profiles", Value::Null).await;
    give(&admin, &profiles[0], &[(&made, true)]).await;

    let size = format!(
        "/schemas/{}/fields/{}",
        schema.as_str().unwrap(),
        size.as_str().unwrap()
    );
    let answer = admin.send("DELETE", &size, Value::Null).await;
    assert_eq!(why(&answer), (409, "-", "setting_used"));
    assert_eq!(answer.1["error"]["used_by"][0]["object"], "preset");
    for path in [&size, &trade] {
        admin
            .ok("POST", &format!("{path}/archive"), Value::Null)
            .await;
    }
    // A new record would be refused with them: they are no longer offered.
    let offered = admin.ok("GET", AVAILABLE, Value::Null).await;
    assert_eq!(offered[0]["fields"], json!({ "status": "customer" }));
    assert_eq!(offered[0]["extended"], json!({}));
    // The rest still changes, and they come back.
    let path = format!("{PRESETS}/{}", id(&made));
    let update = json!({ "labels": { "fr": "Commerce" },
                         "fields": constants(json!({ "industry": "commerce", "status": "prospect" })) });
    let changed = admin.ok("PUT", &path, update).await;
    assert_eq!(changed["fields"]["industry"]["value"], "commerce");
    assert_eq!(changed["extended"], constants(json!({ "headcount": 5 })));
    for path in [&size, &trade] {
        admin
            .ok("POST", &format!("{path}/restore"), Value::Null)
            .await;
    }
    let offered = admin.ok("GET", AVAILABLE, Value::Null).await;
    assert_eq!(
        offered[0]["fields"],
        json!({ "industry": "commerce", "status": "prospect" })
    );
    assert_eq!(offered[0]["extended"], json!({ "headcount": 5 }));
}

#[sqlx::test(migrations = false)]
async fn presets_go_to_production_with_the_settings(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    let answer = claire.send("POST", PRESETS, in_france()).await;
    assert_eq!(why(&answer), (409, "-", "settings_locked"));

    open(&recette).await;
    let profiles = recette.ok("GET", "/profiles", Value::Null).await;
    let france = make(&recette, in_france()).await;
    let spain = preset("accounts.addresses", "Espagne", json!({ "country": "ES" }));
    let spain = make(&recette, spain).await;
    let both = [(&france, true), (&spain, false)];
    give(&recette, &profiles[0], &both).await;
    let update = update_of(&copy);
    let apply = async |name: &str, changes: &[&str]| {
        let named = json!({ "name": name });
        recette.ok("POST", CLOSE, named).await;
        let shown = claire.ok("GET", &update, Value::Null).await;
        assert_eq!(lines(&shown), changes);
        let version = json!({ "version": shown["to"]["number"], "choices": {} });
        claire.ok("POST", &update, version).await;
        let shown = ended(claire).await;
        assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    };
    apply(
        "Des presets",
        &[
            "added Preset France",
            "added Preset Espagne",
            "added Profil -",
            "added Profil -",
        ],
    )
    .await;
    assert_eq!(offered(claire).await, ["France*", "Espagne"]);

    // Another one takes the place of the default, in a single change.
    open(&recette).await;
    let both = [(&france, false), (&spain, true)];
    give(&recette, &profiles[0], &both).await;
    apply("L'autre", &["changed Profil -", "changed Profil -"]).await;
    assert_eq!(offered(claire).await, ["France", "Espagne*"]);
}

#[sqlx::test(migrations = false)]
async fn the_first_presets_become_constants(pool: PgPool) {
    let db = db(&pool).await;
    let client = client(&db, &app(&db), "Tenant").await;
    let made = make(&client, in_france()).await;
    let mut tx = inside(&pool, "Tenant").await.begin().await.unwrap();
    for sql in [
        "SELECT set_config('app.operation_id', gen_random_uuid()::text, true),
                set_config('app.actor', 'migration', true)",
        "UPDATE presets.presets SET fields = '{\"country\": \"FR\"}'",
        include_str!("../../../modules/presets/migrations/0002_fill_modes.sql"),
    ] {
        sqlx::raw_sql(sql).execute(&mut *tx).await.unwrap();
    }
    tx.commit().await.unwrap();
    let now = client.ok("GET", PRESETS, Value::Null).await;
    assert_eq!(now[0]["fields"], made["fields"]);
    assert_eq!(now[0]["extended"], json!({}));
}

#[sqlx::test(migrations = false)]
async fn a_copied_field_follows_its_source(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, admin) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let schema = schema(&admin).await;
    add_field(&admin, &schema, "brand", "Enseigne", "text").await;
    add_field(&admin, &schema, "headcount", "Effectif", "number").await;
    let copy = |source: &str| json!({ "mode": "copy", "source": source });
    let input = |target: &str, fields: Value, extended: Value| {
        json!({ "target": target, "labels": { "fr": "Copie" },
                "fields": fields, "extended": extended })
    };
    let (country, name) = (copy("company.country"), copy("company.name"));
    for (input, expected) in [
        (
            input("accounts.addresses", json!({ "city": country }), json!({})),
            (422, "fields.city", "unsuited_preset_source"),
        ),
        (
            input("accounts.addresses", json!({ "country": name }), json!({})),
            (422, "fields.country", "unsuited_preset_source"),
        ),
        (
            input("accounts", json!({}), json!({ "brand": country })),
            (422, "extended.brand", "unsuited_preset_source"),
        ),
        (
            input("accounts", json!({}), json!({ "headcount": name })),
            (422, "extended.headcount", "unsuited_preset_source"),
        ),
        (
            input("accounts", json!({}), json!({ "gone": name })),
            (422, "extended.gone", "unknown_property"),
        ),
    ] {
        let answer = admin.send("POST", PRESETS, input.clone()).await;
        assert_eq!(why(&answer), expected, "{input}");
    }
    let gone = input(
        "accounts",
        json!({ "name": copy("company.gone") }),
        json!({}),
    );
    assert_eq!(admin.status("POST", PRESETS, gone).await, 422);

    let address = input(
        "accounts.addresses",
        json!({ "country": country }),
        json!({}),
    );
    let address = make(&admin, address).await;
    assert_eq!(address["fields"]["country"], country);
    let account = input("accounts", json!({}), json!({ "brand": name }));
    let account = make(&admin, account).await;
    let profiles = admin.ok("GET", "/profiles", Value::Null).await;
    let both = [(&address, true), (&account, true)];
    give(&admin, &profiles[0], &both).await;
    let now = async || {
        let all = admin.ok("GET", AVAILABLE, Value::Null).await;
        (all[0]["fields"].clone(), all[1]["extended"].clone())
    };
    // The country of its culture, until one is chosen.
    let first = (json!({ "country": "FR" }), json!({ "brand": "Tenant" }));
    assert_eq!(now().await, first);
    let settings = json!({ "name": "Brouwerij", "slug": "brouwerij", "country": "BE" });
    admin.ok("PUT", "/tenant", settings).await;
    let then = (json!({ "country": "BE" }), json!({ "brand": "Brouwerij" }));
    assert_eq!(now().await, then);
}

#[sqlx::test(migrations = false)]
async fn a_new_row_copies_from_the_records_above(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, admin) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let schema = schema(&admin).await;
    let field = add_field(&admin, &schema, "brand", "Enseigne", "text").await;
    add_field(&admin, &schema, "headcount", "Effectif", "number").await;

    // What each object offers, from the nearest.
    let objects = admin.ok("GET", "/presets/objects", Value::Null).await;
    let sources = |target: &str| -> Vec<String> {
        let mut objects = objects.as_array().unwrap().iter();
        let object = objects.find(|one| one["target"] == target).unwrap();
        let sources = object["sources"].as_array().unwrap().iter();
        sources
            .map(|one| one["key"].as_str().unwrap().to_owned())
            .collect()
    };
    let of_address = sources("accounts.addresses");
    for key in [
        "company.country",
        "parent.fields.name",
        "parent.extended.brand",
        "parent.parent.fields.name",
        "parent.parent.extended.brand",
    ] {
        assert!(of_address.iter().any(|one| one == key), "{key}");
    }
    let everywhere = [
        "company.country",
        "company.name",
        "user.name",
        "user.email",
        "user.team",
        "user.id",
        "user.team_id",
    ];
    assert_eq!(sources("accounts"), everywhere);
    let of_email = sources("contacts.emails");
    assert!(of_email.contains(&"parent.fields.last_name".to_owned()));
    assert!(!of_email.iter().any(|key| key.starts_with("parent.parent")));

    let copy = |source: &str| json!({ "mode": "copy", "source": source });
    let input = |fields: Value| json!({ "target": "accounts.addresses", "labels": { "fr": "Copie" }, "fields": fields });
    for source in [
        "parent.extended.headcount",
        "parent.fields.status",
        "parent.fields.gone",
        "parent.parent.parent.fields.name",
    ] {
        let answer = admin
            .send("POST", PRESETS, input(json!({ "city": copy(source) })))
            .await;
        let expected = (422, "fields.city", "unsuited_preset_source");
        assert_eq!(why(&answer), expected, "{source}");
    }
    let fields = json!({
        "line1": copy("parent.fields.name"),
        "line2": copy("parent.extended.brand"),
        "city": copy("parent.parent.fields.name"),
        "postal_code": copy("parent.parent.extended.brand"),
        "country": copy("company.country"),
    });
    let preset = make(&admin, input(fields)).await;
    let profiles = admin.ok("GET", "/profiles", Value::Null).await;
    give(&admin, &profiles[0], &[(&preset, true)]).await;

    let account = async |name: &str, brand: Value, parent: Value| {
        let input = json!({ "name": name, "status": "prospect", "parent_id": parent,
                            "assigned_user_id": null, "extended": { "brand": brand } });
        admin.ok("POST", "/accounts", input).await["id"].clone()
    };
    let top = account("Groupe Durand", json!("Durand"), Value::Null).await;
    let below = account("Aciéries", Value::Null, top.clone()).await;
    let asked = |target: &str, parent: &Value| {
        let parent = parent.as_str().unwrap();
        format!("{AVAILABLE}?target={target}&parent={parent}")
    };
    let copied = async |client: &Client, parent: &Value| {
        let path = asked("accounts.addresses", parent);
        client.ok("GET", &path, Value::Null).await[0]["fields"].clone()
    };
    // What a record lacks is left as it is without a preset.
    assert_eq!(
        copied(&admin, &below).await,
        json!({ "line1": "Aciéries", "city": "Groupe Durand",
                "postal_code": "Durand", "country": "FR" })
    );
    assert_eq!(
        copied(&admin, &top).await,
        json!({ "line1": "Groupe Durand", "line2": "Durand", "country": "FR" })
    );
    // Without a parent, with one that does not exist, and for another object.
    let only = json!({ "country": "FR" });
    let all = admin.ok("GET", AVAILABLE, Value::Null).await;
    assert_eq!(all[0]["fields"], only);
    let nothing = json!("00000000-0000-0000-0000-000000000000");
    assert_eq!(copied(&admin, &nothing).await, only);
    let others = asked("contacts.emails", &below);
    assert_eq!(admin.ok("GET", &others, Value::Null).await, json!([]));

    // The property that is copied is used.
    let (schema, field) = (schema.as_str().unwrap(), field.as_str().unwrap());
    let path = format!("/schemas/{schema}/fields/{field}");
    let answer = admin.send("DELETE", &path, Value::Null).await;
    assert_eq!(answer.0, 409, "{}", answer.1);
    assert_eq!(answer.1["error"]["used_by"][0]["object"], "preset");

    // Someone who only sees their own accounts.
    let role = json!({ "name": "Sales", "permissions": ["accounts.read", "accounts.write"],
                       "scopes": { "accounts.read": "own" } });
    let role = admin.ok("POST", "/roles", role).await;
    let profile = json!({ "name": "Sales", "role_id": role["id"], "team_id": null });
    let profile = admin.ok("POST", "/profiles", profile).await;
    give(&admin, &profile, &[(&preset, true)]).await;
    let token = invite(&admin, "bob@example.com", &profile).await;
    let session = accept(&app, &token, "Bob").await.1;
    let bob = member(&app, &session, tenant_id);
    assert_eq!(copied(&bob, &below).await, only);
    // His own is seen, and not its group.
    let own = json!({ "name": "À Bob", "status": "prospect", "parent_id": top,
                      "assigned_user_id": session["user"]["id"] });
    let own = admin.ok("POST", "/accounts", own).await["id"].clone();
    let seen = json!({ "line1": "À Bob", "country": "FR" });
    assert_eq!(copied(&bob, &own).await, seen);
}

#[sqlx::test(migrations = false)]
async fn a_preset_copies_from_whoever_opens_the_form(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (tenant_id, admin) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let schema = schema(&admin).await;
    add_field(&admin, &schema, "seller", "Vendeur", "text").await;
    let copy = |source: &str| json!({ "mode": "copy", "source": source });
    let input = |fields: Value, extended: Value| {
        json!({ "target": "accounts", "labels": { "fr": "Moi" },
                "fields": fields, "extended": extended })
    };
    // A text is no country.
    let wrong = json!({ "target": "accounts.addresses", "labels": { "fr": "Moi" },
                        "fields": { "country": copy("user.name") } });
    let answer = admin.send("POST", PRESETS, wrong).await;
    let expected = (422, "fields.country", "unsuited_preset_source");
    assert_eq!(why(&answer), expected);

    let fields = json!({ "name": copy("user.team"), "registration_number": copy("user.name") });
    let preset = make(
        &admin,
        input(fields, json!({ "seller": copy("user.email") })),
    )
    .await;
    let team = json!({ "name": "Nord" });
    let team = admin.ok("POST", "/teams", team).await;
    let role = json!({ "name": "Sales", "permissions": ["accounts.read", "accounts.write"] });
    let role = admin.ok("POST", "/roles", role).await;
    let profile = json!({ "name": "Nord", "role_id": role["id"], "team_id": team["id"] });
    let profile = admin.ok("POST", "/profiles", profile).await;
    let profiles = admin.ok("GET", "/profiles", Value::Null).await;
    let first = profiles.as_array().unwrap().iter();
    let own = first.clone().find(|one| one["builtin"] == "admin").unwrap();
    for profile in [own, &profile] {
        give(&admin, profile, &[(&preset, true)]).await;
    }
    let token = invite(&admin, "bob@example.com", &profile).await;
    let session = accept(&app, &token, "Bob").await.1;
    let bob = member(&app, &session, tenant_id);

    let now = async |client: &Client| {
        let all = client.ok("GET", AVAILABLE, Value::Null).await;
        (all[0]["fields"].clone(), all[0]["extended"].clone())
    };
    let of_bob = json!({ "name": "Nord", "registration_number": "Bob" });
    let seller = |email: &str| json!({ "seller": email });
    assert_eq!(now(&bob).await, (of_bob, seller("bob@example.com")));
    // The same preset for someone else, who has no team.
    let (fields, extended) = now(&admin).await;
    assert_eq!(extended, seller("ada@example.com"));
    assert!(fields["name"].is_null() && fields["registration_number"].is_string());
}
