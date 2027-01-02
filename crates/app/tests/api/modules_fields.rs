//! Programs add fields, links included, and change them, as the grid of a field does.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, db};
use crate::guards::percent;
use crate::modules::{refusal, why};
use crate::modules_building::{asked, at, names, parameter, start};
use crate::modules_lists::{act, wrongs};
use crate::modules_menus::{element, menu};
use crate::modules_view::{column, found, line, opened, section};
use crate::objects::{DEALS, close, field, id, ready, schema_of};
use crate::views::program;

const RIGHTS: [&str; 2] = ["schemas.write", "schemas.create_modules"];

fn told(all: &[(&str, &str)]) -> Vec<(String, String)> {
    let all = all.iter();
    all.map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect()
}

/// An action, as it is told with what a program said so far.
pub async fn given(client: &Client, on: &Value, action: &str, values: Value) -> Value {
    let values = percent(&values.to_string());
    let path = format!("{}?given={values}", at(Some(on), action));
    client.ok("GET", &path, Value::Null).await
}

async fn add(client: &Client, on: &Value, values: Value) -> Value {
    let path = at(Some(on), "add_field");
    client.ok("POST", &path, json!({ "values": values })).await
}

/// What the screen knows of a field.
async fn known(client: &Client, key: &Value) -> Value {
    let all = client.ok("GET", "/schemas", Value::Null).await;
    let all = all.as_array().unwrap().iter();
    let all = all.flat_map(|one| one["fields"].as_array().unwrap());
    let mut all = all.filter(|one| one["id"] == *key);
    all.next().unwrap().clone()
}

async fn fields_of(client: &Client) -> String {
    let deal = element(client, "Ventes", "object", "Opportunité").await;
    let fields = section(&deal, "fields");
    column(fields, "name")
}

#[sqlx::test(migrations = false)]
async fn a_field_is_added_where_it_is_asked(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let sales = found(&claude, "", "Ventes").await["key"].clone();
    let deal = element(&claude, "Ventes", "object", "Opportunité").await["key"].clone();

    // The types, and the settings of the first one.
    let form = asked(&claude, Some(&deal), "add_field").await;
    let all = [
        "labels.fr",
        "labels.en",
        "key",
        "type",
        "format",
        "filled_by",
        "after",
        "required",
        "multiple",
        "norm",
        "masked",
        "needs_approval",
    ];
    assert_eq!(names(&form["parameters"], "name"), all);
    let types = parameter(&form, "type");
    let all = [
        "text", "number", "date", "boolean", "list", "link", "file", "object",
    ];
    assert_eq!(names(&types["values"], "key"), all);
    let help = types["help"].as_str().unwrap();
    assert!(help.contains("Ajouter une table liée"), "{help}");
    // The grid of the screen has the same, with when each is asked.
    let grid = recette
        .ok(
            "GET",
            "/schemas/tables/m_sales.deal/new-field/form",
            Value::Null,
        )
        .await;
    let on_screen = names(&grid["parameters"], "key");
    for name in names(&form["parameters"], "name") {
        assert!(on_screen.contains(&name), "{name}");
    }
    let path = format!("{}?given=number", at(Some(&deal), "add_field"));
    let answer = claude.send("GET", &path, Value::Null).await;
    assert_eq!(why(&answer), refusal(422, "given", "not_values"));
    // Then those of another one.
    let form = given(&claude, &deal, "add_field", json!({ "type": "number" })).await;
    let all = names(&form["parameters"], "name");
    assert_eq!(
        all[3..],
        [
            "type",
            "filled_by",
            "after",
            "required",
            "multiple",
            "minimum",
            "maximum",
            "needs_approval"
        ]
    );
    let form = given(
        &claude,
        &deal,
        "add_field",
        json!({ "type": "date", "minimum.kind": "fixed" }),
    )
    .await;
    let all = names(&form["parameters"], "name");
    assert_eq!(
        all[8..],
        ["minimum.kind", "minimum", "maximum.kind", "needs_approval"]
    );

    let list = json!({ "values": {
        "labels.fr": "Priorités", "labels.en": "Priorities",
        "values": [{ "labels.fr": "Haute", "labels.en": "High" }],
    }});
    claude.ok("POST", &at(Some(&sales), "add_list"), list).await;
    let amount = json!({
        "labels.fr": "Montant", "labels.en": "Amount", "type": "number", "minimum": 0,
    });
    let amount = add(&claude, &deal, amount).await;
    assert_eq!(amount["name"], "amount");
    let priority = json!({
        "labels.fr": "Priorité", "labels.en": "Priority", "type": "list",
        "list": "priorities", "required": true, "after": "-first",
    });
    let priority = add(&claude, &deal, priority).await;
    let now = known(&recette, &priority["key"]).await;
    assert_eq!(
        (&now["type"], &now["list"], &now["required"]),
        (&json!("list"), &json!("priorities"), &json!(true))
    );
    let now = known(&recette, &amount["key"]).await;
    assert_eq!(
        (&now["minimum"], &now["maximum"]),
        (&json!(0), &Value::Null)
    );
    let close_to = json!({
        "labels.fr": "Clôture", "labels.en": "Closing", "type": "date",
        "minimum.kind": "today", "after": "priority",
    });
    let closing = add(&claude, &deal, close_to).await;
    assert_eq!(known(&recette, &closing["key"]).await["minimum"], "today");
    let fields = fields_of(&claude).await;
    let order = ["Priorité", "Clôture", "Montant"].map(|name| fields.find(name).unwrap());
    assert!(order.is_sorted(), "{fields}");

    // A setting that this type does not have, or that is not there.
    let path = at(Some(&deal), "add_field");
    let values = json!({ "values": {
        "labels.fr": "Taille", "labels.en": "Size", "type": "number",
        "list": "priorities", "format": "mermaid",
    }});
    let answer = claude.send("POST", &path, values).await;
    let mut wrong = wrongs(&answer);
    wrong.sort();
    let expected = [
        ("format", "unknown_parameter"),
        ("list", "unknown_parameter"),
    ];
    assert_eq!(wrong, told(&expected));
    let values = json!({ "values": {
        "labels.fr": "Taille", "labels.en": "Size", "type": "list",
    }});
    let answer = claude.send("POST", &path, values).await;
    assert_eq!(wrongs(&answer), told(&[("list", "required")]));
    let values = json!({ "values": {
        "labels.fr": "Fin", "labels.en": "End", "type": "date", "maximum.kind": "fixed",
    }});
    let answer = claude.send("POST", &path, values).await;
    assert_eq!(wrongs(&answer), told(&[("maximum", "required")]));
    let values = json!({ "values": {
        "labels.fr": "Montant", "labels.en": "Total", "type": "number",
    }});
    let answer = claude.send("POST", &path, values).await;
    assert_eq!(wrongs(&answer)[0].0, "labels.fr");
}

#[sqlx::test(migrations = false)]
async fn a_link_only_leads_within_reach(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let sales = found(&claude, "", "Ventes").await["key"].clone();
    let deal = element(&claude, "Ventes", "object", "Opportunité").await["key"].clone();

    let form = given(&claude, &deal, "add_field", json!({ "type": "link" })).await;
    let target = parameter(&form, "target");
    // People are within reach of every module.
    assert_eq!(
        names(&target["values"], "key"),
        ["m_sales.deal", "user", "team"]
    );
    let help = target["help"].as_str().unwrap();
    assert!(help.contains("« Modifier le module »"), "{help}");
    let to_account = json!({
        "labels.fr": "Compte", "labels.en": "Account", "type": "link", "target": "accounts",
    });
    let path = at(Some(&deal), "add_field");
    let body = json!({ "values": to_account });
    let answer = claude.send("POST", &path, body.clone()).await;
    assert_eq!(wrongs(&answer), told(&[("target", "object_out_of_reach")]));
    let error = &answer.1["error"];
    assert_eq!(error["errors"][0]["module"], "base");
    let target = parameter(&error["action"], "target");
    assert!(
        target["help"]
            .as_str()
            .unwrap()
            .contains("« Modifier le module »")
    );
    // One that does not exist at all.
    let nowhere = json!({ "values": {
        "labels.fr": "Compte", "labels.en": "Account", "type": "link", "target": "nowhere",
    }});
    let answer = claude.send("POST", &path, nowhere).await;
    assert_eq!(wrongs(&answer)[0].0, "target");

    let needed = act(
        &claude,
        &sales,
        "update_module",
        json!({ "needs.base": true }),
    )
    .await;
    assert_eq!(needed.0, 200, "{needed:?}");
    let made = claude.ok("POST", &path, body).await;
    let now = known(&recette, &made["key"]).await;
    assert_eq!(
        (&now["type"], &now["target"], &now["multiple"]),
        (&json!("link"), &json!("accounts"), &json!(false))
    );
    // It is a link of the diagram, for whoever reads the module.
    let record = opened(&claude, &json!({ "key": deal })).await;
    line(section(&record, "fields"), "Compte");
}

#[sqlx::test(migrations = false)]
async fn what_is_not_given_back_is_kept(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    let mut amount = field("amount", "Montant", "number");
    amount["minimum"] = json!(1);
    amount["maximum"] = json!(100);
    let amount = recette.ok("POST", &fields, amount).await;
    let note = recette
        .ok("POST", &fields, field("note", "Note", "text"))
        .await;
    let (amount, note) = (json!(id(&amount)), json!(id(&note)));

    let form = asked(&claude, Some(&amount), "update").await;
    let value = |name: &str| parameter(&form, name)["value"].clone();
    assert_eq!(
        (value("key"), value("type"), value("labels.fr")),
        (json!("amount"), json!("number"), json!("Montant"))
    );
    assert_eq!((value("minimum"), value("maximum")), (json!(1), json!(100)));
    assert_eq!(
        (value("personal"), value("required")),
        (json!(false), json!(false))
    );
    let done = act(&claude, &amount, "update", json!({ "maximum": 50 })).await;
    assert_eq!(done.0, 200, "{done:?}");
    let now = known(&recette, &amount).await;
    assert_eq!((&now["minimum"], &now["maximum"]), (&json!(1), &json!(50)));
    assert_eq!(now["labels"]["fr"], "Montant");
    // Null empties it, and it moves.
    let done = act(
        &claude,
        &amount,
        "update",
        json!({ "minimum": null, "after": "note" }),
    )
    .await;
    assert_eq!(done.0, 200, "{done:?}");
    assert_eq!(known(&recette, &amount).await["minimum"], Value::Null);
    let all = fields_of(&claude).await;
    assert!(
        all.find("Note").unwrap() < all.find("Montant").unwrap(),
        "{all}"
    );

    // The type changes while nothing has a value.
    let done = act(&claude, &note, "update", json!({ "type": "date" })).await;
    assert_eq!(done.0, 200, "{done:?}");
    assert_eq!(known(&recette, &note).await["type"], "date");

    close(&recette).await;
    let record = json!({ "name": "Toiture", "extended": { "amount": 12 } });
    recette.ok("POST", DEALS, record).await;
    start(&claude).await;
    let form = asked(&claude, Some(&amount), "update").await;
    let unavailable = &parameter(&form, "type")["unavailable"];
    assert_eq!(unavailable["reason"], "type_in_use");
    let text = unavailable["text"].as_str().unwrap();
    assert!(text.contains("Archivez ce champ"), "{text}");
    let answer = act(&claude, &amount, "update", json!({ "type": "text" })).await;
    assert_eq!(wrongs(&answer), told(&[("type", "type_in_use")]));
    // As on the screen: the records that have none are asked for it the next time.
    let done = act(&claude, &note, "update", json!({ "required": true })).await;
    assert_eq!(done.0, 200, "{done:?}");
    assert_eq!(known(&recette, &note).await["required"], true);

    // Someone else changed it since.
    let form = asked(&claude, Some(&note), "update").await;
    let done = act(&claude, &note, "update", json!({ "labels.fr": "Avis" })).await;
    assert_eq!(done.0, 200, "{done:?}");
    let late = json!({ "values": { "labels.fr": "Mot" }, "request": form["request"] });
    let answer = claude.send("POST", &at(Some(&note), "update"), late).await;
    assert_eq!(why(&answer), refusal(409, "-", "changed_since"));
}

#[sqlx::test(migrations = false)]
async fn a_group_has_its_own_fields(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let deal = element(&claude, "Ventes", "object", "Opportunité").await["key"].clone();
    let group = json!({
        "labels.fr": "Sites", "labels.en": "Sites", "type": "object", "multiple": true,
    });
    let group = add(&claude, &deal, group).await;
    let record = opened(&claude, &group).await;
    assert_eq!(menu(&record), ["update", "add_field", "delete"]);
    let key = &group["key"];
    // No link, and no group inside a group.
    let form = asked(&claude, Some(key), "add_field").await;
    let types = names(&parameter(&form, "type")["values"], "key");
    assert!(!types.contains(&"link".to_owned()), "{types:?}");
    let city = add(
        &claude,
        key,
        json!({ "labels.fr": "Ville", "labels.en": "City" }),
    )
    .await;
    let inside = known(&recette, key).await["nested_schema_id"].clone();
    assert_eq!(known(&recette, &city["key"]).await["schema_id"], inside);
    let done = act(&claude, &city["key"], "update", json!({ "required": true })).await;
    assert_eq!(done.0, 200, "{done:?}");
    assert_eq!(known(&recette, &city["key"]).await["required"], true);
    // It stays one.
    let form = asked(&claude, Some(key), "update").await;
    assert_eq!(
        parameter(&form, "type")["unavailable"]["reason"],
        "group_stays"
    );
    let answer = act(&claude, key, "update", json!({ "type": "text" })).await;
    assert_eq!(wrongs(&answer), told(&[("type", "group_stays")]));
}
