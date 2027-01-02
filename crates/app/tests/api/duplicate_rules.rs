//! What makes two records the same one: who is refused, and what is told of those that
//! are archived.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join_as;
use crate::batches::{CLOSE, norelia, open};
use crate::common::{Client, app, client, db, inside};
use crate::copies::{ENVIRONMENTS, reason};
use crate::objects::{DEALS, close, field, id, ready, schema_of};
use crate::updates::{ended, update_of};
use crate::views::program;
use crate::workflow_actions::{self as actions, SUPPORT, button, constant, create as making, step};

const RULES: &str = "/schemas/duplicate_rules";

fn of(table: &str) -> String {
    format!("/schemas/tables/{table}/duplicate_rules")
}

fn rule(key: &str, name: &str, fields: &[&str]) -> Value {
    json!({ "key": key, "labels": { "fr": name }, "fields": fields, "loose": true })
}

fn account(name: &str, siren: Option<&str>) -> Value {
    json!({ "name": name, "status": "customer", "registration_number": siren })
}

async fn add(client: &Client, name: &str, siren: Option<&str>) -> Value {
    client.ok("POST", "/accounts", account(name, siren)).await
}

fn path(account: &Value) -> String {
    format!("/accounts/{}", id(account))
}

async fn archive(client: &Client, record: &str) {
    let path = format!("{record}/archive");
    client.ok("POST", &path, Value::Null).await;
}

/// A refusal: its status, its field and all that it tells.
async fn refused(client: &Client, method: &str, path: &str, body: Value) -> (u16, Value, Value) {
    let (status, answer) = client.send(method, path, body).await;
    let error = answer["error"].clone();
    (status.as_u16(), error["field"].clone(), error)
}

async fn total(client: &Client) -> Value {
    let page = client.ok("GET", "/accounts", Value::Null).await;
    page["total"].clone()
}

#[sqlx::test(migrations = false)]
async fn the_same_record_is_refused_twice(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = client(&db, &app, "One").await;
    let siren = rule("siren", "Même SIREN", &["registration_number", "status"]);
    let made = ada.ok("POST", &of("accounts"), siren).await;
    let name = rule("name", "Même nom", &["name"]);
    let name = ada.ok("POST", &of("accounts"), name).await;
    let all = ada.ok("GET", RULES, Value::Null).await;
    assert_eq!(all, json!([name, made]));

    let durand = add(&ada, "Durand", Some("732 829 320")).await;
    let refusal = json!({
        "code": "conflict", "reason": "duplicate", "field": "registration_number",
        "rule": { "fr": "Même SIREN" },
        "record": { "target": "accounts", "id": durand["id"], "name": "Durand" },
    });
    let (status, _, mut error) = refused(
        &ada,
        "POST",
        "/accounts",
        account("Autre", Some("732829320")),
    )
    .await;
    let fields = error.as_object_mut().unwrap().remove("fields").unwrap();
    assert_eq!((status, &error), (409, &refusal));
    assert_eq!(fields[0]["en"], "Company number");
    assert_eq!(fields.as_array().unwrap().len(), 2);
    assert_eq!(total(&ada).await, 1);

    // Both are needed, and what is empty is never the same.
    let mut prospect = account("Prospect", Some("732829320"));
    prospect["status"] = json!("prospect");
    let prospect = ada.ok("POST", "/accounts", prospect).await;
    add(&ada, "Sans 1", None).await;
    add(&ada, "Sans 2", Some("  ")).await;
    // The other rule, whatever the accents.
    let other = refused(&ada, "POST", "/accounts", account("DURÀND", None)).await;
    assert_eq!((other.0, other.1), (409, json!("name")));

    // A record that changes is refused too, and nothing else of it is saved.
    let change = |version: i64| json!({ "version": version, "account": account("Prospect", Some("732829320")) });
    let (status, _, error) = refused(&ada, "PUT", &path(&prospect), change(1)).await;
    assert_eq!((status, &error["record"]["id"]), (409, &durand["id"]));
    let kept = ada.ok("GET", &path(&prospect), Value::Null).await;
    assert_eq!(kept["status"], "prospect");

    // Its own values are not those of another one.
    let mut same = change(1);
    same["account"] = account("Durand", Some("732829320"));
    same["account"]["website"] = json!("https://durand.example");
    ada.ok("PUT", &path(&durand), same).await;

    // Without the rule, nothing stops it any more. No record changed.
    let gone = format!("{RULES}/{}", id(&made));
    assert_eq!(ada.status("DELETE", &gone, Value::Null).await, 204);
    ada.ok("PUT", &path(&prospect), change(1)).await;
    let left: i64 =
        sqlx::query_scalar("SELECT count(*) FROM schemas.compared WHERE rule = $1::uuid")
            .bind(id(&made))
            .fetch_one(&inside(&pool, "One").await)
            .await
            .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrations = false)]
async fn two_people_at_once_make_one_record(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = client(&db, &app, "One").await;
    let siren = rule("siren", "Même SIREN", &["registration_number"]);
    ada.ok("POST", &of("accounts"), siren).await;
    for round in 0..5 {
        let siren = format!("10000000{round}");
        let input = |name: &str| account(&format!("{name} {round}"), Some(&siren));
        let (one, two, three) = tokio::join!(
            ada.send("POST", "/accounts", input("Un")),
            ada.send("POST", "/accounts", input("Deux")),
            ada.send("POST", "/accounts", input("Trois")),
        );
        let answers = [one, two, three];
        let made = answers.iter().filter(|one| one.0 == StatusCode::CREATED);
        assert_eq!(made.count(), 1, "{answers:?}");
        for answer in answers.iter().filter(|one| one.0 != StatusCode::CREATED) {
            assert_eq!(reason(answer), (409, "duplicate"), "{}", answer.1);
        }
    }
    assert_eq!(total(&ada).await, 5);
}

#[sqlx::test(migrations = false)]
async fn a_rule_waits_for_the_duplicates_to_be_corrected(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = client(&db, &app, "One").await;
    let one = add(&ada, "Un", Some("111")).await;
    let two = add(&ada, "Deux", Some("1 1 1")).await;
    add(&ada, "Trois", Some("333")).await;
    let old = add(&ada, "Archivé", Some("333")).await;
    archive(&ada, &path(&old)).await;

    let today = format!("{}?fields=registration_number&loose=true", of("accounts"));
    let found = ada.ok("GET", &today, Value::Null).await;
    let group = json!({ "values": ["111"], "hidden": 0, "records": [
        { "target": "accounts", "id": one["id"], "name": "Un" },
        { "target": "accounts", "id": two["id"], "name": "Deux" },
    ] });
    let duplicates = json!({ "count": 2, "groups": [group] });
    assert_eq!(
        found,
        json!({ "records": 3, "duplicates": duplicates, "alike": null })
    );
    let strict = today.replace("true", "false");
    let strict = ada.ok("GET", &strict, Value::Null).await;
    assert_eq!(strict["duplicates"], Value::Null);

    let siren = rule("siren", "Même SIREN", &["registration_number"]);
    let (status, at, error) = refused(&ada, "POST", &of("accounts"), siren.clone()).await;
    assert_eq!((status, at), (409, json!("fields")));
    assert_eq!(error["reason"], "duplicates_exist");
    assert_eq!(error["duplicates"], duplicates);
    assert_eq!(ada.ok("GET", RULES, Value::Null).await, json!([]));
    let change = json!({ "version": 1, "account": account("Deux", Some("222")) });
    ada.ok("PUT", &path(&two), change).await;
    let made = ada.ok("POST", &of("accounts"), siren.clone()).await;

    // What cannot be saved, and why.
    let with = |key: &str, value: Value| {
        let mut input = rule("other", "Autre", &["name"]);
        input[key] = value;
        input
    };
    for (input, at, why) in [
        (with("key", json!("siren")), "key", "key_taken"),
        (with("key", json!("Mon SIREN")), "key", "key_format"),
        (
            with("labels", json!({ "fr": "meme siren" })),
            "labels.fr",
            "duplicate_rule_exists",
        ),
        (with("labels", json!({})), "labels.fr", "required"),
        (with("fields", json!([])), "fields", "required"),
        (
            with("fields", json!(["name", "name"])),
            "fields",
            "duplicate_value",
        ),
        (
            with("fields", json!(["nothing"])),
            "fields",
            "not_comparable",
        ),
        (
            with("fields", json!(["extended.nothing"])),
            "fields",
            "not_comparable",
        ),
    ] {
        let (_, field, error) = refused(&ada, "POST", &of("accounts"), input).await;
        assert_eq!(
            (&field, &error["reason"]),
            (&json!(at), &json!(why)),
            "{error}"
        );
    }

    // Changed, it looks at the other fields, and is refused the same way.
    let rule_path = format!("{RULES}/{}", id(&made));
    let update =
        |fields: Value| json!({ "labels": { "fr": "Même type" }, "fields": fields, "loose": true });
    let answer = ada.send("PUT", &rule_path, update(json!(["status"]))).await;
    assert_eq!(reason(&answer), (409, "duplicates_exist"));
    add(&ada, "Encore", None).await;
    let taken = ada
        .send("POST", "/accounts", account("Quatre", Some("111")))
        .await;
    assert_eq!(reason(&taken), (409, "duplicate"));
    ada.ok("PUT", &rule_path, update(json!(["name"]))).await;
    add(&ada, "Quatre", Some("111")).await;
    let taken = ada.send("POST", "/accounts", account("quatre", None)).await;
    assert_eq!(reason(&taken), (409, "duplicate"));
}

#[sqlx::test(migrations = false)]
async fn a_rule_keeps_its_fields(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let ada = client(&db, &app, "One").await;
    let fields = schema_of(&ada, "accounts").await;
    let code = ada.ok("POST", &fields, field("code", "Code", "text")).await;
    let mut tags = field("tags", "Mots", "text");
    tags["multiple"] = json!(true);
    ada.ok("POST", &fields, tags).await;

    let form = format!("{}/form", of("accounts"));
    let form = ada.ok("GET", &form, Value::Null).await;
    assert_eq!(form["action"]["key"], "add_duplicate_rule");
    let parameters = form["parameters"].as_array().unwrap();
    let choices = parameters
        .iter()
        .find(|one| one["key"] == "fields")
        .unwrap();
    let choices: Vec<_> = choices["choices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["value"])
        .collect();
    assert!(choices.contains(&&json!("extended.code")), "{choices:?}");
    assert!(
        choices.contains(&&json!("registration_number")),
        "{choices:?}"
    );
    assert!(!choices.contains(&&json!("extended.tags")), "{choices:?}");

    let made = ada
        .ok(
            "POST",
            &of("accounts"),
            rule("code", "Même code", &["extended.code"]),
        )
        .await;
    let coded = |name: &str, code: &str| {
        let mut input = account(name, None);
        input["extended"] = json!({ "code": code });
        input
    };
    ada.ok("POST", "/accounts", coded("Un", "É 1")).await;
    let (status, at, _) = refused(&ada, "POST", "/accounts", coded("Deux", "e1")).await;
    assert_eq!((status, at), (409, json!("extended.code")));

    // Nothing takes the field away from it.
    let at = format!("{fields}/{}", id(&code));
    let mut several = json!({ "labels": code["labels"], "required": false, "position": 1 });
    several["multiple"] = json!(true);
    for (method, path, body) in [
        ("DELETE", at.clone(), Value::Null),
        ("POST", format!("{at}/archive"), Value::Null),
        ("PUT", at.clone(), several),
    ] {
        let answer = ada.send(method, &path, body).await;
        assert_eq!(
            reason(&answer),
            (409, "setting_used"),
            "{method} {path}: {}",
            answer.1
        );
        let used = &answer.1["error"]["used_by"][0];
        assert_eq!(
            (&used["object"], &used["id"]),
            (&json!("duplicate_rule"), &made["id"])
        );
    }
    ada.status("DELETE", &format!("{RULES}/{}", id(&made)), Value::Null)
        .await;
    ada.ok("POST", &format!("{at}/archive"), Value::Null).await;
}

#[sqlx::test(migrations = false)]
async fn an_archived_one_is_told_and_stops_nobody(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let ada = &norelia.client;
    let siren = rule("siren", "Même SIREN", &["registration_number"]);
    ada.ok("POST", &of("accounts"), siren).await;
    let mut olds = Vec::new();
    for name in ["Ancienne", "Récente"] {
        let made = add(ada, name, Some("732829320")).await;
        archive(ada, &path(&made)).await;
        olds.push(made);
    }

    // Asked, nothing is saved. The last one comes first.
    let (status, at, error) = refused(
        ada,
        "POST",
        "/accounts?ask=true",
        account("Neuve", Some("732829320")),
    )
    .await;
    assert_eq!(
        (status, at, &error["reason"]),
        (409, Value::Null, &json!("archived_twins"))
    );
    let twins = error["twins"].as_array().unwrap();
    let names: Vec<_> = twins.iter().map(|one| &one["name"]).collect();
    assert_eq!(names, ["Récente", "Ancienne"]);
    assert!(twins[0]["archived_by"].is_string(), "{error}");
    assert!(twins[0]["archived_at"].is_string());
    assert_eq!(twins[0]["fields"][0]["en"], "Company number");
    assert_eq!(total(ada).await, 0);

    // Nobody else knows of them.
    let role = json!({ "name": "Les siennes", "permissions": ["accounts.write"] });
    let role = ada.ok("POST", "/roles", role).await;
    let hugo = join_as(ada, "hugo", &role["id"]).await;
    let other = refused(
        &hugo,
        "POST",
        "/accounts?ask=true",
        account("N", Some("732829320")),
    )
    .await;
    assert_eq!(other.0, 409, "{}", other.2);

    let new = add(ada, "Neuve", Some("732829320")).await;
    // None of them comes back as long as this one is there.
    let (status, at, error) = refused(
        ada,
        "POST",
        &format!("{}/restore", path(&olds[0])),
        Value::Null,
    )
    .await;
    assert_eq!((status, at), (409, Value::Null));
    assert_eq!(error["record"]["id"], new["id"]);
    archive(ada, &path(&new)).await;
    ada.ok("POST", &format!("{}/restore", path(&olds[0])), Value::Null)
        .await;
}

#[sqlx::test(migrations = false)]
async fn a_new_record_takes_what_an_archived_one_had(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let (_, _) = crate::linked_tables::both(&recette).await;
    let fields = schema_of(&recette, "accounts").await;
    recette
        .ok("POST", &fields, field("code", "Code", "text"))
        .await;
    close(&recette).await;
    let industries = recette.ok("GET", "/accounts/industries", Value::Null).await;
    let industry = industries[0].clone();
    let types = recette
        .ok("GET", "/accounts/address-types", Value::Null)
        .await;

    let mut old = account("Ancienne", Some("732829320"));
    old["industry"] = industry["key"].clone();
    old["extended"] = json!({ "code": "A-1" });
    let old = recette.ok("POST", "/accounts", old).await;
    let address = json!({ "kind": types[0]["key"], "line1": "1 rue de Paris", "city": "Lyon", "country": "FR" });
    let addresses = format!("{}/addresses", path(&old));
    let sent = recette.send("POST", &addresses, address).await;
    assert!(sent.0.is_success(), "{}", sent.1);
    let contracts = crate::linked_tables::CONTRACTS;
    let rows = format!("/linked/{contracts}");
    let contract = json!({ "extended": { "number": "C-1" } });
    recette
        .ok("POST", &format!("{rows}/{}", id(&old)), contract)
        .await;
    archive(&recette, &path(&old)).await;
    open(&recette).await;
    let withdrawn = format!("/accounts/industries/{}/archive", id(&industry));
    recette.ok("POST", &withdrawn, Value::Null).await;
    close(&recette).await;

    // What can be taken, and what cannot be chosen any more.
    let copy = format!("/schemas/copies/accounts/{}", id(&old));
    let copy = recette.ok("GET", &copy, Value::Null).await;
    assert_eq!(copy["values"]["registration_number"], "732829320");
    assert_eq!(copy["values"]["industry"], Value::Null);
    assert_eq!(copy["left_out"].as_array().unwrap().len(), 1, "{copy}");
    assert_eq!(copy["extended"], json!({ "code": "A-1" }));
    let parts = copy["parts"].as_array().unwrap().iter();
    let mut parts: Vec<_> = parts
        .map(|one| (one["target"].as_str().unwrap(), &one["count"]))
        .collect();
    parts.sort_unstable_by_key(|one| one.0);
    assert_eq!(
        parts,
        [("accounts.addresses", &json!(1)), (contracts, &json!(1))]
    );

    let url = format!("/accounts?ask=false&rows_of={}", id(&old));
    let new = recette
        .ok("POST", &url, account("Neuve", Some("732829320")))
        .await;
    let found = recette
        .ok("GET", &format!("{rows}/{}", id(&new)), Value::Null)
        .await;
    assert!(found.to_string().contains("C-1"), "{found}");
    let found = recette.ok("GET", &path(&new), Value::Null).await;
    assert!(found.to_string().contains("1 rue de Paris"), "{found}");
    let unknown = "/accounts?rows_of=018f0000-0000-7000-8000-000000000000";
    let answer = recette.send("POST", unknown, account("X", None)).await;
    assert_eq!(answer.0, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = false)]
async fn the_rows_of_linked_tables_and_the_objects_of_a_module_have_rules(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    crate::linked_tables::both(&recette).await;
    let contracts = crate::linked_tables::CONTRACTS;
    let number = rule("number", "Même contrat", &["extended.number"]);
    recette.ok("POST", &of(contracts), number).await;
    let named = rule("name", "Même nom", &["name"]);
    recette.ok("POST", &of("m_sales.deal"), named).await;
    let emails = rule("email", "Même e-mail", &["value"]);
    recette.ok("POST", &of("contacts.emails"), emails).await;
    close(&recette).await;

    let (un, deux) = (
        add(&recette, "Un", None).await,
        add(&recette, "Deux", None).await,
    );
    let line = json!({ "extended": { "number": "C-1" } });
    let rows = |account: &Value| format!("/linked/{contracts}/{}", id(account));
    recette.ok("POST", &rows(&un), line.clone()).await;
    let (status, at, error) = refused(&recette, "POST", &rows(&deux), line.clone()).await;
    assert_eq!((status, at), (409, json!("extended.number")));
    assert_eq!(error["record"]["name"], "Un");
    // Archived with its record, and back with it.
    archive(&recette, &path(&un)).await;
    recette.ok("POST", &rows(&deux), line).await;
    let back = refused(
        &recette,
        "POST",
        &format!("{}/restore", path(&un)),
        Value::Null,
    )
    .await;
    assert_eq!((back.0, &back.2["record"]["name"]), (409, &json!("Deux")));

    let deal = json!({ "name": "Affaire", "assigned_user_id": null });
    let first = recette.ok("POST", DEALS, deal.clone()).await;
    let again = refused(&recette, "POST", DEALS, deal.clone()).await;
    assert_eq!((again.0, again.1), (409, json!("name")));
    assert_eq!(again.2["record"]["target"], "m_sales.deal");
    archive(&recette, &format!("{DEALS}/{}", id(&first))).await;
    let asked = refused(&recette, "POST", &format!("{DEALS}?ask=true"), deal).await;
    assert_eq!(asked.2["twins"][0]["name"], "Affaire");

    let contact = |name: &str| {
        json!({ "contact": { "last_name": name },
                "emails": [{ "value": "ada@example.com", "kind": "work" }] })
    };
    let types = recette
        .ok("GET", "/contacts/email-types", Value::Null)
        .await;
    let contact = |name: &str| {
        let mut contact = contact(name);
        contact["emails"][0]["kind"] = types[0]["key"].clone();
        contact
    };
    recette.ok("POST", "/contacts", contact("Lovelace")).await;
    let (status, _, error) = refused(&recette, "POST", "/contacts", contact("Autre")).await;
    assert_eq!(
        (status, &error["record"]["name"]),
        (409, &json!("Lovelace")),
        "{error}"
    );
}

#[sqlx::test(migrations = false)]
async fn programs_and_workflows_are_refused_or_told(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = actions::ready(&db).await;
    let twice = rule("name", "Même ticket", &["name"]);
    recette.ok("POST", &of("m_support.ticket"), twice).await;
    let named = rule("name", "Même nom", &["name"]);
    recette.ok("POST", &of("accounts"), named).await;
    let mut running = step("running", "En cours", json!([]));
    let folder = json!({ "extended.folder": constant(json!("D")) });
    running["actions"] = json!([making("one", actions::TICKET, "Installer", folder)]);
    let ready = step("ready", "À préparer", json!([button("Lancer", "running")]));
    let workflow = json!({ "key": "installation", "labels": { "fr": "Installation" },
        "object": "account",
        "definition": { "starts": [{ "event": "account.created" }], "steps": [ready, running] } });
    recette.ok("POST", SUPPORT, workflow).await;
    close(&recette).await;

    let (un, deux) = (
        actions::account(&recette, "Un", None).await,
        actions::account(&recette, "Deux", None).await,
    );
    actions::settle(&db).await;
    assert_eq!(actions::press(&recette, &un, 0).await.0, 204);
    let answer = actions::press(&recette, &deux, 0).await;
    assert_eq!(answer.0, StatusCode::CONFLICT, "{}", answer.1);
    assert!(answer.1.to_string().contains("Même ticket"), "{}", answer.1);
    assert_eq!(actions::at(&recette, &deux).await, "ready");
    // Archived, it is only told.
    let old = actions::made(&recette, actions::TICKETS).await.remove(0);
    archive(&recette, &format!("{}/{}", actions::TICKETS, id(&old))).await;
    assert_eq!(actions::press(&recette, &deux, 0).await.0, 204);
    let passages = actions::passages(&recette, &format!("/accounts/{deux}")).await;
    let told = passages
        .iter()
        .find_map(|(_, last, _)| last["made"][0]["archived_duplicate"].as_str());
    assert_eq!(told, Some(id(&old)), "{passages:?}");

    let agent = program(&recette, &["accounts.write", "accounts.archive"]).await;
    let create = "/v1/views/accounts/actions/create";
    let made = async |name: &str| {
        let values = json!({ "name": name });
        agent
            .send("POST", create, json!({ "values": values }))
            .await
    };
    let first = made("Premier").await;
    assert!(first.0.is_success(), "{}", first.1);
    assert_eq!(first.1["archived_duplicates"], Value::Null);
    let again = made("PREMIER").await;
    assert_eq!(again.0, StatusCode::UNPROCESSABLE_ENTITY, "{}", again.1);
    assert!(again.1.to_string().contains("Premier"), "{}", again.1);
    archive(
        &recette,
        &format!("/accounts/{}", first.1["key"].as_str().unwrap()),
    )
    .await;
    let third = made("premier").await;
    assert!(third.0.is_success(), "{}", third.1);
    let told = &third.1["archived_duplicates"][0];
    assert_eq!(
        (&told["key"], &told["name"]),
        (&first.1["key"], &json!("Premier"))
    );
}

/// With the real Supabase and Greenmask.
#[sqlx::test(migrations = false)]
async fn a_rule_goes_to_the_production_once_it_has_no_duplicate(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = norelia(&db).await;
    let claire = &norelia.client;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    let base = copy["version"]["number"].as_i64().unwrap();
    let (un, deux) = (
        add(claire, "Un", Some("111")).await,
        add(claire, "Deux", Some("111")).await,
    );

    open(&recette).await;
    let siren = rule("siren", "Même SIREN", &["registration_number"]);
    recette.ok("POST", &of("accounts"), siren).await;
    recette.ok("POST", CLOSE, json!({ "name": "SIREN" })).await;
    let update = update_of(&copy);
    let shown = claire.ok("GET", &update, Value::Null).await;
    let changes = shown["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 1, "{shown}");
    assert_eq!(changes[0]["duplicates"]["count"], 2, "{shown}");
    let input = json!({ "version": base + 1, "choices": {} });
    let (status, _, error) = refused(claire, "POST", &update, input.clone()).await;
    assert_eq!((status, &error["reason"]), (409, &json!("duplicates_of")));
    let found = error["duplicates"]["groups"][0]["records"]
        .as_array()
        .unwrap();
    assert_eq!([&found[0]["id"], &found[1]["id"]], [&un["id"], &deux["id"]]);
    let shown = claire.ok("GET", ENVIRONMENTS, Value::Null).await;
    assert_eq!(shown["update"], Value::Null);

    let change = json!({ "version": 1, "account": account("Deux", Some("222")) });
    claire.ok("PUT", &path(&deux), change).await;
    claire.ok("POST", &update, input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    let taken = claire
        .send("POST", "/accounts", account("Trois", Some("222")))
        .await;
    assert_eq!(reason(&taken), (409, "duplicate"));

    // A copy made from it has the rule and its records, whatever was made up for them.
    let other = norelia.copy(norelia.input("Essais")).await;
    let essais = norelia.within(&other);
    assert_eq!(
        essais
            .ok("GET", RULES, Value::Null)
            .await
            .as_array()
            .unwrap()
            .len(),
        1
    );
    add(&essais, "Un", Some("999")).await;
    let taken = essais
        .send("POST", "/accounts", account("Deux", Some("999")))
        .await;
    assert_eq!(reason(&taken), (409, "duplicate"));
}
