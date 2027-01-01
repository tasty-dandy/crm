//! « Modules » as programs read it: what each module is made of, and what an object, a list
//! or a linked table has.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::access_profiles::bob;
use crate::api_keys::{key, profile};
use crate::common::{Client, app, db};
use crate::linked_tables::both;
use crate::modules::{MODULES, module, refusal, why};
use crate::objects::{close, field, id, ready, schema_of};
use crate::removal::archived;
use crate::specializations::breakdown;
use crate::users::tenant;
use crate::views::{program, read};
use crate::workflow_actions::ready as support;

const RIGHTS: [&str; 2] = ["schemas.write", "schemas.create_modules"];

/// The key of the line that has this, in a list of records.
pub async fn found(client: &Client, query: &str, name: &str) -> Value {
    let page = read(client, &format!("/modules/records{query}")).await;
    let mut lines = page["records"].as_array().unwrap().iter();
    let line = lines.find(|line| line["values"]["name"] == name);
    line.unwrap_or_else(|| panic!("no {name} in {page}"))
        .clone()
}

pub async fn opened(client: &Client, line: &Value) -> Value {
    let key = line["key"].as_str().unwrap();
    read(client, &format!("/modules/records/{key}")).await
}

pub fn section<'a>(record: &'a Value, name: &str) -> &'a Value {
    let mut sections = record["sections"].as_array().unwrap().iter();
    sections.find(|one| one["name"] == name).unwrap()
}

/// What its lines have in this column, with a space between.
pub fn column(section: &Value, name: &str) -> String {
    let lines = section["lines"].as_array().unwrap().iter();
    let values = lines.map(|line| match &line["values"][name] {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    });
    values.collect::<Vec<_>>().join(" ")
}

pub fn line<'a>(section: &'a Value, name: &str) -> &'a Value {
    let mut lines = section["lines"].as_array().unwrap().iter();
    let line = lines.find(|line| line["values"]["name"] == name);
    line.unwrap_or_else(|| panic!("no {name} in {section}"))
}

pub fn value<'a>(record: &'a Value, name: &str) -> &'a Value {
    let mut fields = record["fields"].as_array().unwrap().iter();
    &fields.find(|one| one["name"] == name).unwrap()["value"]
}

#[sqlx::test(migrations = false)]
async fn a_program_reads_what_a_module_is_made_of(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = support(&db).await;
    let claude = program(&recette, &RIGHTS).await;

    let views = read(&claude, "").await;
    let last = views["views"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(
        (&last["name"], &last["label"]),
        (&json!("modules"), &json!("Modules"))
    );
    let view = read(&claude, "/modules").await;
    assert_eq!(view["actions"][0]["name"], "add_module");
    assert_eq!(view["filters"][0]["name"], "search");

    let line_of_support = found(&claude, "?search=SUPP", "Support").await;
    assert_eq!(line_of_support["values"]["key"], "support");
    assert_eq!(line_of_support["values"]["supplied"], false);
    let all = read(&claude, "/modules/records?limit=1").await;
    assert_eq!(
        (&all["total"], all["records"].as_array().unwrap().len()),
        (&json!(2), 1)
    );

    let record = opened(&claude, &line_of_support).await;
    assert_eq!(
        (&record["view"], &record["name"]),
        (&json!("modules"), &json!("Support"))
    );
    assert_eq!(value(&record, "key"), "support");
    assert_eq!(value(&record, "names")["fr"], "Support");
    assert_eq!(column(section(&record, "needs"), "key"), "base");
    let objects = section(&record, "object");
    assert_eq!(column(objects, "name"), "Livraison Ticket");
    assert_eq!(objects["within"], json!(["Données"]));
    assert_eq!(objects["view"], "modules");
    assert_eq!(
        column(section(&record, "page"), "name"),
        "Fiche « Livraison » Fiche « Ticket »"
    );
    // What is common to the company is beside each module.
    let guard = line(section(&record, "guard"), "Client");
    assert_eq!(guard["values"]["shared"], true);
    assert_eq!(objects["lines"][0]["values"]["shared"], false);
    // What it does not have is there, empty.
    let empty = section(&record, "workflow");
    assert_eq!((&empty["total"], &empty["lines"]), (&json!(0), &json!([])));

    let path = format!(
        "/modules/records/{}",
        line_of_support["key"].as_str().unwrap()
    );
    let only = read(&claude, &format!("{path}?section=object&limit=1&offset=1")).await;
    assert_eq!(only["sections"].as_array().unwrap().len(), 1);
    assert_eq!(column(&only["sections"][0], "name"), "Ticket");
    assert_eq!(only["sections"][0]["total"], 2);
    let answer = claude
        .get(&format!("/v1/views{path}?section=nothing"))
        .await;
    assert_eq!(why(&answer), refusal(404, "section", "unknown_section"));

    // The one that the CRM brings has its own objects, lists and pages.
    let base = found(&claude, "", "Module de base").await;
    assert_eq!(base["values"]["supplied"], true);
    let base = opened(&claude, &base).await;
    assert_eq!(column(section(&base, "needed_by"), "key"), "support");
    for (kind, name) in [
        ("object", "Compte"),
        ("linked_table", "Adresses"),
        ("list", "Secteurs d'activité"),
    ] {
        let line = line(section(&base, kind), name);
        let element = opened(&claude, line).await;
        assert_eq!(value(&element, "supplied"), true, "{name}");
        assert_eq!(value(&element, "type")["key"], kind);
        assert_eq!(value(&element, "module")["name"], "Module de base");
    }
}

#[sqlx::test(migrations = false)]
async fn a_program_reads_the_fields_and_the_links_of_an_object(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = support(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let module = opened(&claude, &found(&claude, "", "Support").await).await;
    let ticket = line(section(&module, "object"), "Ticket").clone();
    let record = opened(&claude, &ticket).await;
    assert_eq!(value(&record, "plural"), "Tickets");
    assert_eq!(value(&record, "target"), "m_support.ticket");
    assert_eq!(value(&record, "module")["key"], module["key"]);

    // Those that the CRM gives to each object come first.
    let fields = section(&record, "fields");
    assert_eq!(fields["view"], "modules");
    let origins = column(fields, "origin");
    assert!(origins.contains("crm"), "{origins}");
    let of = |origin: &str| -> Vec<String> {
        let lines = fields["lines"].as_array().unwrap().iter();
        let lines = lines.filter(|line| line["values"]["origin"]["key"] == origin);
        lines
            .map(|line| line["values"]["key"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        of("added"),
        ["folder", "gravity", "due", "account", "delivery"]
    );
    assert!(of("crm").contains(&"name".to_owned()));
    let first = &fields["lines"][0]["values"]["origin"]["key"];
    assert_eq!(first, "crm");
    let gravity = &line(fields, "Gravité")["values"];
    assert_eq!(
        (&gravity["minimum"], &gravity["maximum"]),
        (&json!(1), &json!(5))
    );
    assert_eq!(line(fields, "Dossier")["values"]["required"], true);
    let account = &line(fields, "Compte")["values"];
    assert_eq!(
        (&account["type"]["key"], &account["target"]),
        (&json!("link"), &json!("accounts"))
    );

    assert_eq!(account["personal"], false);

    // A link opens what it leads to.
    let link = line(section(&record, "links"), "Livraison");
    assert_eq!(link["values"]["several"], false);
    assert_eq!(link["values"]["field"], "delivery");
    let delivery = opened(&claude, link).await;
    assert_eq!(delivery["name"], "Livraison");

    // What makes two of them the same one.
    let rule = json!({ "key": "same_name", "labels": { "fr": "Même nom" }, "fields": ["name"],
                       "loose": true });
    let rules = "/schemas/tables/m_support.ticket/duplicate_rules";
    recette.ok("POST", rules, rule).await;
    let with_rule = opened(&claude, &ticket).await;
    let rule = &line(section(&with_rule, "duplicate_rules"), "Même nom")["values"];
    assert_eq!(
        (&rule["fields"], &rule["loose"]),
        (&json!(["name"]), &json!(true))
    );
    assert_ne!(with_rule["version"], record["version"]);
    let record = with_rule;

    // Each change gives it another version.
    let before = record["version"].clone();
    let tickets = schema_of(&recette, "m_support.ticket").await;
    let made = recette
        .ok("POST", &tickets, field("extra", "Autre", "text"))
        .await;
    let record = opened(&claude, &ticket).await;
    assert_ne!(record["version"], before);
    assert_eq!(section(&record, "archived_fields")["total"], 0);

    // What is archived is only told when it is asked for.
    recette
        .ok(
            "POST",
            &format!("{tickets}/{}/archive", id(&made)),
            Value::Null,
        )
        .await;
    let record = opened(&claude, &ticket).await;
    let aside = section(&record, "archived_fields");
    assert_eq!((&aside["total"], &aside["lines"]), (&json!(1), &json!([])));
    let path = format!("/modules/records/{}", ticket["key"].as_str().unwrap());
    let asked = read(&claude, &format!("{path}?section=archived_fields")).await;
    assert_eq!(column(&asked["sections"][0], "key"), "extra");
}

#[sqlx::test(migrations = false)]
async fn a_program_reads_linked_tables_and_lists(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    both(&recette).await;
    let claude = program(&recette, &RIGHTS).await;
    let sales = opened(&claude, &found(&claude, "", "Ventes").await).await;
    let tables = section(&sales, "linked_table");
    assert_eq!(column(tables, "name"), "Contrats Lignes");
    let deal = opened(&claude, line(section(&sales, "object"), "Opportunité")).await;
    let links = section(&deal, "links");
    assert_eq!(line(links, "Lignes")["values"]["several"], true);
    let lines = opened(&claude, line(links, "Lignes")).await;
    assert_eq!(lines["key"], line(tables, "Lignes")["key"]);
    let fields = column(section(&lines, "fields"), "key");
    assert!(fields.ends_with("product quantity tags"), "{fields}");
    assert_eq!(column(section(&lines, "links"), "name"), "Opportunité");
    assert_eq!(value(&lines, "kind")["key"], "lines");

    // What only some records have: one at most, and a guard says which.
    breakdown(&recette).await;
    let sales = opened(&claude, &found(&claude, "", "Ventes").await).await;
    let deal = opened(&claude, line(section(&sales, "object"), "Opportunité")).await;
    let link = line(section(&deal, "links"), "Panne");
    assert_eq!(link["values"]["several"], false);
    let panne = opened(&claude, link).await;
    assert_eq!(value(&panne, "kind")["key"], "specialization");
    assert_eq!(value(&panne, "guard"), "hardware");

    let base = opened(&claude, &found(&claude, "", "Module de base").await).await;
    let sectors = line(section(&base, "list"), "Secteurs d'activité");
    let list = opened(&claude, sectors).await;
    let values = section(&list, "values");
    assert_eq!(column(values, "name"), "Bâtiment");
}

#[sqlx::test(migrations = false)]
async fn only_those_who_make_modules_read_them(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette) = ready(&db).await;
    let claire = &norelia.client;
    // Without a batch, in production too: this only reads.
    let claude = program(claire, &RIGHTS).await;
    let base = found(&claude, "", "Module de base").await;
    opened(&claude, &base).await;

    let fewer = profile(claire, "Fewer", &["accounts.read", "schemas.write"]).await;
    let (without, _) = key(claire, "Fewer", &fewer).await;
    let views = read(&without, "").await;
    let mut views = views["views"].as_array().unwrap().iter();
    assert!(views.all(|view| view["name"] != "modules"));
    let record = format!(
        "/v1/views/modules/records/{}",
        base["key"].as_str().unwrap()
    );
    for path in ["/v1/views/modules", "/v1/views/modules/records", &record] {
        let answer = without.get(path).await;
        assert_eq!(why(&answer), refusal(404, "view", "unknown_view"), "{path}");
    }

    // Nothing of a copy is in production, nor of a company in another.
    let in_copy = program(&recette, &RIGHTS).await;
    let sales = found(&in_copy, "", "Ventes").await;
    let all = read(&claude, "/modules/records").await;
    assert_eq!(all["total"], 1);
    assert_eq!(all["records"][0]["values"]["description"], Value::Null);
    let path = format!(
        "/v1/views/modules/records/{}",
        sales["key"].as_str().unwrap()
    );
    assert_eq!(claude.get(&path).await.0, 404);
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Autre", "ada@example.com").await;
    let other = program(&ada, &RIGHTS).await;
    assert_eq!(other.get(&path).await.0, 404);

    // The owner of the key has to have the right too.
    let (bob, _) = bob(&ada, &["accounts.read", "api.create_key"]).await;
    let of_bob = program(&bob, &["accounts.read"]).await;
    let answer = of_bob.get("/v1/views/modules").await;
    assert_eq!(why(&answer), refusal(404, "view", "unknown_view"));

    let answer = claude.get("/v1/views/modules/actions/create").await;
    assert_eq!(why(&answer), refusal(404, "action", "unknown_action"));
}

#[sqlx::test(migrations = false)]
async fn a_module_is_read_empty_then_archived(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette, _) = archived(&db).await;
    let claude = program(&norelia.client, &RIGHTS).await;
    let shown = read(&claude, "/modules/records").await;
    assert_eq!(shown["total"], 1, "{shown}");
    let aside = found(&claude, "?archived=true", "Ventes").await;
    let record = opened(&claude, &aside).await;
    assert_ne!(record["archived_at"], Value::Null);
    let deal = line(section(&record, "object"), "Opportunité");
    let deal = opened(&claude, deal).await;
    assert_eq!(deal["archived_at"], record["archived_at"]);
    assert!(column(section(&deal, "fields"), "key").contains("name"));

    crate::batches::open(&recette).await;
    recette
        .ok("POST", MODULES, module("empty", "Vide", &[]))
        .await;
    let in_copy = program(&recette, &RIGHTS).await;
    let empty = opened(&in_copy, &found(&in_copy, "", "Vide").await).await;
    for name in ["object", "page", "workflow", "needs"] {
        assert_eq!(section(&empty, name)["total"], 0, "{name}");
    }
    close(&recette).await;
}
