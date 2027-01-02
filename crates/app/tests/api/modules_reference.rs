//! Programs fill the records that come with an object of the tenant.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::hold;
use crate::common::db;
use crate::modules_building::{asked, at, names, parameter};
use crate::modules_lists::{act, wrongs};
use crate::modules_menus::element;
use crate::modules_view::{line, opened, section};
use crate::objects::{DEALS, close, field, ready, schema_of};
use crate::views::program;

const RIGHTS: [&str; 2] = ["schemas.write", "schemas.create_modules"];

fn told(all: &[(&str, &str)]) -> Vec<(String, String)> {
    let all = all.iter();
    all.map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect()
}

fn lines(record: &Value) -> Vec<String> {
    let lines = section(record, "reference")["lines"].as_array().unwrap();
    let lines = lines.iter().map(|line| line["values"]["name"].as_str());
    lines.map(|name| name.unwrap().to_owned()).collect()
}

#[sqlx::test(migrations = false)]
async fn a_program_fills_the_reference_data(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    let mut price = field("price", "Prix", "number");
    price["required"] = json!(true);
    recette.ok("POST", &fields, price).await;
    let mut parent = field("parent", "Remplace", "link");
    parent["target"] = json!("m_sales.deal");
    recette.ok("POST", &fields, parent).await;
    let needs = json!({ "labels": { "fr": "Ventes" }, "descriptions": {}, "needs": ["base"] });
    recette.ok("PUT", "/schemas/modules/sales", needs).await;
    let mut account = field("account", "Compte", "link");
    account["target"] = json!("accounts");
    recette.ok("POST", &fields, account).await;
    let phone = json!({ "object": "m_sales.deal", "key": "phones", "labels": { "fr": "Numéros" } });
    let phones = recette
        .ok("POST", "/schemas/modules/sales/linked_tables", phone)
        .await;
    let inside = schema_of(&recette, phones["table"].as_str().unwrap()).await;
    let mut number = field("number", "Numéro", "text");
    number["required"] = json!(true);
    recette.ok("POST", &inside, number).await;
    recette
        .ok("POST", &inside, field("note", "Note", "text"))
        .await;

    let claude = program(&recette, &RIGHTS).await;
    let deal = element(&claude, "Ventes", "object", "Opportunité").await;
    assert!(lines(&deal).is_empty());
    let form = asked(&claude, Some(&deal["key"]), "add_reference").await;
    let records = parameter(&form, "records");
    // Nobody is in charge, and nothing leads to what people alone know.
    assert_eq!(
        names(&records["fields"], "name"),
        ["name", "extended.price", "extended.parent", "linked.phones"]
    );

    // Everything wrong is told at once, and nothing is added.
    let path = at(Some(&deal["key"]), "add_reference");
    let give = |records: Value| json!({ "values": { "records": records } });
    let wrong = json!([
        { "name": "Essentiel", "extended.price": 10 },
        { "name": "Complet", "extended.price": "x" },
        { "extended.price": 10 },
        { "name": "Autre", "extended.price": 1, "assigned_user_id": null },
    ]);
    let answer = claude.send("POST", &path, give(wrong)).await;
    let expected = [
        ("records[1].extended.price", "number_expected"),
        ("records[2].name", "required"),
        ("records[3].assigned_user_id", "unknown_parameter"),
    ];
    assert_eq!(wrongs(&answer), told(&expected));
    let answer = claude.send("POST", &path, give(json!([]))).await;
    assert_eq!(wrongs(&answer), told(&[("records", "required")]));
    let rows = json!([
        { "name": "Essentiel", "extended.price": 10 },
        { "name": "Autre", "extended.price": 1, "linked.phones": [{ "extended.number": "1" }, {}] },
    ]);
    let answer = claude.send("POST", &path, give(rows)).await;
    let expected = [("records[1].linked.phones[1].extended.number", "required")];
    assert_eq!(wrongs(&answer), told(&expected));
    assert!(lines(&opened(&claude, &deal).await).is_empty());

    // Ten of them in one call.
    let ten: Vec<_> = (0..10)
        .map(|i| {
            json!({ "name": format!("Formation {i}"), "extended.price": i,
                         "linked.phones": [{ "extended.number": "1", "extended.note": "A" }] })
        })
        .collect();
    let made = claude.ok("POST", &path, give(json!(ten))).await;
    assert_eq!(made["key"], deal["key"]);
    assert_eq!(made["parts"]["added"].as_array().unwrap().len(), 10);
    let deal = opened(&claude, &deal).await;
    assert_eq!(lines(&deal).len(), 10);
    // Their records are there at once.
    let all = recette.ok("GET", DEALS, Value::Null).await;
    assert_eq!(all["total"], 10);

    // What is not given is kept, and a line of a table too.
    let first = line(section(&deal, "reference"), "Formation 0").clone();
    let form = asked(&claude, Some(&first["key"]), "update").await;
    assert_eq!(parameter(&form, "extended.price")["value"], json!(0));
    let row = parameter(&form, "linked.phones")["value"][0].clone();
    assert_eq!(row["extended.number"], "1");
    let other = line(section(&deal, "reference"), "Formation 1")["values"]["record"]["key"].clone();
    let (_, done) = act(
        &claude,
        &first["key"],
        "update",
        json!({
            "extended.parent": other,
            "linked.phones": [{ "id": row["id"], "extended.note": "B" }, { "extended.number": "2" }],
        }),
    )
    .await;
    assert!(
        done["note"].as_str().unwrap().contains("production"),
        "{done}"
    );
    let now = opened(&claude, &first).await;
    assert_eq!(now["name"], "Formation 0");
    let rows = section(&now, "phones")["lines"].as_array().unwrap();
    let rows: Vec<_> = (rows.iter())
        .map(|row| (&row["values"]["number"], &row["values"]["note"]))
        .collect();
    assert_eq!(
        rows,
        [(&json!("1"), &json!("B")), (&json!("2"), &Value::Null)]
    );
    let gone = json!({ "linked.phones": [{ "id": row["id"], "removed": true }] });
    act(&claude, &first["key"], "update", gone).await;
    let now = opened(&claude, &first).await;
    assert_eq!(section(&now, "phones")["total"], 1);

    // Another one leads to it.
    let target = line(section(&deal, "reference"), "Formation 1")["key"].clone();
    let path = at(Some(&target), "withdraw");
    let answer = claude.send("POST", &path, json!({ "values": {} })).await;
    assert_eq!(answer.1["error"]["reason"], "reference_linked");
    let asked = asked(&claude, Some(&first["key"]), "withdraw").await;
    let asked = asked["confirmation"].as_str().unwrap();
    assert!(asked.contains("déjà en production y reste"), "{asked}");
    let (_, done) = act(&claude, &first["key"], "withdraw", json!({})).await;
    assert!(done["note"].as_str().unwrap().contains("reste"), "{done}");
    assert_eq!(lines(&opened(&claude, &deal).await).len(), 9);
    // Its record stays.
    let all = recette.ok("GET", DEALS, Value::Null).await;
    assert_eq!(all["total"], 10);

    // It is an ordinary record now: nothing that comes with the module leads to it.
    let ordinary = &first["values"]["record"]["key"];
    let linked = json!([{ "name": "Complet", "extended.price": 2, "extended.parent": ordinary }]);
    let path = at(Some(&deal["key"]), "add_reference");
    let answer = claude.send("POST", &path, give(linked)).await;
    let expected = [("records[0].extended.parent", "not_reference")];
    assert_eq!(wrongs(&answer), told(&expected));

    // Once nobody changes the settings any more, they are read, and not changed.
    close(&recette).await;
    hold(&pool, "Recette").await;
    let deal = element(&claude, "Ventes", "object", "Opportunité").await;
    assert_eq!(lines(&deal).len(), 9);
    let first = opened(&claude, &section(&deal, "reference")["lines"][0].clone()).await;
    let actions = first["actions"].as_array().unwrap();
    assert_eq!(names(&json!(actions), "name"), ["update", "withdraw"]);
    for action in actions {
        assert_eq!(
            action["unavailable"]["reason"], "settings_locked",
            "{action}"
        );
    }
}
