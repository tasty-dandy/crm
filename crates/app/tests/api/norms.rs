//! What a property asks of its values: a norm for a text, limits for a number or
//! for a date.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join_as;
use crate::batches::{BATCH, CLOSE, lines, norelia, open};
use crate::common::{Client, app, as_tenant, client, db, inside};
use crate::copies::reason;
use crate::updates::{ended, update_of, used};

const NORMS: &str = "/schemas/norms";

fn contract() -> Value {
    json!({ "labels": { "fr": "Numéro de contrat" }, "pattern": "CT-[0-9]{4}-[0-9]{4}",
            "example": "CT-2026-0042",
            "messages": { "fr": "CT, l'année, puis 4 chiffres.", "en": "CT, year, 4 digits." } })
}

fn with(mut base: Value, changes: Value) -> Value {
    for (key, value) in changes.as_object().unwrap() {
        base[key] = value.clone();
    }
    base
}

/// Adds a property. Returns its path and itself.
async fn add(client: &Client, table: &str, key: &str, kind: &str, more: Value) -> (String, Value) {
    let path = format!("/schemas/tables/{table}");
    let schema = client.ok("PUT", &path, Value::Null).await;
    let path = format!("/schemas/{}/fields", id(&schema));
    let field = json!({ "key": key, "labels": { "fr": format!("Le {key}") }, "type": kind });
    let made = client.ok("POST", &path, with(field, more)).await;
    (format!("{path}/{}", id(&made)), made)
}

fn id(value: &Value) -> &str {
    value["id"].as_str().unwrap()
}

/// What changes a property.
fn again(field: &Value, changes: Value) -> Value {
    let mut update = json!({});
    for key in [
        "labels", "multiple", "required", "position", "norm", "minimum", "maximum",
    ] {
        update[key] = field[key].clone();
    }
    with(update, changes)
}

fn account(name: &str, extended: &Value) -> Value {
    json!({ "name": name, "status": "customer", "extended": extended })
}

async fn create(client: &Client, name: &str, extended: Value) -> Value {
    let account = account(name, &extended);
    client.ok("POST", "/accounts", account).await
}

/// Why something is refused: status, field and reason.
fn why((status, body): &(StatusCode, Value)) -> (u16, &str, &str) {
    let text = |key: &str| body["error"][key].as_str().unwrap_or("-");
    (status.as_u16(), text("field"), text("reason"))
}

/// Why values of an account are refused.
async fn refused(client: &Client, extended: Value) -> (StatusCode, Value) {
    let account = account("Refusé", &extended);
    let answer = client.send("POST", "/accounts", account).await;
    assert!(answer.0.is_client_error(), "{}", answer.1);
    answer
}

async fn accepted(client: &Client, norm: Value, value: &str) -> bool {
    let tried = with(norm, json!({ "value": value }));
    let path = format!("{NORMS}/try");
    client.ok("POST", &path, tried).await["accepted"] == true
}

async fn off_rule(client: &Client, table: &str, field: &Value) -> Value {
    let path = format!("/schemas/tables/{table}/off_rule/{}", id(field));
    client.ok("GET", &path, Value::Null).await
}

/// Names of the accounts, or of the contacts, with a value to correct.
async fn to_correct(client: &Client, objects: &str, field: &Value) -> Vec<String> {
    let path = format!("/{objects}?off_rule={}", id(field));
    let page = client.ok("GET", &path, Value::Null).await;
    let items = page["items"].as_array().unwrap().iter();
    let name = |item: &Value| {
        item["name"]
            .as_str()
            .or(item["last_name"].as_str())
            .unwrap()
            .into()
    };
    let names: Vec<String> = items.map(name).collect();
    assert_eq!(page["total"], names.len());
    names
}

#[sqlx::test(migrations = false)]
async fn a_norm_is_written_once_for_several_properties(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = client(&db, &app, "One").await;
    let two = client(&db, &app, "Two").await;
    let of_the_crm = ada.ok("GET", NORMS, Value::Null).await;
    let keys: Vec<_> = of_the_crm
        .as_array()
        .unwrap()
        .iter()
        .map(|n| &n["key"])
        .collect();
    let expected = ["email", "iban", "siren", "siret", "vat_number", "website"];
    assert_eq!(
        keys,
        expected
            .map(|key| json!(format!("schemas.{key}")))
            .each_ref()
    );
    // Their own examples are right, in every language.
    for norm in of_the_crm.as_array().unwrap() {
        let example = norm["example"].as_str().unwrap();
        assert!(accepted(&ada, json!({ "norm": norm["key"] }), example).await);
        for text in ["labels", "messages"] {
            assert_eq!(norm[text].as_object().unwrap().len(), 5, "{norm}");
        }
    }

    let made = ada.ok("POST", NORMS, contract()).await;
    assert_eq!(made["key"], "numero_de_contrat");
    assert_eq!(made["module"], Value::Null);
    let key = with(
        contract(),
        json!({ "key": "contract_number", "labels": { "fr": "Contrat" } }),
    );
    assert_eq!(ada.ok("POST", NORMS, key).await["key"], "contract_number");
    let others = two.ok("GET", NORMS, Value::Null).await;
    assert_eq!(others.as_array().unwrap().len(), expected.len());

    // What cannot be saved, and why.
    let other = |changes: Value| {
        with(
            contract(),
            with(json!({ "labels": { "fr": "Autre" } }), changes),
        )
    };
    for (input, field, expected) in [
        (contract(), "labels.fr", "norm_exists"),
        (
            other(json!({ "labels": { "fr": "siret" } })),
            "labels.fr",
            "norm_exists",
        ),
        (other(json!({ "labels": {} })), "labels.fr", "required"),
        (
            other(json!({ "key": "contract_number" })),
            "key",
            "key_taken",
        ),
        (
            other(json!({ "key": "schemas.mine" })),
            "key",
            "value_key_format",
        ),
        (
            other(json!({ "messages": { "en": "Wrong" } })),
            "messages.fr",
            "required",
        ),
        (other(json!({ "pattern": " " })), "pattern", "required"),
        (
            other(json!({ "pattern": "a".repeat(501) })),
            "pattern",
            "too_long",
        ),
        (
            other(json!({ "pattern": "CT-[0-9{4}" })),
            "pattern",
            "pattern_syntax",
        ),
        (
            other(json!({ "pattern": r"((\w{100}){100}){100}" })),
            "pattern",
            "pattern_too_big",
        ),
        (
            other(json!({ "example": "CT-26" })),
            "example",
            "example_refused",
        ),
        (other(json!({ "example": "" })), "example", "required"),
    ] {
        let answer = ada.send("POST", NORMS, input).await;
        assert_eq!(
            (why(&answer).1, why(&answer).2),
            (field, expected),
            "{}",
            answer.1
        );
        if expected == "pattern_syntax" {
            assert_eq!(answer.1["error"]["problem"], "class_unclosed");
        }
    }
    let answer = ada
        .send(
            "POST",
            &format!("{NORMS}/try"),
            json!({ "pattern": "(", "value": "a" }),
        )
        .await;
    assert_eq!(why(&answer), (422, "pattern", "pattern_syntax"));
    assert!(accepted(&ada, json!({ "pattern": "[a-z]+" }), " abc ").await);
    assert!(!accepted(&ada, json!({ "pattern": "[a-z]+" }), "abc1").await);

    // Those of the CRM never change.
    let siret = format!("{NORMS}/schemas.siret");
    let update = other(json!({}));
    assert_eq!(ada.status("PUT", &siret, update.clone()).await, 404);
    assert_eq!(ada.status("DELETE", &siret, Value::Null).await, 404);
    let path = format!("{NORMS}/numero_de_contrat");
    let changed = ada.ok("PUT", &path, update).await;
    assert_eq!(changed["key"], "numero_de_contrat");
    assert_eq!(changed["labels"], json!({ "fr": "Autre" }));

    // Deleted once nothing has it.
    let more = json!({ "norm": "numero_de_contrat" });
    let (field, made) = add(&ada, "accounts", "contract", "text", more).await;
    let archive = format!("{field}/archive");
    ada.ok("POST", &archive, Value::Null).await;
    let answer = ada.send("DELETE", &path, Value::Null).await;
    assert_eq!(why(&answer), (409, "-", "norm_used"));
    let without = again(&made, json!({ "norm": null }));
    assert_eq!(ada.ok("PUT", &field, without).await["norm"], Value::Null);
    ada.ok("DELETE", &path, Value::Null).await;
    assert_eq!(ada.status("DELETE", &path, Value::Null).await, 404);
    let events = ada.ok("GET", "/events", Value::Null).await.to_string();
    for name in ["norm.created", "norm.updated", "norm.deleted"] {
        assert!(events.contains(name), "{events}");
    }
}

#[sqlx::test(migrations = false)]
async fn a_property_only_asks_what_its_type_can(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = client(&db, &app, "One").await;
    let schema = ada.ok("PUT", "/schemas/tables/accounts", Value::Null).await;
    let path = format!("/schemas/{}/fields", id(&schema));
    for (kind, rule, field, expected) in [
        ("text", json!({ "norm": "unknown" }), "norm", "unknown_norm"),
        (
            "number",
            json!({ "norm": "schemas.siret" }),
            "norm",
            "rule_mismatch",
        ),
        ("text", json!({ "minimum": 1 }), "minimum", "rule_mismatch"),
        (
            "number",
            json!({ "maximum": "2" }),
            "maximum",
            "number_expected",
        ),
        (
            "date",
            json!({ "minimum": "demain" }),
            "minimum",
            "date_expected",
        ),
        (
            "number",
            json!({ "minimum": 2, "maximum": 1.5 }),
            "maximum",
            "limits_reversed",
        ),
        (
            "date",
            json!({ "minimum": "today", "maximum": "2020-01-01" }),
            "maximum",
            "limits_reversed",
        ),
    ] {
        let input = json!({ "key": "code", "labels": { "fr": "Code" }, "type": kind });
        let answer = ada.send("POST", &path, with(input, rule)).await;
        assert_eq!(
            (why(&answer).1, why(&answer).2),
            (field, expected),
            "{}",
            answer.1
        );
    }
    let more = json!({ "minimum": 1, "maximum": 99.5 });
    let (_, staff) = add(&ada, "accounts", "staff", "number", more).await;
    assert_eq!(
        (&staff["minimum"], &staff["maximum"]),
        (&json!(1), &json!(99.5))
    );
    let more = json!({ "minimum": "2020-01-31", "maximum": "today" });
    let (founded, made) = add(&ada, "accounts", "founded", "date", more).await;
    let answer = ada
        .send(
            "PUT",
            &founded,
            again(&made, json!({ "maximum": "2019-01-01" })),
        )
        .await;
    assert_eq!(why(&answer), (422, "maximum", "limits_reversed"));
    let answer = ada
        .send(
            "PUT",
            &founded,
            again(&made, json!({ "norm": "schemas.siret" })),
        )
        .await;
    assert_eq!(why(&answer), (422, "norm", "rule_mismatch"));

    for right in [
        json!({ "staff": 1, "founded": "2020-01-31" }),
        json!({ "staff": 99.5 }),
        // Nothing has to be filled in.
        json!({ "staff": null, "founded": null }),
    ] {
        create(&ada, "Juste", right).await;
    }
    let answer = refused(&ada, json!({ "staff": 100 })).await;
    assert_eq!(why(&answer), (422, "extended.staff", "number_out_of_range"));
    assert_eq!(answer.1["error"]["min"], 1.0);
    assert_eq!(answer.1["error"]["max"], 99.5);
    for day in ["2020-01-30", "2999-01-01"] {
        let answer = refused(&ada, json!({ "founded": day })).await;
        assert_eq!(why(&answer), (422, "extended.founded", "date_out_of_range"));
        assert_eq!(answer.1["error"]["min"], "2020-01-31");
        assert_eq!(answer.1["error"]["max"], "today");
    }

    // What had to be to come when it was typed is not wrong afterwards.
    let (path, visit) = add(&ada, "accounts", "visit", "date", json!({})).await;
    create(&ada, "Passé", json!({ "visit": "2021-05-01" })).await;
    let rule = again(&visit, json!({ "minimum": "today" }));
    ada.ok("PUT", &path, rule).await;
    refused(&ada, json!({ "visit": "2021-05-01" })).await;
    assert_eq!(
        off_rule(&ada, "accounts", &visit).await,
        json!({ "count": 0, "partial": false })
    );
    let rule = again(&visit, json!({ "minimum": "2022-01-01" }));
    ada.ok("PUT", &path, rule).await;
    assert_eq!(to_correct(&ada, "accounts", &visit).await, ["Passé"]);
}

#[sqlx::test(migrations = false)]
async fn only_what_someone_changes_is_checked(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = client(&db, &app, "One").await;
    let (contract_path, field) = add(&ada, "accounts", "contract", "text", json!({})).await;
    let several = json!({ "multiple": true });
    let (codes_path, codes) = add(&ada, "accounts", "codes", "text", several).await;
    let (_, sites) = add(
        &ada,
        "accounts",
        "sites",
        "object",
        json!({ "multiple": true }),
    )
    .await;
    let inner = format!(
        "/schemas/{}/fields",
        sites["nested_schema_id"].as_str().unwrap()
    );
    let site = json!({ "key": "ref", "labels": { "fr": "Référence" }, "type": "text" });
    let site = ada.ok("POST", &inner, site).await;
    let old = json!({ "contract": "vieux", "codes": ["ancien", "CT-2026-0001"],
                      "sites": [{ "ref": "vieux" }, { "ref": "CT-2026-0002" }] });
    let kept = create(&ada, "Ancien", old.clone()).await;
    let gone = create(&ada, "Archivé", old.clone()).await;
    ada.ok(
        "POST",
        &format!("/accounts/{}/archive", id(&gone)),
        Value::Null,
    )
    .await;
    create(&ada, "Récent", json!({ "contract": "CT-2026-0003" })).await;
    create(&ada, "Vide", json!({})).await;

    ada.ok("POST", NORMS, contract()).await;
    let norm = json!({ "norm": "numero_de_contrat" });
    ada.ok("PUT", &contract_path, again(&field, norm.clone()))
        .await;
    ada.ok("PUT", &codes_path, again(&codes, norm.clone()))
        .await;
    let path = format!("{inner}/{}", id(&site));
    ada.ok("PUT", &path, again(&site, norm)).await;

    // It is told, once for each account, and those archived apart.
    for field in [&field, &codes, &site] {
        let found = off_rule(&ada, "accounts", field).await;
        assert_eq!(found, json!({ "count": 1, "partial": false }));
        assert_eq!(to_correct(&ada, "accounts", field).await, ["Ancien"]);
    }
    let archived = format!("/accounts?archived=true&off_rule={}", id(&field));
    let archived = ada.ok("GET", &archived, Value::Null).await;
    assert_eq!(archived["items"][0]["name"], "Archivé");

    // The rest can change, and what was there stays among new values.
    let path = format!("/accounts/{}", id(&kept));
    let change = async |version: i64, extended: &Value| {
        let account = account("Renommé", extended);
        let input = json!({ "version": version, "account": account });
        ada.send("PUT", &path, input).await
    };
    let answer = change(1, &old).await;
    assert_eq!(answer.0, StatusCode::OK, "{}", answer.1);
    let mut next = old.clone();
    next["codes"] = json!(["CT-2026-0009", "ancien"]);
    next["sites"] = json!([{ "ref": "vieux" }]);
    let answer = change(2, &next).await;
    assert_eq!(answer.1["extended"], next);
    for (values, field) in [
        (json!({ "contract": "neuf" }), "extended.contract"),
        // The right one is told among several.
        (
            json!({ "codes": ["CT-2026-0001", "ancien", "neuf"] }),
            "extended.codes[2]",
        ),
        (
            json!({ "sites": [{ "ref": "neuf" }] }),
            "extended.sites[0].ref",
        ),
        // It was in another property.
        (json!({ "contract": "ancien" }), "extended.contract"),
    ] {
        let answer = change(3, &with(next.clone(), values)).await;
        assert_eq!(why(&answer), (422, field, "off_norm"));
        let error = &answer.1["error"];
        assert_eq!(error["example"], "CT-2026-0042");
        assert_eq!(error["messages"], contract()["messages"]);
    }

    // Written in groups, kept without them.
    let more = json!({ "norm": "schemas.siret" });
    add(&ada, "accounts", "siret", "text", more).await;
    let made = create(&ada, "Siret", json!({ "siret": "732 829 320 00074" })).await;
    assert_eq!(made["extended"]["siret"], "73282932000074");
    refused(&ada, json!({ "siret": "732 829 320 00075" })).await;
}

#[sqlx::test(migrations = false)]
async fn the_tables_linked_to_an_object_have_norms_too(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = client(&db, &app, "One").await;
    ada.ok("POST", NORMS, contract()).await;
    let account = create(&ada, "Kerven", json!({})).await;
    let contacts = async |value: &str| {
        let extended = json!({ "ref": value });
        let input = json!({
            "contact": { "last_name": value, "extended": extended },
            "emails": [{ "kind": "work", "value": "a@example.com", "extended": extended }],
            "phones": [{ "kind": "mobile", "value": "0611223344", "extended": extended }],
            "account": { "account_id": account["id"], "extended": extended },
        });
        ada.send("POST", "/contacts", input).await
    };
    let addresses = format!("/accounts/{}/addresses", id(&account));
    let address = |value: &str| {
        json!({ "kind": "billing", "line1": "1 rue", "city": "Brest", "country": "FR",
                "extended": { "ref": value } })
    };
    let mut fields = Vec::new();
    for table in [
        "contacts",
        "contacts.emails",
        "contacts.phones",
        "contacts.links",
        "accounts.addresses",
    ] {
        let (path, made) = add(&ada, table, "ref", "text", json!({})).await;
        fields.push((table, path, made));
    }
    assert_eq!(contacts("vieux").await.0, StatusCode::CREATED);
    // Two lines of the same account.
    ada.ok("POST", &addresses, address("vieux")).await;
    let line = ada.ok("POST", &addresses, address("ancien")).await;
    for (table, path, made) in &fields {
        let rule = again(made, json!({ "norm": "numero_de_contrat" }));
        ada.ok("PUT", path, rule).await;
        assert_eq!(off_rule(&ada, table, made).await["count"], 1, "{table}");
        let (object, name) = match *table {
            "accounts.addresses" => ("accounts", "Kerven"),
            _ => ("contacts", "vieux"),
        };
        assert_eq!(to_correct(&ada, object, made).await, [name], "{table}");
        let answer = match *table {
            "accounts.addresses" => ada.send("POST", &addresses, address("neuf")).await,
            _ => contacts("neuf").await,
        };
        assert_eq!(why(&answer).2, "off_norm", "{table}: {}", answer.1);
        // Only this one asks something yet.
        let rule = again(made, json!({}));
        ada.ok("PUT", path, rule).await;
    }
    let (_, path, made) = &fields[4];
    let rule = again(made, json!({ "norm": "numero_de_contrat" }));
    ada.ok("PUT", path, rule).await;
    let path = format!("{addresses}/{}", id(&line));
    let moved = with(address("ancien"), json!({ "city": "Lorient" }));
    ada.ok("PUT", &path, moved).await;
    let answer = ada.send("PUT", &path, address("autre")).await;
    assert_eq!(why(&answer), (422, "extended.ref", "off_norm"));

    // Each list only knows its own properties.
    assert!(to_correct(&ada, "contacts", &fields[4].2).await.is_empty());
    let path = format!("/schemas/tables/unknown/off_rule/{}", id(made));
    assert_eq!(ada.status("GET", &path, Value::Null).await, 404);
}

#[sqlx::test(migrations = false)]
async fn no_expression_can_hold_the_server(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = client(&db, &app, "One").await;
    // The slowest that can be written: each one is refused, or quick enough.
    for pattern in [
        "(a+)+b",
        "(a|aa)+$b",
        "(.*.*.*)*x",
        "[ab]*a[ab]{400}",
        r"(\w*a\w{10}){1,2}",
    ] {
        let tried = json!({ "pattern": pattern, "value": "a".repeat(1_000) });
        let start = std::time::Instant::now();
        let answer = ada.send("POST", &format!("{NORMS}/try"), tried).await;
        assert!(
            answer.0 == 200 || why(&answer).2 == "pattern_too_big",
            "{}",
            answer.1
        );
        assert!(start.elapsed().as_secs() < 5, "{pattern}");
    }
    let norm = json!({ "labels": { "fr": "Lente" }, "pattern": "[ab]*a[ab]{400}",
                       "example": "a".repeat(200).as_str(), "messages": { "fr": "Non" } });
    let answer = ada.send("POST", NORMS, norm).await;
    assert_eq!(why(&answer), (422, "example", "example_refused"));
}

#[sqlx::test(migrations = false)]
async fn a_norm_goes_to_production(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let (path, field) = add(claire, "contacts", "contract", "text", json!({})).await;
    let first = norelia.copy(norelia.input("Recette")).await;
    // As it was before there were norms.
    let mut tx = as_tenant(&pool, norelia.id).await;
    let (version, mut files): (uuid::Uuid, Value) =
        sqlx::query_as("SELECT version_id, files FROM system.settings_version_files")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    let fields = "settings/schemas.fields.json";
    let mut rows: Value = serde_json::from_str(files[fields].as_str().unwrap()).unwrap();
    for row in rows.as_array_mut().unwrap() {
        for column in ["norm", "minimum", "maximum", "format", "personal"] {
            row.as_object_mut().unwrap().remove(column).unwrap();
        }
    }
    files[fields] = json!(rows.to_string());
    let gone = files
        .as_object_mut()
        .unwrap()
        .remove("settings/schemas.norms.json");
    gone.unwrap();
    sqlx::query("UPDATE system.settings_version_files SET files = $2 WHERE version_id = $1")
        .bind(version)
        .bind(sqlx::types::Json(&files))
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let copy = norelia.copy(norelia.input("Essais")).await;
    assert_eq!(copy["version"], first["version"]);
    let recette = norelia.within(&copy);
    let base = copy["version"]["number"].as_i64().unwrap();
    let update = update_of(&copy);
    let apply = async |version: i64, choices: Value| {
        let input = json!({ "version": version, "choices": choices });
        claire.ok("POST", &update, input).await;
        let shown = ended(claire).await;
        assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    };
    let durand = create(claire, "Aciéries Durand", json!({})).await;
    let riou = json!({ "contact": { "last_name": "Riou", "extended": { "contract": "vieux" } },
                       "account": { "account_id": durand["id"] } });
    claire.ok("POST", "/contacts", riou).await;

    let answer = claire.send("POST", NORMS, contract()).await;
    assert_eq!(reason(&answer), (409, "settings_locked"));
    open(&recette).await;
    recette.ok("POST", NORMS, contract()).await;
    let rule = again(&field, json!({ "norm": "numero_de_contrat" }));
    recette.ok("PUT", &path, rule).await;
    let headcount = headcount(&recette).await;
    let limits = again(&headcount.1, json!({ "minimum": 1, "maximum": 500 }));
    recette.ok("PUT", &headcount.0, limits).await;
    let shown = recette.ok("GET", BATCH, Value::Null).await;
    let mut told = lines(&shown);
    told.sort();
    let expected = [
        "added Norme Numéro de contrat",
        "changed Propriété Effectif",
        "changed Propriété Le contract",
    ];
    assert_eq!(told, expected);
    // The name of the norm, not its key.
    assert!(shown.to_string().contains("Numéro de contrat"), "{shown}");
    recette.ok("POST", CLOSE, json!({ "name": "Normes" })).await;
    apply(base + 1, json!({})).await;

    // What does not respect it did not prevent anything.
    assert_eq!(off_rule(claire, "contacts", &field).await["count"], 1);
    let wrong = json!({ "contact": { "last_name": "Faux", "extended": { "contract": "neuf" } } });
    assert_eq!(
        why(&claire.send("POST", "/contacts", wrong).await).2,
        "off_norm"
    );
    let answer = refused(claire, json!({ "headcount": 501 })).await;
    assert_eq!(why(&answer).2, "number_out_of_range");

    // Neither does it in a copy where nobody is real.
    let last = norelia.copy(norelia.input("Dernière")).await;
    let copied = inside(&pool, "Dernière").await;
    let hidden: Option<String> = sqlx::query_scalar("SELECT x_contract FROM contacts.contacts")
        .fetch_one(&copied)
        .await
        .unwrap();
    assert_ne!(hidden.as_deref(), Some("vieux"));
    let late = norelia.within(&last);
    let contacts = late.ok("GET", "/contacts", Value::Null).await;
    let path_of = format!("/contacts/{}", id(&contacts["items"][0]));
    let contact = late.ok("GET", &path_of, Value::Null).await;
    let same = json!({ "version": contact["version"], "contact": {
        "last_name": "Autre", "extended": contact["extended"] } });
    late.ok("PUT", &path_of, same).await;

    // Deleted there with its property, that the production still needs.
    open(&recette).await;
    recette.ok("DELETE", &path, Value::Null).await;
    let norm = format!("{NORMS}/numero_de_contrat");
    recette.ok("DELETE", &norm, Value::Null).await;
    recette.ok("POST", CLOSE, json!({ "name": "Moins" })).await;
    let shown = claire.ok("GET", &update, Value::Null).await;
    let asked = used(&shown);
    assert_eq!((asked.len(), asked[0].0.as_str()), (1, "Le contract"));
    let choices = json!({ asked[0].2.as_str().unwrap(): "keep" });
    apply(base + 2, choices).await;
    let norms = claire.ok("GET", NORMS, Value::Null).await;
    let norms = norms.as_array().unwrap();
    assert!(norms.iter().any(|norm| norm["key"] == "numero_de_contrat"));
}

/// The number that Norelia has on its accounts, with its path.
async fn headcount(client: &Client) -> (String, Value) {
    let schemas = client.ok("GET", "/schemas", Value::Null).await;
    let fields = schemas.as_array().unwrap().iter();
    let mut fields = fields.flat_map(|schema| schema["fields"].as_array().unwrap());
    let field = fields.find(|field| field["key"] == "headcount").unwrap();
    let schema = field["schema_id"].as_str().unwrap();
    (
        format!("/schemas/{schema}/fields/{}", id(field)),
        field.clone(),
    )
}

#[sqlx::test(migrations = false)]
async fn without_the_right_nobody_makes_a_norm(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let claire = client(&db, &app, "Norelia").await;
    let role = json!({ "name": "Lecture", "permissions": ["accounts.read"] });
    let role = claire.ok("POST", "/roles", role).await;
    let mut ines = join_as(&claire, "ines", &role["id"]).await;
    let companies = ines.ok("GET", "/auth/me", Value::Null).await;
    ines.tenant = Some(companies["tenants"][0]["id"].as_str().unwrap().into());
    let norm = json!({ "labels": { "fr": "Agence" }, "pattern": "AG-[0-9]{3}",
                       "example": "AG-042", "messages": { "fr": "AG, puis 3 chiffres" } });
    let answer = ines.send("POST", "/schemas/norms", norm.clone()).await;
    assert_eq!(reason(&answer), (403, "missing_permission"));
    claire.ok("POST", "/schemas/norms", norm).await;
}

#[sqlx::test(migrations = false)]
async fn a_text_has_a_format(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let (_, plain) = add(claire, "accounts", "motto", "text", json!({})).await;
    assert_eq!(plain["format"], "single_line");
    let (_, number) = add(claire, "accounts", "staff", "number", json!({})).await;
    assert_eq!(number["format"], Value::Null);

    let diagram = json!({ "format": "mermaid" });
    let (path, made) = add(claire, "accounts", "process", "text", diagram).await;
    assert_eq!(made["format"], "mermaid");
    let text = "flowchart LR\n  A --> B";
    let account = create(claire, "Morel", json!({ "process": text })).await;
    assert_eq!(account["extended"]["process"], text);

    // As it is for who says nothing, and it changes even once there are values.
    let kept = claire.ok("PUT", &path, again(&made, json!({}))).await;
    assert_eq!(kept["format"], "mermaid");
    let ruled = json!({ "norm": "schemas.siren" });
    let answer = claire.send("PUT", &path, again(&made, ruled)).await;
    assert_eq!(why(&answer), (422, "norm", "rule_mismatch"));
    let lines = again(&made, json!({ "format": "multiline" }));
    assert_eq!(claire.ok("PUT", &path, lines).await["format"], "multiline");

    // Each type has its own.
    let (path, other) = add(claire, "accounts", "since", "date", json!({})).await;
    let wrong = again(&other, json!({ "format": "multiline" }));
    let answer = claire.send("PUT", &path, wrong).await;
    assert_eq!(why(&answer), (422, "format", "rule_mismatch"));
    let text = again(&other, json!({ "type": "text" }));
    assert_eq!(claire.ok("PUT", &path, text).await["format"], "single_line");
}
