//! Programs make the pages of a module, open them and set them.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::hold;
use crate::common::{Client, db};
use crate::modules::{refusal, why};
use crate::modules_building::{asked, at, names, parameter};
use crate::modules_fields::given;
use crate::modules_lists::{act, wrongs};
use crate::modules_menus::{element, menu};
use crate::modules_view::{column, found, line, opened, section, value};
use crate::objects::{close, ready};
use crate::views::program;

const RIGHTS: [&str; 4] = [
    "schemas.write",
    "schemas.create_modules",
    "accounts.read",
    "contacts.read",
];
const PAGES: &str = "/widgets/pages";

async fn page(client: &Client, key: &str) -> Value {
    let all = client.ok("GET", PAGES, Value::Null).await;
    let mut all = all.as_array().unwrap().iter();
    all.find(|one| one["key"] == key)
        .unwrap_or(&Value::Null)
        .clone()
}

/// The value that this parameter offers under this label.
pub fn choice(form: &Value, name: &str, label: &str) -> Value {
    let all = parameter(form, name)["values"].as_array().unwrap();
    let found = all.iter().find(|one| one["text"] == label);
    found.unwrap_or_else(|| panic!("no {label} in {form}"))["key"].clone()
}

pub async fn confirmation(client: &Client, on: &Value, action: &str) -> String {
    let asked = asked(client, Some(on), action).await;
    asked["confirmation"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrations = false)]
async fn a_program_makes_a_page_and_sets_it(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let sales = found(&claude, "", "Ventes").await;
    let make = |values: Value| {
        let (claude, key) = (&claude, sales["key"].clone());
        async move { act(claude, &key, "add_page", values).await }
    };

    // Only the administrator sees it, and it is not in the menu.
    let (_, made) = make(json!({ "labels.fr": "Test", "labels.en": "Test" })).await;
    let note = made["note"].as_str().unwrap();
    assert!(note.contains("Seul l'administrateur la voit"), "{made}");
    assert!(note.contains("pas dans le menu"), "{made}");
    let kept = page(&recette, "test").await;
    assert_eq!(
        (&kept["in_menu"], &kept["roles"], &kept["kind"]),
        (&json!(false), &json!([]), &json!("widgets"))
    );
    let key = made["key"].clone();
    let test = element(&claude, "Ventes", "page", "Test").await;
    assert_eq!(test["key"], key);
    assert_eq!(section(&test, "content")["total"], 0);
    assert_eq!(menu(&test), ["update", "add_section", "arrange", "delete"]);
    assert_eq!(test["actions"][3]["label"], "Supprimer la page");

    // Another of the same name, and one that no one named.
    let answer = make(json!({ "labels.fr": "Test", "labels.en": "Other" })).await;
    assert_eq!(
        wrongs(&answer),
        [("labels.fr".into(), "page_exists".into())]
    );
    let answer = make(json!({})).await;
    assert!(
        wrongs(&answer).contains(&("labels.fr".into(), "required".into())),
        "{answer:?}"
    );

    // Its place is only asked once it is in the menu.
    let form = asked(&claude, Some(&key), "update").await;
    let asked_for = names(&form["parameters"], "name");
    assert!(!asked_for.contains(&"follows".to_owned()), "{form}");
    let roles = recette.ok("GET", "/roles", Value::Null).await;
    let role = json!({ "name": "Commercial", "permissions": ["accounts.read"] });
    let role = recette.ok("POST", "/roles", role).await["id"].clone();
    let seen_by = format!("roles.{}", role.as_str().unwrap());
    let form = given(&claude, &key, "update", json!({ "in_menu": true })).await;
    let follows = choice(&form, "follows", "Comptes");
    let set = json!({ "in_menu": true, "follows": follows, &seen_by: true });
    let done = act(&claude, &key, "update", set).await;
    assert_eq!(done.0, 200, "{done:?}");
    let kept = page(&recette, "test").await;
    assert_eq!(
        (&kept["in_menu"], &kept["follows"], &kept["roles"]),
        (&json!(true), &follows, &json!([role]))
    );

    // What is not given is kept, the roles too. Those that see everything are not given.
    let done = act(&claude, &key, "update", json!({ "labels.fr": "Essai" })).await;
    assert_eq!(done.0, 200, "{done:?}");
    let kept = page(&recette, "test").await;
    assert_eq!(kept["labels"]["fr"], "Essai");
    assert_eq!(
        (&kept["in_menu"], &kept["follows"], &kept["roles"]),
        (&json!(true), &follows, &json!([role]))
    );
    let admin = roles.as_array().unwrap().iter();
    let admin = admin.filter(|one| one["is_admin"] == true);
    let admin = admin.map(|one| one["id"].as_str().unwrap()).next().unwrap();
    let all = json!({ format!("roles.{admin}"): false });
    let answer = act(&claude, &key, "update", all).await;
    assert_eq!(wrongs(&answer)[0].1, "unknown_parameter");
    let test = opened(&claude, &made).await;
    assert_eq!(value(&test, "follows")["text"], "Comptes");
    assert_eq!(value(&test, "roles")[0]["name"], "Commercial");

    // Someone changed who sees it since it was described.
    let before = asked(&claude, Some(&key), "update").await;
    let none = json!({ &seen_by: false });
    assert_eq!(act(&claude, &key, "update", none).await.0, 200);
    let late = json!({ "values": { "labels.fr": "Trop tard" }, "request": before["request"] });
    let answer = claude.send("POST", &at(Some(&key), "update"), late).await;
    assert_eq!(why(&answer), refusal(409, "-", "changed_since"));
    assert_eq!(page(&recette, "test").await["labels"]["fr"], "Essai");
    let back = json!({ &seen_by: true });
    assert_eq!(act(&claude, &key, "update", back).await.0, 200);

    // A title groups others: it has nothing on it, and is not under another.
    let title = json!({ "labels.fr": "Pilotage", "labels.en": "Board", "kind": "title" });
    let (_, title) = make(title).await;
    let board = opened(&claude, &title).await;
    assert!(board["sections"].as_array().unwrap().is_empty(), "{board}");
    assert_eq!(board["actions"][1]["label"], "Supprimer le titre");
    let form = asked(&claude, Some(&title["key"]), "update").await;
    let of_title = names(&form["parameters"], "name");
    assert!(!of_title.contains(&"under".to_owned()), "{of_title:?}");
    let form = asked(&claude, Some(&key), "update").await;
    let screen = "m_sales:page:board";
    assert_eq!(choice(&form, "under", "Pilotage"), screen);
    let under = act(&claude, &key, "update", json!({ "under": screen })).await;
    assert_eq!(under.0, 200, "{under:?}");
    let kept = page(&recette, "test").await;
    // The others there are not the same.
    assert_eq!(
        (&kept["under"], &kept["follows"]),
        (&json!(screen), &Value::Null)
    );
    let told = confirmation(&claude, &title["key"], "delete").await;
    assert!(told.contains("premier niveau"), "{told}");

    // What goes, as the screen says it. Nothing is gone until then.
    let told = confirmation(&claude, &key, "delete").await;
    assert_eq!(
        told,
        "Elle quitte le menu des rôles Administrateur et Commercial. Ses widgets restent dans le module."
    );
    assert_eq!(page(&recette, "test").await["key"], "test");
    let gone = act(&claude, &key, "delete", json!({})).await;
    assert_eq!(gone.0, 200, "{gone:?}");
    assert_eq!(page(&recette, "test").await, Value::Null);
    assert_eq!(
        claude
            .get(&format!(
                "/v1/views/modules/records/{}",
                key.as_str().unwrap()
            ))
            .await
            .0,
        404
    );
}

#[sqlx::test(migrations = false)]
async fn a_program_reads_what_is_on_a_page(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;

    // That of the records: nobody made it, and nobody deletes it.
    let name = "Fiche « Opportunité »";
    let deal = element(&claude, "Ventes", "page", name).await;
    assert_eq!(menu(&deal), ["add_section", "arrange"]);
    assert_eq!(value(&deal, "arranged"), false);
    let content = section(&deal, "content");
    let kinds: Vec<_> = content["lines"].as_array().unwrap().iter().collect();
    let sections = kinds
        .iter()
        .filter(|one| one["values"]["type"]["key"] == "section");
    assert_eq!(sections.count(), 2, "{content}");
    assert!(column(content, "name").contains("Responsable"), "{content}");
    assert_eq!(line(content, "Historique")["values"]["level"], 2);

    // Once someone arranged it.
    let path = "/widgets/screens/m_sales:deal/layout";
    let layout = recette.ok("GET", path, Value::Null).await;
    let sections = json!([{ "key": "top", "width": "half", "arrangement": "tabs", "tabs": [
        { "key": "first", "labels": { "fr": "Premier" }, "sections": [
            { "key": "inside", "labels": { "fr": "Dedans" }, "width": "full", "arrangement": "top" }
        ] }] }]);
    let input = json!({ "version": layout["version"], "sections": sections });
    recette.ok("PUT", path, input).await;
    let deal = opened(&claude, &deal).await;
    let content = section(&deal, "content");
    let first = line(content, "Premier");
    assert_eq!(
        (&first["values"]["within"], &first["values"]["level"]),
        (&json!("top"), &json!(2))
    );
    let inside = line(content, "Dedans");
    assert_eq!(
        (&inside["values"]["within"], &inside["values"]["level"]),
        (&json!("first"), &json!(3))
    );
    assert_eq!(inside["values"]["settings"]["width"], "full");
    // What nobody placed is at the end.
    assert!(column(content, "name").contains("Historique"), "{content}");

    assert_eq!(menu(&deal), ["add_section", "arrange", "reset_layout"]);
    let told = confirmation(&claude, &deal["key"], "reset_layout").await;
    assert!(told.contains("Aucun widget n'est supprimé"), "{told}");
    let before = asked(&claude, Some(&deal["key"]), "reset_layout").await;
    let done = act(&claude, &deal["key"], "reset_layout", json!({})).await;
    assert_eq!(done.0, 200, "{done:?}");
    let layout = recette.ok("GET", path, Value::Null).await;
    assert_eq!(layout["version"], Value::Null);
    let as_it_came = opened(&claude, &deal).await;
    assert_eq!(menu(&as_it_came), ["add_section", "arrange"]);
    // There is nothing left to take back.
    let late = json!({ "values": {}, "request": before["request"] });
    let again = claude
        .send("POST", &at(Some(&deal["key"]), "reset_layout"), late)
        .await;
    assert_eq!(why(&again), refusal(404, "action", "unknown_action"));

    // Once nobody changes the settings any more, it is read, and not changed.
    let sales = found(&claude, "", "Ventes").await;
    let new = json!({ "labels.fr": "Test", "labels.en": "Test", "in_menu": true });
    let (_, made) = act(&claude, &sales["key"], "add_page", new).await;
    let note = made["note"].as_str().unwrap();
    assert!(note.contains("dans le menu. Seul"), "{made}");
    close(&recette).await;
    hold(&pool, "Recette").await;
    let test = opened(&claude, &made).await;
    assert_eq!(value(&test, "in_menu"), true);
    assert_eq!(
        menu(&test),
        ["update", "add_section", "arrange", "delete"].map(|one| format!("{one}: settings_locked"))
    );
    let sales = opened(&claude, &sales).await;
    assert!(menu(&sales).contains(&"add_page: settings_locked".to_owned()));
}
