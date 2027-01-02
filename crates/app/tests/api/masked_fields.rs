//! Fields that only tell the last characters of their values, such as an IBAN.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::backups::join_as;
use crate::common::{Client, app, db};
use crate::feed::{expose, reader, rows};
use crate::modules::{refusal, why};
use crate::objects::{close, field, id, schema_of};
use crate::removal::get;
use crate::services::{KEY, sms};
use crate::users::tenant;
use crate::views::program;
use crate::workflow_actions::{SUPPORT, constant, copy, labels, step};
use crate::workflow_services::{bodies, set, settle};

const IBAN: &str = "FR7630006000011234567890189";
const OTHER: &str = "FR7630006000011234567894417";
const ACCOUNT: &str = "account";

fn masked(mut field: Value, roles: &[&Value]) -> Value {
    field["masked"] = json!(true);
    field["seen_by"] = json!(roles);
    field
}

/// The same without what never changes.
fn update(mut field: Value) -> Value {
    field.as_object_mut().unwrap().remove("key");
    field["required"] = json!(false);
    field["position"] = json!(0);
    field
}

fn iban() -> Value {
    field("iban", "IBAN", "text")
}

async fn add(client: &Client, name: &str, iban: Option<&str>) -> String {
    let account = json!({ "name": name, "status": "customer", "extended": { "iban": iban } });
    let made = client.ok("POST", "/accounts", account).await;
    id(&made).to_owned()
}

async fn save(client: &Client, account: &str, name: &str, extended: Value) -> (StatusCode, Value) {
    let path = format!("/accounts/{account}");
    let version = get(client, &path).await["version"].clone();
    let account = json!({ "name": name, "status": "customer", "extended": extended });
    let body = json!({ "version": version, "account": account });
    client.send("PUT", &path, body).await
}

async fn reveal(client: &Client, account: &str, field: &Value) -> (StatusCode, Value) {
    let path = format!("/schemas/masked/{ACCOUNT}/{account}/reveal");
    client.send("POST", &path, json!({ "field": field })).await
}

/// What the history of an account tells of the values that were shown: to whom, and for
/// which service.
async fn shown(client: &Client, account: &str) -> Vec<(String, Value)> {
    let history = get(client, &format!("/accounts/{account}/history")).await;
    let events = history.as_array().unwrap().iter();
    events
        .filter(|event| event["kind"] == "shown_value.created")
        .map(|event| {
            let row = &event["changes"][0]["after"];
            assert_eq!(row["labels"]["fr"], "IBAN", "{event}");
            (
                event["actor_name"].to_string(),
                row["service"]["fr"].clone(),
            )
        })
        .collect()
}

async fn role(client: &Client, name: &str) -> Value {
    let role = json!({ "name": name, "permissions": ["accounts.write", "api.create_key"] });
    client.ok("POST", "/roles", role).await["id"].clone()
}

#[sqlx::test(migrations = false)]
async fn only_the_end_of_a_masked_value_is_told(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let fields = schema_of(&ada, "accounts").await;
    let made = ada.ok("POST", &fields, iban()).await;
    assert_eq!(made["masked"], false);
    let durand = add(&ada, "Durand", Some(IBAN)).await;
    let path = format!("/accounts/{durand}");
    assert_eq!(get(&ada, &path).await["extended"]["iban"], IBAN);

    // At once, for an administrator too, and for what it was.
    let at = format!("{fields}/{}", id(&made));
    ada.ok("PUT", &at, update(masked(iban(), &[]))).await;
    assert_eq!(get(&ada, &path).await["extended"]["iban"], "•••• 0189");
    let all = [
        path.clone(),
        "/accounts".to_owned(),
        format!("{path}/history"),
        "/events".to_owned(),
        "/v1/views/accounts/records".to_owned(),
        format!("/v1/views/accounts/records/{durand}"),
    ];
    for path in &all {
        let (status, told) = ada.get(path).await;
        assert_eq!(status.as_u16(), 200, "{path} {told}");
        assert!(!told.to_string().contains("FR76"), "{path} {told}");
    }

    // What nobody touched stays, and another one is typed without seeing it.
    let (status, same) = save(&ada, &durand, "Durand SA", json!({ "iban": "•••• 0189" })).await;
    assert_eq!(
        (status.as_u16(), &same["extended"]["iban"]),
        (200, &json!("•••• 0189"))
    );
    assert_eq!(reveal(&ada, &durand, &made["id"]).await.1["value"], IBAN);
    let (_, changed) = save(&ada, &durand, "Durand", json!({ "iban": OTHER })).await;
    assert_eq!(changed["extended"]["iban"], "•••• 4417");
    assert_eq!(reveal(&ada, &durand, &made["id"]).await.1["value"], OTHER);
    let typed = save(&ada, &durand, "Durand", json!({ "iban": "•••• 0000" })).await;
    assert_eq!(why(&typed), refusal(422, "extended.iban", "mask_typed"));
    let history = get(&ada, &format!("{path}/history")).await;
    let change = history.as_array().unwrap().iter().find_map(|event| {
        let change = &event["changes"][0];
        (event["kind"] == "account.updated" && change["after"]["name"] == "Durand")
            .then(|| event["changes"].to_string())
    });
    let change = change.unwrap();
    assert!(
        change.contains("•••• 0189") && change.contains("•••• 4417"),
        "{change}"
    );

    // The same for a report, that could find all of it by a filter.
    expose(&ada, &[("account", &["extended.iban", "iban"])]).await;
    let (report, _) = reader(&ada, "Power BI", &["accounts.read"]).await;
    let found = rows(&report, "account").await;
    assert_eq!(found[0]["iban"], "•••• 4417", "{found:?}");
    let filter = format!("account?$filter=startswith(iban,'{}')", &OTHER[..4]);
    assert_eq!(rows(&report, &filter).await, Vec::<Value>::new());

    // Nor does a copy take it: it is typed again.
    let copied = get(&ada, &format!("/schemas/copies/accounts/{durand}")).await;
    assert_eq!(copied["extended"], json!({}), "{copied}");
    assert_eq!(copied["left_out"], json!([{ "fr": "IBAN" }]), "{copied}");

    // A short one tells nothing.
    let short = add(&ada, "Court", Some("0189")).await;
    assert_eq!(
        get(&ada, &format!("/accounts/{short}")).await["extended"]["iban"],
        "••••"
    );

    // Emptied, then told to everyone again: only once someone says so.
    let (_, empty) = save(&ada, &short, "Court", json!({})).await;
    assert_eq!(empty["extended"], json!({}));
    let answer = ada.send("PUT", &at, update(iban())).await;
    assert_eq!(answer.0.as_u16(), 200, "what is not said stays");
    let mut open = update(iban());
    open["masked"] = json!(false);
    let answer = ada.send("PUT", &at, open.clone()).await;
    assert_eq!(why(&answer), refusal(409, "masked", "unmasking"));
    open["confirmed"] = json!(true);
    ada.ok("PUT", &at, open).await;
    assert_eq!(get(&ada, &path).await["extended"]["iban"], OTHER);
}

#[sqlx::test(migrations = false)]
async fn the_chosen_roles_see_it_whole_and_the_history_says_so(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let (ventes, compta) = (role(&ada, "Ventes").await, role(&ada, "Compta").await);
    let hugo = join_as(&ada, "hugo", &ventes).await;
    let claire = join_as(&ada, "claire", &compta).await;
    let fields = schema_of(&ada, "accounts").await;
    let nobody = json!(Uuid::now_v7());
    let answer = ada.send("POST", &fields, masked(iban(), &[&nobody])).await;
    assert_eq!(answer.0.as_u16(), 422, "{}", answer.1);
    let made = ada.ok("POST", &fields, masked(iban(), &[&compta])).await;
    let durand = add(&hugo, "Durand", Some(IBAN)).await;
    let none = add(&hugo, "Sans", None).await;

    // Whoever cannot sees no button, and nothing goes around it.
    let actions = format!("/views/account/records/{durand}/actions");
    let has = |actions: Value| {
        let mut all = actions.as_array().unwrap().iter();
        all.any(|one| one["key"] == "reveal")
    };
    for (client, can) in [(&hugo, false), (&claire, true), (&ada, true)] {
        assert_eq!(has(get(client, &actions).await), can);
        let seen = get(client, "/schemas/masked/seen").await;
        assert_eq!(seen, if can { json!([made["id"]]) } else { json!([]) });
        let answer = reveal(client, &durand, &made["id"]).await;
        assert_eq!(answer.0.as_u16(), if can { 200 } else { 404 });
    }
    assert!(!has(get(
        &claire,
        &format!("/views/account/records/{none}/actions")
    )
    .await));
    assert_eq!(reveal(&claire, &none, &made["id"]).await.0.as_u16(), 404);
    let told = shown(&hugo, &durand).await;
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(
        told.iter().any(|(who, _)| who.contains("claire")),
        "{told:?}"
    );

    // That of a row of the record too.
    let rows = schema_of(&ada, "accounts.addresses").await;
    let code = masked(field("code", "Code", "text"), &[]);
    let code = ada.ok("POST", &rows, code).await;
    let address = |city: &str, code: &str| {
        json!({ "kind": "billing", "line1": "1 rue X", "city": city, "country": "FR",
                "extended": { "code": code } })
    };
    let addresses = format!("/accounts/{none}/addresses");
    ada.ok("POST", &addresses, address("Lyon", "12345678"))
        .await;
    ada.ok("POST", &addresses, address("Nice", "87654321"))
        .await;
    let told = get(&ada, &format!("/accounts/{none}")).await;
    let all = told["addresses"].as_array().unwrap().iter();
    for address in all {
        let (told, whole) = match address["city"].as_str() {
            Some("Lyon") => ("•••• 5678", "12345678"),
            _ => ("•••• 4321", "87654321"),
        };
        assert_eq!(address["extended"]["code"], told);
        let path = format!("/schemas/masked/{ACCOUNT}/{none}/reveal");
        let asked = json!({ "field": code["id"], "row": address["id"] });
        assert_eq!(ada.ok("POST", &path, asked).await["value"], whole);
    }

    // Found by all of it, and only by who can see it.
    let found = async |client: &Client, text: &str| {
        let text = text.replace(' ', "%20");
        get(client, &format!("/accounts?search={text}")).await["total"].clone()
    };
    assert_eq!(found(&claire, IBAN).await, 1);
    assert_eq!(found(&claire, "fr76 3000 6000 0112 3456 7890 189").await, 1);
    assert_eq!(found(&claire, "0189").await, 0);
    assert_eq!(found(&hugo, IBAN).await, 0);

    // The same for a program: what it asks for is noted, and never kept.
    let path = format!("/v1/views/accounts/records/{durand}/actions/reveal");
    let blind = program(&hugo, &["accounts.write"]).await;
    assert_eq!(blind.get(&path).await.0.as_u16(), 404);
    let robot = program(&claire, &["accounts.write"]).await;
    let asked = get(&robot, &path).await;
    let choices = &asked["parameters"][0]["values"];
    assert_eq!(choices[0]["key"], "extended.iban", "{asked}");
    assert!(!asked.to_string().contains("FR76"), "{asked}");
    let doing = json!({ "values": { "value": "extended.iban" }, "request": asked["request"] });
    let done = robot.ok("POST", &path, doing.clone()).await;
    assert_eq!(done["shown"], IBAN);
    let again = robot.ok("POST", &path, doing).await;
    assert!(again["shown"].is_null(), "{again}");
    assert_eq!(shown(&hugo, &durand).await.len(), 3);
}

#[sqlx::test(migrations = false)]
async fn rules_look_at_the_whole_value_without_telling_it(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let fields = schema_of(&ada, "accounts").await;
    let mut norm = masked(iban(), &[]);
    norm["norm"] = json!("schemas.siret");
    ada.ok("POST", &fields, norm).await;
    let bad = json!({ "name": "Faux", "status": "customer", "extended": { "iban": "FR761" } });
    let (status, answer) = ada.send("POST", "/accounts", bad).await;
    assert_eq!(status.as_u16(), 422);
    assert!(!answer.to_string().contains("FR761"), "{answer}");

    // Twice the same one: the two that end the same way are not.
    let valid = "73282932000074";
    let durand = add(&ada, "Durand", Some(valid)).await;
    let rules = "/schemas/tables/accounts/duplicate_rules";
    let rule = json!({ "key": "iban", "labels": { "fr": "Même IBAN" },
                       "fields": ["extended.iban"], "loose": true });
    ada.ok("POST", rules, rule).await;
    let twin = json!({ "name": "Jumeau", "status": "customer", "extended": { "iban": valid } });
    let (status, answer) = ada.send("POST", "/accounts", twin).await;
    assert_eq!(status.as_u16(), 409, "{answer}");
    assert!(!answer.to_string().contains("732"), "{answer}");

    // A guard compares all of it, and not a part.
    let guard = |is: &str, value: &str| {
        json!({ "labels": { "fr": format!("{is} {value}") }, "object": ACCOUNT, "definition": {
            "matching": "all", "conditions": [
                { "type": "field", "field": "extended.iban", "is": is, "value": value }] } })
    };
    let (status, answer) = ada.send("POST", "/guards", guard("contains", "732")).await;
    assert_eq!(status.as_u16(), 422, "{answer}");
    let same = ada.ok("POST", "/guards", guard("is", valid)).await;
    let page = format!("/accounts?guard={}", same["key"].as_str().unwrap());
    assert_eq!(get(&ada, &page).await["total"], 1);
    // Even while the record is typed, by someone who only has the mask.
    let rule = json!({ "object": ACCOUNT, "labels": { "fr": "Pas lui" }, "action": "create",
                       "guard": same["key"], "message": { "fr": "Non." } });
    ada.ok("POST", "/refusals/rules", rule).await;
    let (status, _) = save(&ada, &durand, "Durand SA", json!({ "iban": "•••• 0074" })).await;
    assert_eq!(status.as_u16(), 200);

    // Only a single text on a table can be masked.
    for (kind, multiple) in [("number", false), ("text", true)] {
        let mut wrong = masked(field("other", "Autre", kind), &[]);
        wrong["multiple"] = json!(multiple);
        let answer = ada.send("POST", &fields, wrong).await;
        assert_eq!(why(&answer), refusal(422, "masked", "not_maskable"));
    }
}

#[sqlx::test(migrations = false)]
async fn a_service_outside_gets_all_of_it_and_the_history_says_so(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette, site, _) = set(&pool, &db, true).await;
    let fields = schema_of(&recette, "accounts").await;
    recette.ok("POST", &fields, masked(iban(), &[])).await;
    // Its script names the field.
    let mut pay = sms();
    pay["key"] = json!("pay");
    pay["labels"] = labels("Payer");
    pay["definition"]["object"] = json!(ACCOUNT);
    pay["definition"]["body"] = json!(r#"{ "to": $.iban, "text": $.message }"#);
    let path = format!(
        "/services/{}",
        id(&recette.ok("POST", "/services", pay).await)
    );
    let key = json!({ "access_key": KEY });
    recette.ok("PUT", &format!("{path}/key"), key).await;
    recette
        .ok("PUT", &format!("{path}/live"), json!({ "live": true }))
        .await;
    let note = json!({ "mode": "text", "text": [{ "text": "Virement " }, { "hole": {
        "source": "record.extended.iban" } }] });
    let mut first = step("ready", "À payer", json!([]));
    first["actions"] = json!([
        { "key": "pay", "service": "m_postal:pay", "context": {}, "values": {
            "record": { "mode": "link", "source": "record" },
            "number": constant(json!("06")), "message": copy("record.extended.iban") } },
        { "key": "keep", "service": "crm:fill_field",
          "context": { "object": ACCOUNT, "field": "extended.folder" },
          "values": { "record": { "mode": "link", "source": "record" }, "value": note } },
    ]);
    let workflow = json!({ "key": "payment", "labels": labels("Paiement"), "object": ACCOUNT,
        "definition": { "starts": [{ "event": "account.created" }], "steps": [first] } });
    recette.ok("POST", SUPPORT, workflow).await;
    close(&recette).await;
    let durand = add(&recette, "Durand", Some(IBAN)).await;
    settle(&db).await;
    settle(&db).await;
    let sent = bodies(&site);
    assert!(
        sent.contains(&json!({ "to": IBAN, "text": IBAN })),
        "{sent:?}"
    );
    let told = shown(&recette, &durand).await;
    assert!(
        told.iter().all(|(_, service)| service == "Payer"),
        "{told:?}"
    );
    assert_eq!(told.len(), 2, "{told:?}");
    let account = get(&recette, &format!("/accounts/{durand}")).await;
    assert_eq!(account["extended"]["folder"], "Virement •••• 0189");
    assert!(!account.to_string().contains("FR76"), "{account}");
}
