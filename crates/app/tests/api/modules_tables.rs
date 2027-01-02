//! Programs make an object or a linked table with its fields at once, and change them by
//! giving back what is different.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, db, inside};
use crate::copies::count;
use crate::modules::{refusal, why};
use crate::modules_building::{asked, at, names, parameter};
use crate::modules_lists::{act, wrongs};
use crate::modules_menus::element;
use crate::modules_view::{found, line, opened, section};
use crate::objects::{field, ready, schema_of};
use crate::views::program;

const RIGHTS: [&str; 2] = ["schemas.write", "schemas.create_modules"];

fn told(all: &[(&str, &str)]) -> Vec<(String, String)> {
    let all = all.iter();
    all.map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect()
}

fn ticket(fields: Value) -> Value {
    json!({ "values": {
        "labels.fr": "Ticket", "labels.en": "Ticket",
        "plurals.fr": "Tickets",
        "fields": fields,
    }})
}

/// The keys of the fields that the tenant added to a table, in order.
async fn keys(client: &Client, record: &Value) -> Vec<String> {
    let form = asked(client, Some(&record["key"]), "update").await;
    names(&parameter(&form, "fields")["value"], "key")
}

#[sqlx::test(migrations = false)]
async fn an_object_is_made_with_its_fields(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let sales = found(&claude, "", "Ventes").await["key"].clone();
    let form = asked(&claude, Some(&sales), "add_table").await;
    let all = names(&form["parameters"], "name");
    let expected = ["labels.fr", "plurals.fr", "labels.en", "key", "fields"];
    assert_eq!(all, expected);
    // Each line tells the settings of every type, and for which one each is.
    let columns = parameter(&form, "fields")["fields"].as_array().unwrap();
    let limits: Vec<_> = (columns.iter())
        .filter(|one| one["name"] == "minimum")
        .map(|one| (&one["type"], &one["detail"]))
        .collect();
    assert_eq!(
        limits,
        [
            (&json!("number"), &json!(["Seulement pour : Nombre."])),
            (&json!("date"), &json!(["Seulement pour : Date."])),
        ]
    );

    // All that is wrong is told at once, and nothing is made.
    let path = at(Some(&sales), "add_table");
    let wrong = ticket(json!([
        { "labels.fr": "Description", "labels.en": "Description", "format": "multiline" },
        { "labels.fr": "Priorité", "labels.en": "Priority", "type": "list" },
        { "labels.fr": "Description", "labels.en": "Text" },
        { "labels.fr": "Nom", "key": "name" },
        { "labels.fr": "Durée", "labels.en": "Duration", "type": "number", "norm": "schemas.siret" },
    ]));
    let answer = claude.send("POST", &path, wrong).await;
    let expected = [
        ("fields[1].list", "required"),
        ("fields[2].labels.fr", "property_exists"),
        ("fields[3].key", "supplied_by_crm"),
        ("fields[4].norm", "rule_mismatch"),
    ];
    assert_eq!(wrongs(&answer), told(&expected));
    let wrong = ticket(json!([
        { "labels.fr": "Taille", "size": 3 },
        { "labels.fr": "Durée", "type": "number", "minimum": "2027-01-01" },
        { "labels.fr": "Fin", "type": "date", "minimum": 3 },
    ]));
    let fields: Vec<_> = (wrongs(&claude.send("POST", &path, wrong).await).into_iter())
        .map(|(field, _)| field)
        .collect();
    assert_eq!(
        fields,
        ["fields[0].size", "fields[1].minimum", "fields[2].minimum"]
    );
    let module = opened(&claude, &json!({ "key": sales })).await;
    assert!(!section(&module, "object").to_string().contains("Ticket"));

    let given = ticket(json!([
        { "labels.fr": "Description", "labels.en": "Description", "format": "multiline" },
        { "labels.fr": "Durée", "labels.en": "Duration", "type": "number", "minimum": 0 },
        { "labels.fr": "Échéance", "labels.en": "Due date", "type": "date",
          "minimum": "2027-01-01", "required": true },
        { "labels.fr": "Opportunité", "labels.en": "Deal", "type": "link",
          "target": "m_sales.deal" },
    ]));
    let made = claude.ok("POST", &path, given).await;
    assert_eq!(
        (&made["name"], &made["parts"]["added"]),
        (
            &json!("ticket"),
            &json!(["description", "duration", "due_date", "deal"])
        )
    );
    let now = element(&claude, "Ventes", "object", "Ticket").await;
    assert_eq!(now["key"], made["key"]);
    for name in ["Description", "Durée", "Échéance", "Opportunité"] {
        line(section(&now, "fields"), name);
    }
    // The same refusals as on the screen.
    let mut again = ticket(json!([]));
    let answer = claude.send("POST", &path, again.clone()).await;
    assert_eq!(wrongs(&answer), told(&[("key", "object_key_taken")]));
    again["values"]["labels.en"] = json!("Deal history");
    again["values"]["labels.fr"] = json!("Historique");
    let answer = claude.send("POST", &path, again.clone()).await;
    assert_eq!(wrongs(&answer), told(&[("key", "object_key_reserved")]));
    again["values"]["labels.en"] = json!("Call");
    again["values"]
        .as_object_mut()
        .unwrap()
        .remove("plurals.fr");
    let answer = claude.send("POST", &path, again).await;
    assert_eq!(wrongs(&answer), told(&[("plurals.fr", "required")]));
}

#[sqlx::test(migrations = false)]
async fn an_object_is_changed_by_giving_it_back(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let sales = found(&claude, "", "Ventes").await["key"].clone();
    let given = ticket(json!([
        { "labels.fr": "Description", "labels.en": "Description", "format": "multiline" },
        { "labels.fr": "Durée", "labels.en": "Duration", "type": "number",
          "minimum": 0, "maximum": 10 },
        { "labels.fr": "Fin", "labels.en": "End", "type": "date", "maximum.kind": "today" },
    ]));
    let path = at(Some(&sales), "add_table");
    let made = claude.ok("POST", &path, given).await;
    let key = made["key"].clone();
    let form = asked(&claude, Some(&key), "update").await;
    let mut lines = parameter(&form, "fields")["value"].clone();
    assert_eq!(names(&lines, "key"), ["description", "duration", "end"]);
    assert_eq!(
        (
            &lines[1]["minimum"],
            &lines[1]["maximum"],
            &lines[2]["maximum.kind"]
        ),
        (&json!(0), &json!(10), &json!("today"))
    );

    // Given back as it is: nothing is written.
    let copy = inside(&pool, "Recette").await;
    let before = count(&copy, "kernel.tracking").await;
    let same = json!({
        "labels.fr": "Ticket", "plurals.fr": "Tickets", "fields": lines,
    });
    let done = act(&claude, &key, "update", same).await.1;
    assert_eq!(
        done["parts"],
        json!({ "added": [], "changed": [], "kept": ["description", "duration", "end"] }),
        "{done}"
    );
    assert_eq!(count(&copy, "kernel.tracking").await, before);

    // One with another name, one more, and one that is left out.
    let all = lines.as_array_mut().unwrap();
    all.remove(0);
    all[0]["labels.fr"] = json!("Temps passé");
    all[0]["maximum"] = json!(null);
    all.push(json!({ "labels.fr": "Urgent", "labels.en": "Urgent", "type": "boolean" }));
    let values = json!({ "labels.fr": "Demande", "fields": lines });
    let done = act(&claude, &key, "update", values).await.1;
    assert_eq!(
        done["parts"],
        json!({ "added": ["urgent"], "changed": ["duration"], "kept": ["description", "end"] }),
        "{done}"
    );
    element(&claude, "Ventes", "object", "Demande").await;
    let form = asked(&claude, Some(&key), "update").await;
    let now = &parameter(&form, "fields")["value"];
    assert_eq!(
        names(now, "key"),
        ["description", "duration", "end", "urgent"]
    );
    assert_eq!(now[1]["labels.fr"], "Temps passé");
    assert_eq!(
        (&now[1]["minimum"], &now[1]["maximum"]),
        (&json!(0), &Value::Null)
    );
    assert_eq!(parameter(&form, "plurals.fr")["value"], "Tickets");

    // The settings of a type go with it, and the order is that of the lines.
    let moved = json!({ "fields": [
        { "key": "urgent" }, { "key": "duration", "type": "text", "format": "mermaid" },
    ]});
    let done = act(&claude, &key, "update", moved).await;
    assert_eq!(done.0, 200, "{done:?}");
    assert_eq!(
        keys(&claude, &made).await,
        ["description", "urgent", "duration", "end"]
    );

    // All of it is refused together, with what the CRM supplies.
    let wrong = json!({ "labels.fr": "Opportunité", "fields": [
        { "key": "name", "labels.fr": "Titre" },
        { "key": "end", "labels.fr": "" },
    ]});
    let answer = act(&claude, &key, "update", wrong).await;
    let expected = [
        ("labels.fr", "object_exists"),
        ("fields[0].key", "supplied_by_crm"),
        ("fields[1].labels.fr", "required"),
    ];
    assert_eq!(wrongs(&answer), told(&expected));

    // Someone else changed it since, be it one of its fields.
    let seen = asked(&claude, Some(&key), "update").await["request"].clone();
    let fields = schema_of(&recette, "m_sales.ticket").await;
    let note = field("note", "Note", "text");
    recette.ok("POST", &fields, note).await;
    let late = json!({ "values": { "labels.fr": "Ticket" }, "request": seen });
    let answer = claude.send("POST", &at(Some(&key), "update"), late).await;
    assert_eq!(why(&answer), refusal(409, "-", "changed_since"));
    let now = parameter(&answer.1["error"]["action"], "fields")["value"].clone();
    assert!(names(&now, "key").contains(&"note".to_owned()), "{now}");
}

#[sqlx::test(migrations = false)]
async fn a_linked_table_too(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let sales = found(&claude, "", "Ventes").await["key"].clone();
    let deal = element(&claude, "Ventes", "object", "Opportunité").await["key"].clone();
    let activities = json!({
        "labels.fr": "Activités", "labels.en": "Activities",
        "fields": [{ "labels.fr": "Jour", "labels.en": "Day", "type": "date" }],
    });
    let form = asked(&claude, Some(&deal), "add_linked_table").await;
    assert_eq!(
        names(&form["parameters"], "name"),
        ["labels.fr", "labels.en", "key", "fields"]
    );
    let path = at(Some(&deal), "add_linked_table");
    let body = json!({ "values": activities });
    let made = claude.ok("POST", &path, body.clone()).await;
    assert_eq!(made["parts"]["added"], json!(["day"]));
    let answer = claude.send("POST", &path, body).await;
    assert_eq!(wrongs(&answer), told(&[("key", "table_key_taken")]));
    let values = json!({ "labels.fr": "Suivi", "fields": [
        { "labels.fr": "Notes", "labels.en": "Notes" },
    ]});
    let done = act(&claude, &made["key"], "update", values).await;
    assert_eq!(done.0, 200, "{done:?}");
    assert_eq!(
        (&done.1["name"], &done.1["parts"]),
        (
            &json!("activities"),
            &json!({ "added": ["notes"], "changed": [], "kept": ["day"] })
        )
    );

    // From the module, the object is asked for.
    let form = asked(&claude, Some(&sales), "add_linked_table").await;
    let object = parameter(&form, "object");
    assert_eq!(names(&object["values"], "key"), ["m_sales.deal"]);
    let path = at(Some(&sales), "add_linked_table");
    let mut lines = json!({ "values": { "labels.fr": "Lignes", "labels.en": "Lines" } });
    let answer = claude.send("POST", &path, lines.clone()).await;
    assert_eq!(wrongs(&answer), told(&[("object", "required")]));
    lines["values"]["object"] = json!("m_sales.deal");
    claude.ok("POST", &path, lines).await;

    // On an object of the CRM, it is in a module that needs it.
    let account = element(&claude, "Module de base", "object", "Compte").await["key"].clone();
    let path = at(Some(&account), "add_linked_table");
    let sites = json!({ "values": { "labels.fr": "Sites", "labels.en": "Sites" } });
    let answer = claude.send("POST", &path, sites.clone()).await;
    assert_eq!(wrongs(&answer), told(&[("module", "required")]));
    let needed = json!({ "needs.base": true });
    let needed = act(&claude, &sales, "update_module", needed).await;
    assert_eq!(needed.0, 200, "{needed:?}");
    claude.ok("POST", &path, sites).await;

    let form = asked(&claude, Some(&deal), "add_specialization").await;
    let all = names(&form["parameters"], "name");
    let known = [
        "labels.fr",
        "labels.en",
        "key",
        "guard",
        "own_rights",
        "fields",
    ];
    assert_eq!(all, known);
    let path = at(Some(&deal), "add_specialization");
    let big = json!({ "values": {
        "labels.fr": "Grand compte", "labels.en": "Key account",
        "fields": [{ "labels.fr": "Remise", "labels.en": "Discount", "type": "number" }],
    }});
    let big = claude.ok("POST", &path, big).await;
    assert_eq!(big["parts"]["added"], json!(["discount"]));
}
