//! Programs take a whole module away, and have back what is archived. Never for good.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{hold, open};
use crate::common::{Client, db};
use crate::modules::{MODULES, module};
use crate::modules_building::{asked, at};
use crate::modules_lists::{act, wrongs};
use crate::modules_menus::{element, menu};
use crate::modules_pages::confirmation;
use crate::modules_view::{found, line, opened, section};
use crate::objects::{add, close, field, object, schema_of};
use crate::removal::{SALES, apply, archived, delete, get, sold};
use crate::views::program;

const RIGHTS: [&str; 2] = ["schemas.write", "schemas.create_modules"];

async fn done(client: &Client, on: &Value, action: &str, values: Value) -> Value {
    let (status, made) = act(client, on, action, values).await;
    assert_eq!(status, StatusCode::OK, "{action}: {made}");
    made
}

async fn module_named(client: &Client, query: &str, name: &str) -> Value {
    opened(client, &found(client, query, name).await).await
}

/// Whether it can be taken away, or why not.
fn deletion(module: &Value) -> String {
    let all = menu(module).into_iter();
    let mut all = all.filter(|one| one.starts_with("delete"));
    all.next().unwrap_or_else(|| panic!("never: {module}"))
}

fn contains(text: &str, all: &[&str]) {
    for one in all {
        assert!(text.contains(one), "{one} in {text}");
    }
}

/// Everything that is inside, opened: what can be done with each thing.
async fn inside(client: &Client, module: &Value) -> Vec<(String, Vec<String>)> {
    let mut all = Vec::new();
    for part in module["sections"].as_array().unwrap() {
        // The other modules, and what the whole company shares.
        let name = part["name"].as_str().unwrap();
        let shared = ["needs", "needed_by", "guard", "preset", "norm"];
        if shared.contains(&name) {
            continue;
        }
        for line in part["lines"].as_array().into_iter().flatten() {
            let element = opened(client, line).await;
            if element["archived_at"] != Value::Null {
                let what = format!("{name} {}", element["name"]);
                all.push((what, menu(&element)));
            }
        }
    }
    all
}

#[sqlx::test(migrations = false)]
async fn a_program_takes_a_module_away(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette, _) = sold(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let sales = module_named(&claude, "", "Ventes").await;
    assert_eq!(deletion(&sales), "delete");

    // What goes with it, and what changes elsewhere. Nothing is done.
    let text = confirmation(&claude, &sales["key"], "delete").await;
    let gone = [
        "Ce qui part avec",
        "Opportunité",
        "Lignes",
        "Contrats",
        "Unités",
        "Suivi",
        "deals",
        "Grosse affaire",
        "Standard",
        "Ce qui change ailleurs",
        "Vente",
        "La production ne change pas encore",
    ];
    contains(&text, &gone);
    let answer = act(&claude, &sales["key"], "delete", json!({})).await;
    assert_eq!(wrongs(&answer), [("confirmed".into(), "required".into())]);
    let told = answer.1["error"]["action"]["confirmation"].as_str();
    contains(told.unwrap(), &gone);
    let no = json!({ "confirmed": false });
    let answer = act(&claude, &sales["key"], "delete", no).await;
    let refused = [("confirmed".into(), "confirmation_needed".into())];
    assert_eq!(wrongs(&answer), refused);
    found(&claude, "", "Ventes").await;

    // The one of the program stays.
    let base = module_named(&claude, "", "Module de base").await;
    assert_eq!(deletion(&base), "delete: supplied_by_crm");

    // So does one that another needs, which is named.
    let quotes = module("quotes", "Devis", &["sales"]);
    recette.ok("POST", MODULES, quotes).await;
    let sales = opened(&claude, &sales).await;
    assert_eq!(deletion(&sales), "delete: module_needed");
    let off = asked(&claude, Some(&sales["key"]), "delete").await;
    let text = "Le module « Devis » a besoin de celui-ci.";
    assert_eq!(off["unavailable"]["text"], text);
    let answer = act(&claude, &sales["key"], "delete", json!({})).await;
    assert_eq!(answer.1["error"]["reason"], "module_needed");
    assert_eq!(answer.1["error"]["by"]["fr"], "Devis");

    let yes = json!({ "confirmed": true });
    let quotes = found(&claude, "", "Devis").await;
    done(&claude, &quotes["key"], "delete", yes.clone()).await;
    let made = done(&claude, &sales["key"], "delete", yes).await;
    let note = made["note"].as_str().unwrap();
    contains(
        note,
        &["La production ne change pas encore", "une personne"],
    );
    let answer = claude.get(&at(Some(&sales["key"]), "delete")).await;
    assert_eq!(answer.0, StatusCode::NOT_FOUND);

    // Once the settings are locked, nothing goes.
    close(&recette).await;
    open(&recette).await;
    recette
        .ok("POST", MODULES, module("empty", "Vide", &[]))
        .await;
    close(&recette).await;
    hold(&pool, "Recette").await;
    let empty = module_named(&claude, "", "Vide").await;
    assert_eq!(deletion(&empty), "delete: settings_locked");
}

#[sqlx::test(migrations = false)]
async fn a_program_has_an_archived_module_back(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette, _) = archived(&db).await;
    // The rights of an administrator change nothing: nothing is deleted for good.
    let claude = program(&recette, &RIGHTS).await;
    let sales = module_named(&claude, "?archived=true", "Ventes").await;
    assert_eq!(menu(&sales), ["bring_back"]);
    assert!(
        section(&sales, "object")["total"] == 1,
        "what is in it is read: {sales}"
    );
    open(&recette).await;
    let sales = opened(&claude, &sales).await;
    assert_eq!(menu(&sales), ["bring_back"]);
    let all = inside(&claude, &sales).await;
    assert!(all.len() > 4, "{all:?}");
    for (what, actions) in &all {
        assert!(actions.is_empty(), "{what}: {actions:?}");
    }
    for gone in ["delete", "erase"] {
        let body = json!({ "values": {} });
        let path = at(Some(&sales["key"]), gone);
        let answer = claude.send("POST", &path, body).await;
        assert_eq!(answer.1["error"]["reason"], "unknown_action", "{answer:?}");
    }

    let action = asked(&claude, Some(&sales["key"]), "bring_back").await;
    assert_eq!(action["label"], "Rétablir");
    assert_eq!(action["parameters"], json!([]));
    let text = action["confirmation"].as_str().unwrap();
    let back = [
        "voici ce qui revient",
        "Opportunités",
        "Lignes",
        "Contrats",
        "Ce que la production retrouvera",
        "Opportunités (2)",
    ];
    contains(text, &back);
    let made = done(&claude, &sales["key"], "bring_back", json!({})).await;
    assert_eq!(made["name"], "sales");
    contains(made["note"].as_str().unwrap(), &["Opportunités (2)"]);
    let sales = module_named(&claude, "", "Ventes").await;
    assert_eq!(deletion(&sales), "delete");

    // Nothing of that is done in production.
    let there = program(&norelia.client, &RIGHTS).await;
    let sales = module_named(&there, "?archived=true", "Ventes").await;
    assert_eq!(menu(&sales), ["bring_back: settings_locked"]);
}

#[sqlx::test(migrations = false)]
async fn what_it_needs_comes_back_once_agreed(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette, _) = sold(&db).await;
    recette
        .ok("POST", MODULES, module("quotes", "Devis", &["sales"]))
        .await;
    add(&recette, "quotes", object("quote", "Devis", "Devis")).await;
    let fields = schema_of(&recette, "m_quotes.quote").await;
    let mut link = field("deal", "Affaire", "link");
    link["target"] = json!("m_sales.deal");
    recette.ok("POST", &fields, link).await;
    apply(&norelia, &copy, &recette, "erase").await;
    let quote = json!({ "name": "D-1", "assigned_user_id": null });
    let claire = &norelia.client;
    claire.ok("POST", "/records/quotes/quote", quote).await;
    open(&recette).await;
    delete(&recette, &format!("{MODULES}/quotes")).await;
    delete(&recette, SALES).await;
    apply(&norelia, &copy, &recette, "keep").await;
    open(&recette).await;

    let claude = program(&recette, &RIGHTS).await;
    let quotes = found(&claude, "?archived=true", "Devis").await;
    let text = confirmation(&claude, &quotes["key"], "bring_back").await;
    contains(&text, &["archivé aussi : Ventes", "Opportunités", "Devis"]);
    let answer = act(&claude, &quotes["key"], "bring_back", json!({})).await;
    assert_eq!(wrongs(&answer), [("confirmed".into(), "required".into())]);
    let still = get(&recette, "/schemas/archives").await;
    assert_eq!(still.as_array().unwrap().len(), 2);
    let yes = json!({ "confirmed": true });
    done(&claude, &quotes["key"], "bring_back", yes).await;
    assert_eq!(get(&recette, "/schemas/archives").await, json!([]));
}

#[sqlx::test(migrations = false)]
async fn an_object_or_a_table_comes_back_alone(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette, _) = sold(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let lines = element(&claude, "Ventes", "linked_table", "Lignes").await;
    let made = done(&claude, &lines["key"], "delete", json!({})).await;
    contains(
        made["note"].as_str().unwrap(),
        &["La production ne change pas encore"],
    );
    apply(&norelia, &copy, &recette, "keep").await;
    open(&recette).await;

    let aside = opened(&claude, &lines).await;
    assert_eq!(menu(&aside), ["bring_back"]);

    // Once its module is archived too, that one comes back first.
    delete(&recette, SALES).await;
    apply(&norelia, &copy, &recette, "keep").await;
    open(&recette).await;
    let aside = opened(&claude, &lines).await;
    assert_eq!(menu(&aside), ["bring_back: module_archived"]);
    let sales = found(&claude, "?archived=true", "Ventes").await;
    done(&claude, &sales["key"], "bring_back", json!({})).await;
    let aside = opened(&claude, &lines).await;
    assert_eq!(menu(&aside), ["bring_back"]);

    let text = confirmation(&claude, &lines["key"], "bring_back").await;
    contains(&text, &["ce qui revient", "Lignes (3)"]);
    done(&claude, &lines["key"], "bring_back", json!({})).await;
    let back = opened(&claude, &lines).await;
    assert_eq!(back["archived_at"], Value::Null);
    let sales = module_named(&claude, "", "Ventes").await;
    line(section(&sales, "linked_table"), "Lignes");
}
