//! The modules that a tenant makes in a copy, then puts in production.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::{BACKUPS, go_back, join, join_as, put};
use crate::batches::{BATCH, CLOSE, lines, locks, norelia, open};
use crate::common::{Client, as_tenant, db, inside};
use crate::copies::{Company, ENVIRONMENTS, reason};
use crate::updates::update_of;

pub const MODULES: &str = "/schemas/modules";

pub fn module(key: &str, name: &str, needs: &[&str]) -> Value {
    json!({ "key": key, "labels": { "fr": name }, "descriptions": {}, "needs": needs })
}

/// The same, once it exists.
pub fn change(name: &str, needs: &[&str]) -> Value {
    json!({ "labels": { "fr": name }, "descriptions": {}, "needs": needs })
}

fn path(key: &str) -> String {
    format!("{MODULES}/{key}")
}

/// Code, field and reason of a refusal.
pub fn why(answer: &(StatusCode, Value)) -> (u16, String, String) {
    let text = |name: &str| answer.1["error"][name].as_str().unwrap_or("-").to_owned();
    (answer.0.as_u16(), text("field"), text("reason"))
}

pub fn refusal(status: u16, field: &str, reason: &str) -> (u16, String, String) {
    (status, field.to_owned(), reason.to_owned())
}

async fn keys(client: &Client) -> Vec<String> {
    let all = client.ok("GET", MODULES, Value::Null).await;
    let keys = all.as_array().unwrap().iter();
    keys.map(|one| one["key"].as_str().unwrap().to_owned())
        .collect()
}

/// Hugo, with a role that has these permissions there.
pub async fn hugo(claire: &Client, permissions: Value) -> (Client, Value) {
    let role = json!({ "name": "Métier", "permissions": permissions });
    let role = claire.ok("POST", "/roles", role).await;
    (join_as(claire, "hugo", &role["id"]).await, role)
}

async fn profile_of_hugo(client: &Client) -> Value {
    let profiles = client.ok("GET", "/profiles", Value::Null).await;
    let mut profiles = profiles.as_array().unwrap().iter();
    let profile = profiles.find(|profile| profile["name"] == "hugo");
    profile.unwrap()["id"].clone()
}

/// Norelia, with a copy where Hugo may make modules.
async fn ready(db: &crm_kernel::Db) -> (Company, Value, Client) {
    let norelia = norelia(db).await;
    let (hugo, _) = hugo(&norelia.client, json!(["schemas.create_modules"])).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    // The profile and its role came with the settings.
    let recette = norelia.within(&copy);
    let profile = profile_of_hugo(&recette).await;
    let members = recette.ok("GET", "/users", Value::Null).await;
    drop(hugo);
    assert_eq!(members.as_array().unwrap().len(), 1, "{members}");
    let hugo = join(&recette, "hugo.recette", &profile).await;
    (norelia, copy, hugo)
}

#[sqlx::test(migrations = false)]
async fn a_role_makes_modules_and_nothing_more(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, hugo) = ready(&db).await;
    let claire = &norelia.client;
    let recette = norelia.within(&copy);
    // The right comes with the one it needs.
    let access = format!("/auth/access/{}", copy["id"].as_str().unwrap());
    let shown = hugo.ok("GET", &access, Value::Null).await;
    let mut given = shown["permissions"].as_array().unwrap().clone();
    given.sort_by_key(ToString::to_string);
    assert_eq!(
        given,
        [json!("schemas.create_modules"), json!("schemas.write")]
    );
    assert_eq!(shown["changes_settings"], true);

    // Without a batch, nothing is made.
    let opportunities = module("opportunities", "Opportunités", &[]);
    let answer = hugo.send("POST", MODULES, opportunities.clone()).await;
    assert_eq!(why(&answer), refusal(409, "-", "settings_locked"));
    assert_eq!(hugo.ok("GET", BATCH, Value::Null).await, Value::Null);
    open(&hugo).await;
    assert_eq!(locks(&hugo).await, (json!(false), json!(true)));
    let made = hugo.ok("POST", MODULES, opportunities).await;
    assert_eq!(made, module("opportunities", "Opportunités", &[]));
    let shown = hugo.ok("GET", BATCH, Value::Null).await;
    assert_eq!(shown["opening"]["author"], "hugo.recette");
    assert_eq!(lines(&shown), ["added Module Opportunités"]);

    // What was changed may be the work of someone else: only an administrator
    // throws it away.
    let answer = hugo.send("DELETE", BATCH, Value::Null).await;
    assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));
    assert_eq!(keys(&hugo).await, ["opportunities"]);
    assert_eq!(locks(&hugo).await, (json!(false), json!(true)));

    // Nothing else of the environments, nor of the other settings.
    let id = copy["id"].as_str().unwrap();
    let update = update_of(&copy);
    let copying = norelia.input("Essais");
    let repository = json!({ "url": "https://example.com/r", "username": null, "key": "k" });
    let role = json!({ "name": "Tout", "permissions": [] });
    let forbidden = async |client: &Client| {
        for (method, path, body) in [
            ("GET", ENVIRONMENTS, Value::Null),
            ("POST", ENVIRONMENTS, copying.clone()),
            ("DELETE", &format!("{ENVIRONMENTS}/{id}"), Value::Null),
            ("GET", &update, Value::Null),
            ("POST", &update, json!({ "version": 2, "choices": {} })),
            ("POST", "/environments/version", Value::Null),
            ("GET", BACKUPS, Value::Null),
            ("POST", &format!("{BACKUPS}/{id}"), Value::Null),
            ("PUT", "/environments/repository", repository.clone()),
            ("POST", "/environments/repository/check", Value::Null),
            ("POST", "/roles", role.clone()),
        ] {
            let answer = client.send(method, path, body).await;
            assert_eq!(answer.0, 403, "{method} {path} {}", answer.1);
        }
    };
    forbidden(&hugo).await;
    let made = hugo.ok("POST", CLOSE, json!({ "name": "Modules" })).await;
    assert!(made["number"].is_number());
    assert_eq!(locks(&hugo).await, (json!(true), json!(false)));
    forbidden(&hugo).await;

    // One where nothing changed is given up without any harm.
    open(&hugo).await;
    hugo.ok("DELETE", BATCH, Value::Null).await;
    assert_eq!(locks(&hugo).await, (json!(true), json!(false)));

    // The right is of no use in the production, even with the same role.
    let profile = profile_of_hugo(claire).await;
    let gaelle = join(claire, "gaelle", &profile).await;
    for (method, path) in [("GET", BATCH), ("POST", BATCH), ("DELETE", BATCH)] {
        let status = gaelle.status(method, path, Value::Null).await;
        assert_eq!(status, 404, "{method}");
    }
    let answer = gaelle.send("POST", MODULES, module("a", "A", &[])).await;
    assert_eq!(why(&answer), refusal(409, "-", "settings_locked"));
    forbidden(&gaelle).await;

    // Without the right, everything is only read.
    let role = json!({ "name": "Champs", "permissions": ["schemas.write"] });
    open(&recette).await;
    let role = recette.ok("POST", "/roles", role).await;
    let ines = join_as(&recette, "ines", &role["id"]).await;
    let shown = ines.ok("GET", &access, Value::Null).await;
    assert_eq!(shown["changes_settings"], false);
    assert_eq!(keys(&ines).await, ["opportunities"]);
    for (method, path, body) in [
        ("POST", MODULES, module("a", "A", &[])),
        ("PUT", &path("opportunities"), change("Affaires", &[])),
        ("GET", BATCH, Value::Null),
        ("POST", BATCH, Value::Null),
        ("DELETE", BATCH, Value::Null),
        ("POST", CLOSE, json!({ "name": "Rien" })),
    ] {
        let answer = ines.send(method, path, body).await;
        assert_eq!(
            why(&answer),
            refusal(403, "-", "missing_permission"),
            "{method} {path}"
        );
    }
}

#[sqlx::test(migrations = false)]
async fn a_production_without_copies_makes_no_module(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    assert_eq!(locks(claire).await, (json!(false), json!(false)));
    let answer = claire.send("POST", MODULES, module("a", "A", &[])).await;
    assert_eq!(why(&answer), refusal(409, "-", "only_in_copy"));
    assert_eq!(keys(claire).await, Vec::<String>::new());
}

#[sqlx::test(migrations = false)]
async fn names_keys_and_needs_are_checked(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    open(&recette).await;
    let quotes = module("quotes", "Devis", &["base"]);
    recette.ok("POST", MODULES, quotes).await;

    for (input, field, status, reason) in [
        (module("", "Un", &[]), "key", 422, "required"),
        (module("Été", "Un", &[]), "key", 422, "key_format"),
        (module("3d", "Un", &[]), "key", 422, "key_format"),
        (module(&"a".repeat(51), "Un", &[]), "key", 422, "too_long"),
        (module("one", " ", &[]), "labels.fr", 422, "required"),
        (module("quotes", "Un", &[]), "key", 409, "module_key_taken"),
        (
            module("one", "DEVIS", &[]),
            "labels.fr",
            409,
            "module_exists",
        ),
        // Those of the program count too.
        (
            module("one", "Module de base", &[]),
            "labels.fr",
            409,
            "module_exists",
        ),
        (
            module("one", "Un", &["ghost"]),
            "needs.ghost",
            422,
            "unknown_module",
        ),
        (
            module("one", "Un", &["one"]),
            "needs.one",
            409,
            "module_circle",
        ),
    ] {
        let answer = recette.send("POST", MODULES, input).await;
        assert_eq!(why(&answer), refusal(status, field, reason), "{}", answer.1);
    }
    for key in [
        "base",
        "accounts",
        "schemas",
        "kernel",
        "public",
        "pg_mine",
        "information_schema",
    ] {
        let answer = recette.send("POST", MODULES, module(key, "Un", &[])).await;
        let expected = refusal(409, "key", "module_key_reserved");
        assert_eq!(why(&answer), expected, "{key}");
    }
    let answer = recette.send("POST", MODULES, module("quotes", "Un", &[]));
    assert_eq!(answer.await.1["error"]["name"]["fr"], "Devis");

    // Two, then three: whichever closes the circle is refused, with the way.
    recette
        .ok("POST", MODULES, module("orders", "Commandes", &["quotes"]))
        .await;
    recette
        .ok(
            "POST",
            MODULES,
            module("invoices", "Factures", &["orders", "base", "base"]),
        )
        .await;
    for (needs, expected) in [
        (["orders"], vec!["Commandes", "Devis"]),
        (["invoices"], vec!["Factures", "Commandes", "Devis"]),
    ] {
        let input = change("Devis", &needs);
        let answer = recette.send("PUT", &path("quotes"), input).await;
        let field = format!("needs.{}", needs[0]);
        assert_eq!(why(&answer), refusal(409, &field, "module_circle"));
        let way = answer.1["error"]["path"].as_array().unwrap();
        let way: Vec<_> = way.iter().map(|name| name["fr"].clone()).collect();
        assert_eq!(way, expected);
    }

    // Its grid tells the same before anyone tries.
    let form = format!("{}/form", path("quotes"));
    let form = recette.ok("GET", &form, Value::Null).await;
    assert_eq!(form["action"]["key"], "update");
    assert_eq!(form["action"]["off"], Value::Null);
    let parameters = form["parameters"].as_array().unwrap().iter();
    let needs: Vec<_> = parameters.filter(|one| one["group"] == "needs").collect();
    let keys: Vec<_> = needs
        .iter()
        .map(|one| one["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["needs.base", "needs.orders", "needs.invoices"]);
    assert_eq!(needs[0]["off"], Value::Null);
    assert!(needs[0]["detail"].to_string().contains("Comptes"));
    assert_eq!(needs[2]["off"]["reason"], "module_circle");
    let way = needs[2]["off"]["path"].as_array().unwrap().iter();
    let way: Vec<_> = way.map(|name| name["fr"].as_str().unwrap()).collect();
    assert_eq!(way, ["Factures", "Commandes", "Devis"]);
    // A new one is in no circle.
    let new = recette
        .ok("GET", "/schemas/new-module/form", Value::Null)
        .await;
    assert_eq!(new["action"]["key"], "add_module");
    let parameters = new["parameters"].as_array().unwrap().iter();
    assert!(parameters.clone().all(|one| one["off"].is_null()));
    assert!(parameters.clone().any(|one| one["key"] == "needs.quotes"));

    // The rest can change, and a module can need nothing any more.
    let input = json!({ "labels": { "fr": "Devis clients", "en": "Quotes" }, "needs": [],
                        "descriptions": { "fr": " Ce qui est proposé ", "en": "" } });
    let shown = recette.ok("PUT", &path("quotes"), input).await;
    let expected = json!({ "key": "quotes", "needs": [],
                           "labels": { "fr": "Devis clients", "en": "Quotes" },
                           "descriptions": { "fr": "Ce qui est proposé" } });
    assert_eq!(shown, expected);
    let with_key = module("other", "Devis", &[]);
    let answer = recette.send("PUT", &path("quotes"), with_key).await;
    assert!(answer.0.is_client_error());
    let answer = recette
        .send("PUT", &path("ghost"), change("Rien", &[]))
        .await;
    assert_eq!(answer.0, 404);

    // The journal tells the names of what is needed.
    let shown = recette
        .ok("GET", "/events?object=module", Value::Null)
        .await;
    let events = shown.as_array().unwrap();
    assert_eq!(events[0]["event"], "module.updated");
    let factures = events.iter().find(|one| one["title"]["fr"] == "Factures");
    let event = format!("/events/{}", factures.unwrap()["id"].as_str().unwrap());
    let shown = recette.ok("GET", &event, Value::Null).await;
    assert!(
        shown.to_string().contains("Module de base, Commandes"),
        "{shown}"
    );
}

/// The files of the last version, by path.
pub async fn files(pool: &PgPool, norelia: &Company) -> Value {
    let mut tx = as_tenant(pool, norelia.id).await;
    let files = "SELECT files FROM system.settings_version_files f
                 JOIN system.settings_versions v ON v.id = f.version_id
                 ORDER BY number DESC LIMIT 1";
    sqlx::query_scalar(files).fetch_one(&mut *tx).await.unwrap()
}

#[sqlx::test(migrations = false)]
async fn modules_go_to_production_and_back(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, hugo) = ready(&db).await;
    let claire = &norelia.client;
    let base = copy["version"]["number"].as_i64().unwrap();
    open(&hugo).await;
    for one in [
        module("quotes", "Devis", &["base"]),
        module("opportunities", "Opportunités", &["base", "quotes"]),
    ] {
        hugo.ok("POST", MODULES, one).await;
    }
    let shown = hugo.ok("GET", BATCH, Value::Null).await;
    let mut told = lines(&shown);
    told.sort();
    assert_eq!(told, ["added Module Devis", "added Module Opportunités"]);
    let needs = json!({ "fr": "Module de base, Devis" });
    let fields = shown["changes"].as_array().unwrap().iter();
    let mut fields = fields.flat_map(|change| change["fields"].as_array().unwrap());
    let found = fields.any(|field| field["after_title"]["fr"] == needs["fr"]);
    assert!(found, "{shown}");
    hugo.ok("POST", CLOSE, json!({ "name": "Modules" })).await;

    // Each one in its own folder.
    let stored = files(&pool, &norelia).await;
    let file = |path: &str| -> Value {
        let text = stored[path].as_str().unwrap_or_else(|| panic!("{path}"));
        serde_json::from_str(text).unwrap()
    };
    let own = file("modules/opportunities/schemas.modules.json");
    assert_eq!(own.as_array().unwrap().len(), 1);
    assert_eq!(own[0]["needs"], json!(["base", "quotes"]));
    assert_eq!(
        file("modules/quotes/schemas.modules.json")[0]["key"],
        "quotes"
    );
    assert!(stored["settings/schemas.modules.json"].is_null());

    // Both together, and with another copy after that.
    put(claire, &copy, base + 1).await;
    assert_eq!(keys(claire).await, ["opportunities", "quotes"]);
    let expected = hugo.ok("GET", MODULES, Value::Null).await;
    assert_eq!(claire.ok("GET", MODULES, Value::Null).await, expected);
    let answer = claire
        .send("PUT", &path("quotes"), change("Autre", &[]))
        .await;
    assert_eq!(why(&answer), refusal(409, "-", "settings_locked"));
    let second = norelia.copy(norelia.input("Essais")).await;
    let essais = norelia.within(&second);
    assert_eq!(essais.ok("GET", MODULES, Value::Null).await, expected);

    // Abandoning puts them back as they were.
    let recette = norelia.within(&copy);
    open(&recette).await;
    let input = change("Devis clients", &[]);
    recette.ok("PUT", &path("quotes"), input.clone()).await;
    recette
        .ok("POST", MODULES, module("claims", "Réclamations", &[]))
        .await;
    recette.ok("DELETE", BATCH, Value::Null).await;
    assert_eq!(recette.ok("GET", MODULES, Value::Null).await, expected);

    // The backup made before a change gives them back.
    open(&hugo).await;
    hugo.ok("PUT", &path("quotes"), input).await;
    let shown = hugo.ok("GET", BATCH, Value::Null).await;
    assert_eq!(lines(&shown), ["changed Module Devis clients (Devis)"]);
    hugo.ok("POST", CLOSE, json!({ "name": "Nom" })).await;
    put(claire, &copy, base + 2).await;
    assert_ne!(claire.ok("GET", MODULES, Value::Null).await, expected);
    let backups = claire.ok("GET", BACKUPS, Value::Null).await;
    go_back(claire, &backups[0]).await;
    assert_eq!(claire.ok("GET", MODULES, Value::Null).await, expected);
}

#[sqlx::test(migrations = false)]
async fn a_module_never_goes_without_what_it_needs(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let base = copy["version"]["number"].as_i64().unwrap();
    let recette = norelia.within(&copy);
    open(&recette).await;
    for one in [
        module("quotes", "Devis", &[]),
        module("opportunities", "Opportunités", &["quotes"]),
    ] {
        recette.ok("POST", MODULES, one).await;
    }
    // Nothing in the program does it.
    let database = inside(&pool, "Recette").await;
    let mut tx = database.begin().await.unwrap();
    sqlx::raw_sql(
        "SELECT set_config('app.operation_id', gen_random_uuid()::text, true),
                set_config('app.actor', 'test', true);
         INSERT INTO kernel.events (operation_id, actor, kind, entity_id, version, tracking_id)
         SELECT kernel.current_operation(), 'test', 'module.updated', id, 1, 0
         FROM schemas.modules;
         DELETE FROM schemas.modules WHERE key = 'quotes';",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    recette
        .ok("POST", CLOSE, json!({ "name": "Incomplet" }))
        .await;
    let input = json!({ "version": base + 1, "choices": {} });
    let answer = claire.send("POST", &update_of(&copy), input).await;
    assert_eq!(reason(&answer), (409, "needed_module_missing"));
    let refused = &answer.1["error"];
    assert_eq!(refused["name"]["fr"], "Opportunités");
    assert_eq!(refused["needed"], "quotes");
    assert_eq!(keys(claire).await, Vec::<String>::new());

    // With it, both pass.
    open(&recette).await;
    recette
        .ok("POST", MODULES, module("quotes", "Devis", &[]))
        .await;
    recette
        .ok("POST", CLOSE, json!({ "name": "Complet" }))
        .await;
    put(claire, &copy, base + 2).await;
    assert_eq!(keys(claire).await, ["opportunities", "quotes"]);
}

#[sqlx::test(migrations = false)]
async fn a_company_never_sees_the_modules_of_another(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    open(&recette).await;
    let quotes = module("quotes", "Devis", &[]);
    recette.ok("POST", MODULES, quotes).await;
    let claire = &norelia.client;
    let other = claire.create_tenant(json!({ "name": "Forges" })).await;
    let tenants = other["tenants"].as_array().unwrap();
    let forges = tenants.iter().find(|one| one["name"] == "Forges").unwrap();
    let forges = norelia.within(forges);
    assert_eq!(keys(&forges).await, Vec::<String>::new());
    // Nor does the production, until it is put there.
    assert_eq!(keys(claire).await, Vec::<String>::new());
}
