//! What programs can do with what a module has: the menu of the right button, and nothing else.

use axum::Router;
use crm_kernel::building::Site;
use crm_kernel::culture::Names;
use crm_kernel::deeds::Deed;
use crm_kernel::elements::Kind;
use crm_kernel::events::BoxFuture;
use crm_kernel::{Db, Migration, Module, Registry, TenantTx};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::hold;
use crate::common::{Client, db, db_of};
use crate::modules::{MODULES, module, refusal, why};
use crate::modules_building::{asked, at, start};
use crate::modules_view::{found, line, opened, section};
use crate::objects::{DEALS, add, close, field, id, object, ready, schema_of};
use crate::views::{program, read};

const RIGHTS: [&str; 4] = [
    "schemas.write",
    "schemas.create_modules",
    "accounts.read",
    "m_sales:deal.read",
];

/// Each action, with the reason when it is not possible.
pub fn menu(record: &Value) -> Vec<String> {
    let actions = record["actions"].as_array().unwrap().iter();
    let told = actions.map(|one| {
        let name = one["name"].as_str().unwrap();
        match one["unavailable"]["reason"].as_str() {
            Some(reason) => format!("{name}: {reason}"),
            None => name.to_owned(),
        }
    });
    told.collect()
}

/// What is open for the one that is made of this, in a module.
pub async fn element(client: &Client, module: &str, kind: &str, name: &str) -> Value {
    let module = opened(client, &found(client, "", module).await).await;
    opened(client, line(section(&module, kind), name)).await
}

async fn act(client: &Client, on: &Value, action: &str) -> (axum::http::StatusCode, Value) {
    let path = at(Some(&on["key"]), action);
    client.send("POST", &path, json!({ "values": {} })).await
}

#[sqlx::test(migrations = false)]
async fn an_object_has_the_menu_of_the_screen(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let deal = element(&claude, "Ventes", "object", "Opportunité").await;
    let all = [
        "see_records",
        "update",
        "add_field",
        "add_linked_table",
        "add_specialization",
        "add_duplicate_rule: only_on_screen",
        "add_reference",
        "delete",
    ];
    assert_eq!(menu(&deal), all);
    // In the same order as the right button, with the same names.
    let screen = format!("{MODULES}/sales/actions");
    let screen = recette.ok("GET", &screen, Value::Null).await;
    let screen = screen["tables"]["m_sales.deal"].as_array().unwrap();
    for (one, told) in screen.iter().zip(deal["actions"].as_array().unwrap()) {
        assert_eq!(
            (&one["key"], &one["names"]["fr"]),
            (&told["name"], &told["label"])
        );
    }
    let sales = opened(&claude, &found(&claude, "", "Ventes").await).await;
    assert_eq!(menu(&sales)[0], "update_module");
    assert!(menu(&sales).contains(&"add_workflow".to_owned()));
    assert!(menu(&sales).contains(&"add_automation".to_owned()));
    assert!(menu(&sales).contains(&"add_event".to_owned()));
    assert!(menu(&sales).contains(&"add_norm".to_owned()));
    assert!(menu(&sales).contains(&"delete".to_owned()));
    assert!(menu(&sales).contains(&"add_public_form".to_owned()));
    assert_eq!(menu(&sales).len(), 15);

    // Its records are read, even before anything leads to them in the menu.
    let views = read(&claude, "").await;
    let views = views["views"].as_array().unwrap();
    assert!(!views.iter().any(|one| one["name"] == "m_sales.deal"));
    let seen = act(&claude, &deal, "see_records").await;
    assert_eq!(seen.1["view"], "m_sales.deal", "{seen:?}");
    assert_eq!(
        read(&claude, "/m_sales.deal").await["label"],
        "Opportunités"
    );
    assert_eq!(read(&claude, "/m_sales.deal/records").await["total"], 0);

    // For those who cannot make modules, there is no such view.
    let profile = crate::api_keys::profile(&recette, "Lecture", &["m_sales:deal.read"]).await;
    let reader = crate::api_keys::key(&recette, "Lecture", &profile).await.0;
    let answer = reader.get("/v1/views/m_sales.deal").await;
    assert_eq!(why(&answer).2, "unknown_view");

    // What the program brings is only seen.
    let account = element(&claude, "Module de base", "object", "Compte").await;
    assert_eq!(menu(&account).last().unwrap(), "delete: supplied_by_crm");
    let text = &account["actions"].as_array().unwrap().last().unwrap()["unavailable"]["text"];
    assert!(
        text.as_str().unwrap().contains("Fourni par le CRM"),
        "{text}"
    );
    assert_eq!(
        act(&claude, &account, "see_records").await.1["view"],
        "accounts"
    );
    let native = opened(&claude, line(section(&account, "fields"), "Nom")).await;
    assert_eq!(menu(&native), ["delete: supplied_by_crm"]);

    // Once it is over, only the records are left.
    close(&recette).await;
    hold(&pool, "Recette").await;
    let deal = opened(&claude, &deal).await;
    let menu = menu(&deal);
    assert_eq!(menu[0], "see_records");
    assert!(
        menu[1..]
            .iter()
            .all(|one| one.ends_with(": settings_locked")),
        "{menu:?}"
    );
    assert_eq!(
        why(&act(&claude, &deal, "delete").await),
        refusal(409, "-", "settings_locked")
    );
    assert_eq!(act(&claude, &deal, "see_records").await.0, 200);
}

#[sqlx::test(migrations = false)]
async fn a_program_deletes_as_the_screen_does(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    let amount = recette
        .ok("POST", &fields, field("amount", "Montant", "number"))
        .await;
    let mut stage = field("stage", "Étape", "list");
    stage["new_list"] = json!({ "labels": { "fr": "Étapes" }, "tree": false });
    let stage = recette.ok("POST", &fields, stage).await;
    recette
        .ok("POST", &fields, field("note", "Note", "text"))
        .await;
    recette
        .ok("POST", MODULES, module("quotes", "Devis", &["sales"]))
        .await;
    add(&recette, "quotes", object("quote", "Devis", "Devis")).await;
    let quotes = schema_of(&recette, "m_quotes.quote").await;
    let mut to_deal = field("deal", "Affaire liée", "link");
    to_deal["target"] = json!("m_sales.deal");
    let to_deal = recette.ok("POST", &quotes, to_deal).await;

    // Another module uses it: the reason names it, before and after.
    let deal = element(&claude, "Ventes", "object", "Opportunité").await;
    let path = at(Some(&deal["key"]), "delete");
    for answer in [claude.get(&path).await, act(&claude, &deal, "delete").await] {
        assert_eq!(why(&answer), refusal(409, "-", "object_needed"));
        assert_eq!(answer.1["error"]["by"]["fr"], "Devis");
        assert_eq!(answer.1["error"]["used"]["field"]["fr"], "Affaire liée");
    }

    // A list stays while a field has it.
    let list = element(&claude, "Ventes", "list", "Étapes").await;
    assert_eq!(menu(&list).last().unwrap(), "delete: list_has_fields");
    let field = opened(&claude, line(section(&deal, "fields"), "Étape")).await;
    assert_eq!(
        (&field["name"], field["key"].as_str()),
        (&json!("Étape"), Some(id(&stage)))
    );
    assert_eq!(menu(&field), ["update", "delete"]);
    let asked_first = asked(&claude, Some(&field["key"]), "delete").await;
    let text = asked_first["confirmation"].as_str().unwrap();
    assert!(text.starts_with("Aucune fiche ne l'utilise."), "{text}");
    // Nothing was done yet.
    let still = opened(&claude, &field).await;
    assert_eq!(still["version"], field["version"]);
    let done = act(&claude, &field, "delete").await;
    assert_eq!((done.0.as_u16(), &done.1["key"]), (200, &field["key"]));
    assert_eq!(why(&act(&claude, &field, "delete").await).0, 404);
    let list = opened(&claude, &list).await;
    assert_eq!(menu(&list).last().unwrap(), "delete");
    let confirmation = asked(&claude, Some(&list["key"]), "delete").await["confirmation"].clone();
    assert!(
        confirmation.as_str().unwrap().contains("Aucun champ"),
        "{confirmation}"
    );
    assert_eq!(act(&claude, &list, "delete").await.0, 200);

    // A field with a value is archived instead.
    close(&recette).await;
    let record = json!({ "name": "Toiture", "extended": { "amount": 12 } });
    recette.ok("POST", DEALS, record).await;
    start(&claude).await;
    let field = opened(&claude, line(section(&deal, "fields"), "Montant")).await;
    let used = ["update", "archive", "delete: field_has_values"];
    assert_eq!(menu(&field), used);
    let answer = act(&claude, &field, "delete").await;
    assert_eq!(why(&answer), refusal(409, "-", "field_has_values"));
    assert_eq!(act(&claude, &field, "archive").await.0, 200);
    let field = opened(&claude, &field).await;
    assert_ne!(field["archived_at"], Value::Null);
    assert_eq!(menu(&field), ["restore", "delete: field_has_values"]);
    assert_eq!(act(&claude, &field, "restore").await.0, 200);
    let field = opened(&claude, &field).await;
    assert_eq!(menu(&field), used);
    assert_eq!(field["key"].as_str(), Some(id(&amount)));

    // What goes with it is told, then it goes, of the copy only.
    recette
        .ok("DELETE", &format!("{quotes}/{}", id(&to_deal)), Value::Null)
        .await;
    let action = asked(&claude, Some(&deal["key"]), "delete").await;
    let text = action["confirmation"].as_str().unwrap();
    assert!(
        text.contains("Ce qui part avec") && text.contains("Note"),
        "{text}"
    );
    assert!(
        text.contains("La production ne change pas encore"),
        "{text}"
    );
    assert_eq!(act(&claude, &deal, "delete").await.0, 200);
    let path = format!(
        "/v1/views/modules/records/{}",
        deal["key"].as_str().unwrap()
    );
    assert_eq!(claude.get(&path).await.0, 404);
}

/// A module that adds something to the menu of the objects.
struct Printing;

const PRINT: Names = Names::new("Imprimer", "Print", "Imprimir", "Drucken", "Stampare");

impl Module for Printing {
    fn name(&self) -> &'static str {
        "printing"
    }
    fn migrations(&self) -> &'static [Migration] {
        &[]
    }
    fn routes(&self) -> Router<Db> {
        Router::new()
    }
    fn build_deeds<'a>(
        &'a self,
        _: &'a mut TenantTx,
        site: &'a Site,
    ) -> BoxFuture<'a, crm_kernel::Result<Vec<Deed>>> {
        let here = matches!(site, Site::Element(one) if one.kind == Kind::Object);
        let deeds = here.then(|| Deed::new("print", PRINT, None));
        Box::pin(async { Ok(deeds.into_iter().collect()) })
    }
}

#[sqlx::test(migrations = false)]
async fn an_entry_that_a_module_adds_is_an_action(pool: PgPool) {
    let mut modules = crm_app::modules();
    modules.push(Box::new(Printing));
    let db = db_of(&pool, &Registry::new(modules).unwrap()).await;
    let (_, _, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let deal = element(&claude, "Ventes", "object", "Opportunité").await;
    let last = deal["actions"].as_array().unwrap().last().unwrap();
    assert_eq!(
        (&last["name"], &last["label"]),
        (&json!("print"), &json!("Imprimer"))
    );
}
