//! What programs and agents do with what belongs to a record: its addresses, its e-mails,
//! its phones, the people of an account, and the rows of the tables linked to it.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::access_profiles::bob;
use crate::actions::{actions, errors, parameters};
use crate::common::{Client, app, db};
use crate::linked_tables::{CONTRACTS, both};
use crate::objects::{close, field, id, ready, schema_of};
use crate::presets::{give, make, preset};
use crate::users::tenant;
use crate::views::{program, read};

const BOTH: &[&str] = &["accounts.write", "contacts.write"];

/// A record as an agent reaches it.
struct Record<'a> {
    agent: &'a Client,
    path: String,
}

impl<'a> Record<'a> {
    fn new(agent: &'a Client, view: &str, key: &str) -> Self {
        let path = format!("/v1/views/{view}/records/{key}");
        Self { agent, path }
    }

    async fn actions(&self) -> Vec<String> {
        actions(&self.agent.ok("GET", &self.path, Value::Null).await)
    }

    async fn describe(&self, action: &str) -> Value {
        let path = format!("{}/actions/{action}", self.path);
        self.agent.ok("GET", &path, Value::Null).await
    }

    async fn act(&self, action: &str, values: Value) -> Value {
        let path = format!("{}/actions/{action}", self.path);
        let doing = json!({ "values": values });
        self.agent.ok("POST", &path, doing).await
    }

    async fn refused(&self, action: &str, values: Value) -> (u16, Value) {
        let path = format!("{}/actions/{action}", self.path);
        let doing = json!({ "values": values });
        let (status, answer) = self.agent.send("POST", &path, doing).await;
        (status.as_u16(), answer["error"].clone())
    }

    /// The rows that an action can be about, with their names.
    async fn lines(&self, action: &str) -> Vec<(String, String)> {
        let told = self.describe(action).await;
        let line = &told["parameters"][0];
        assert_eq!(line["name"], "line");
        let lines = line["values"].as_array().unwrap().iter();
        let text = |one: &Value, key: &str| one[key].as_str().unwrap().to_owned();
        lines
            .map(|one| (text(one, "key"), text(one, "text")))
            .collect()
    }
}

#[sqlx::test(migrations = false)]
async fn the_addresses_of_an_account(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let agent = program(&ada, BOTH).await;
    let key = ada.create("Durand", None).await.to_string();
    let account = Record::new(&agent, "accounts", &key);

    let told = account.describe("add_address").await;
    assert_eq!(told["label"], "Ajouter une adresse");
    let told = parameters(&told);
    assert_eq!(told["country*"], "FR");
    assert_eq!(told["line1*"], Value::Null);
    assert!(told["kind*"].is_string());
    let (status, error) = account
        .refused("add_address", json!({ "country": "ZZ" }))
        .await;
    assert_eq!(status, 422);
    let mut wrong = errors(&error);
    wrong.sort();
    let expected = [
        "city: required",
        "country: unknown_country",
        "line1: required",
    ];
    assert_eq!(wrong, expected);

    let address = json!({ "line1": "1 rue de la Paix", "postal_code": "75002", "city": "Paris" });
    let done = account.act("add_address", address).await;
    assert_eq!(done, json!({ "view": "accounts", "key": key }));
    let mut all = account.actions().await;
    all.retain(|one| one.ends_with("_address"));
    assert_eq!(all, ["add_address", "edit_address", "remove_address"]);

    // Only what is told changes.
    let lines = account.lines("edit_address").await;
    assert_eq!(lines[0].1, "1 rue de la Paix, Paris");
    let (_, error) = account
        .refused("edit_address", json!({ "city": "Lyon" }))
        .await;
    assert_eq!(errors(&error), ["line: required"]);
    let change = json!({ "line": lines[0].0, "city": "Lyon", "postal_code": null });
    account.act("edit_address", change).await;
    let change = json!({ "line": lines[0].0, "city": "", "kind": "castle" });
    let (_, error) = account.refused("edit_address", change).await;
    assert_eq!(errors(&error), ["city: required", "kind: unknown_value"]);
    // It is described again about the same address, with what it has.
    assert_eq!(parameters(&error["action"])["line1*"], "1 rue de la Paix");
    let now = format!("/accounts/{key}");
    let now = ada.ok("GET", &now, Value::Null).await;
    assert_eq!(now["addresses"][0]["line1"], "1 rue de la Paix");
    assert_eq!(now["addresses"][0]["city"], "Lyon");
    assert_eq!(now["addresses"][0]["postal_code"], Value::Null);

    account
        .act("remove_address", json!({ "line": lines[0].0 }))
        .await;
    assert!(!account.actions().await.contains(&"edit_address".to_owned()));
    let history = format!("/accounts/{key}/history");
    let history = ada.ok("GET", &history, Value::Null).await;
    assert_eq!(history[0]["kind"], "account.address_removed");
    assert_eq!(history[0]["connection"], "Site web");
}

#[sqlx::test(migrations = false)]
async fn someone_and_how_to_reach_them(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let agent = program(&ada, BOTH).await;
    let account = ada.create("Durand", None).await.to_string();

    // All at once, as on the screen.
    let create = "/v1/views/contacts/actions/create";
    let told = agent.ok("GET", create, Value::Null).await;
    let names = parameters(&told);
    let names: Vec<_> = names.as_object().unwrap().keys().cloned().collect();
    for name in ["last_name*", "emails", "phones", "account_id", "job_title"] {
        assert!(names.contains(&name.to_owned()), "{name} in {names:?}");
    }
    let wrong = json!({ "last_name": "Martin", "emails": [{ "kind": "work" }],
        "phones": "06", "job_title": "DG" });
    let (_, answer) = agent.send("POST", create, json!({ "values": wrong })).await;
    let told = errors(&answer["error"]);
    assert_eq!(told, ["emails[0].value: required", "phones: list_expected"]);
    let kind = {
        let all = ada.ok("GET", "/contacts/email-types", Value::Null).await;
        all[0]["key"].clone()
    };
    let email = |value: &str| json!([{ "kind": kind, "value": value }]);
    let martin = |address: &str| {
        json!({ "values": { "last_name": "Martin", "emails": email(address),
            "account_id": account, "job_title": "DG" } })
    };
    let (_, answer) = agent.send("POST", create, martin("nope")).await;
    let told = errors(&answer["error"]);
    assert_eq!(told, ["emails[0].value: invalid_email"]);
    let done = agent.ok("POST", create, martin("zoe@example.com")).await;
    let key = done["key"].as_str().unwrap().to_owned();
    let now = async || {
        let path = format!("/contacts/{key}");
        ada.ok("GET", &path, Value::Null).await
    };
    let martin = now().await;
    assert_eq!(martin["emails"][0]["value"], "zoe@example.com");
    assert_eq!(martin["accounts"][0]["name"], "Durand");
    assert_eq!(martin["accounts"][0]["job_title"], "DG");

    let contact = Record::new(&agent, "contacts", &key);
    let expected = [
        "edit",
        "add_email",
        "edit_email",
        "remove_email",
        "add_phone",
        "add_account",
        "edit_account",
        "remove_account",
    ];
    assert_eq!(contact.actions().await, expected);
    let same = json!({ "value": "ZOE@example.com" });
    let (status, error) = contact.refused("add_email", same).await;
    assert_eq!(
        (status, errors(&error)),
        (422, vec!["value: already_there".to_owned()])
    );
    contact
        .act("add_phone", json!({ "value": "01 02 03 04 05" }))
        .await;
    let lines = contact.lines("edit_phone").await;
    assert_eq!(lines[0].1, "01 02 03 04 05");
    let change = json!({ "line": lines[0].0, "value": "06 07 08 09 10" });
    contact.act("edit_phone", change).await;
    assert_eq!(now().await["phones"][0]["value"], "06 07 08 09 10");
    let lines = contact.lines("remove_email").await;
    contact
        .act("remove_email", json!({ "line": lines[0].0 }))
        .await;
    assert_eq!(now().await["emails"], json!([]));
}

#[sqlx::test(migrations = false)]
async fn the_people_of_an_account(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let fields = schema_of(&ada, "contacts.links").await;
    let level = field("level", "Niveau", "number");
    ada.ok("POST", &fields, level).await;
    let agent = program(&ada, BOTH).await;
    let key = ada.create("Durand", None).await.to_string();
    let account = Record::new(&agent, "accounts", &key);

    // Someone new: the agent goes on with them.
    let told = account.describe("add_contact").await;
    assert_eq!(told["label"], "Ajouter un contact");
    let (_, error) = account
        .refused("add_contact", json!({ "link.level": "high" }))
        .await;
    let expected = ["last_name: required", "link.level: number_expected"];
    assert_eq!(errors(&error), expected);
    let zoe = json!({ "first_name": "Zoé", "last_name": "Martin", "job_title": "DG",
        "link.level": 2 });
    let zoe = account.act("add_contact", zoe).await;
    assert_eq!(zoe["view"], "contacts");
    let contact = format!("/contacts/{}", zoe["key"].as_str().unwrap());
    let link = async || ada.ok("GET", &contact, Value::Null).await["accounts"].clone();
    let expected = json!([{ "account_id": key, "name": "Durand", "job_title": "DG",
        "extended": { "level": 2 } }]);
    assert_eq!(link().await, expected);

    // Then the link, from the account.
    let change = json!({ "contact_id": zoe["key"], "link.level": 3 });
    let done = account.act("edit_contact", change).await;
    assert_eq!(done, json!({ "view": "accounts", "key": key }));
    assert_eq!(link().await[0]["extended"]["level"], 3);
    assert_eq!(link().await[0]["job_title"], "DG");
    // Someone who is known already, once.
    let again = json!({ "contact_id": zoe["key"] });
    let (_, error) = account.refused("add_contact", again.clone()).await;
    assert_eq!(errors(&error), ["contact_id: already_linked"]);
    account.act("remove_contact", again.clone()).await;
    assert_eq!(link().await, json!([]));
    let all = account.actions().await;
    assert!(!all.contains(&"remove_contact".to_owned()), "{all:?}");
    let done = account.act("add_contact", again).await;
    assert_eq!(done, zoe);
    assert_eq!(link().await[0]["job_title"], Value::Null);

    // The same from the contact.
    let other = ada.create("Dupont", None).await.to_string();
    let record = Record::new(&agent, "contacts", zoe["key"].as_str().unwrap());
    let input = json!({ "account_id": other, "job_title": "Conseil" });
    assert_eq!(record.act("add_account", input).await, zoe);
    let nobody = json!({ "account_id": "00000000-0000-0000-0000-000000000000" });
    for action in ["add_account", "edit_account", "remove_account"] {
        let (_, error) = record.refused(action, nobody.clone()).await;
        let told = errors(&error).join(" ");
        assert!(told.starts_with("account_id: unknown_"), "{action}: {told}");
    }
    record
        .act("remove_account", json!({ "account_id": other }))
        .await;
    assert_eq!(link().await.as_array().unwrap().len(), 1);
}

#[sqlx::test(migrations = false)]
async fn the_rows_need_the_rights_of_the_screen(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let (bob, _) = bob(&ada, &["accounts.write", "api.create_key"]).await;
    let agent = program(&bob, &["accounts.write"]).await;
    let key = ada.create("Durand", None).await.to_string();
    let account = Record::new(&agent, "accounts", &key);
    // Who does not see the people does not see that some can be added.
    let all = account.actions().await;
    assert!(all.contains(&"add_address".to_owned()), "{all:?}");
    assert!(!all.contains(&"add_contact".to_owned()), "{all:?}");
    let (status, _) = account.refused("add_contact", json!({})).await;
    assert_eq!(status, 404);
    let screen = format!("/views/account/records/{key}/actions");
    let told = bob.ok("GET", &screen, Value::Null).await;
    assert!(!told.to_string().contains("add_contact"));
}

#[sqlx::test(migrations = false)]
async fn a_preset_fills_a_row(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let all = ada.ok("GET", "/profiles", Value::Null).await;
    let all = all.as_array().unwrap();
    let paris = preset("accounts.addresses", "Paris", json!({ "city": "Paris" }));
    let paris = make(&ada, paris).await;
    for one in all {
        give(&ada, one, &[(&paris, true)]).await;
    }
    let agent = program(&ada, BOTH).await;
    let key = ada.create("Durand", None).await.to_string();
    let account = Record::new(&agent, "accounts", &key);
    let told = account.describe("add_address").await;
    assert_eq!(parameters(&told)["city*"], "Paris");
    account
        .act("add_address", json!({ "line1": "1 rue de la Paix" }))
        .await;
    let lines = account.lines("edit_address").await;
    assert_eq!(lines[0].1, "1 rue de la Paix, Paris");
}

#[sqlx::test(migrations = false)]
async fn the_rows_of_a_linked_table(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    both(&recette).await;
    close(&recette).await;
    let agent = program(&recette, BOTH).await;
    let key = recette.create("Durand", None).await.to_string();
    let account = Record::new(&agent, "accounts", &key);
    let action = |doing: &str| format!("{doing}_{CONTRACTS}");

    let told = account.describe(&action("add")).await;
    assert_eq!(told["label"], "Ajouter une ligne à « Contrats »");
    let row = json!({ "extended.number": "C-1" });
    let done = account.act(&action("add"), row).await;
    assert_eq!(done, json!({ "view": "accounts", "key": key }));
    let lines = account.lines(&action("edit")).await;
    assert_eq!(lines[0].1, "C-1");
    let change = json!({ "line": lines[0].0, "extended.number": "C-2" });
    account.act(&action("edit"), change).await;
    let rows = format!("/linked/{CONTRACTS}/{key}");
    let now = recette.ok("GET", &rows, Value::Null).await;
    assert_eq!(now[0]["extended"]["number"], "C-2");
    assert_eq!(id(&now[0]), lines[0].0);
    account
        .act(&action("remove"), json!({ "line": lines[0].0 }))
        .await;
    assert_eq!(recette.ok("GET", &rows, Value::Null).await, json!([]));
    assert_eq!(read(&agent, "/accounts/records").await["total"], 1);
}

#[sqlx::test(migrations = false)]
async fn nothing_is_left_to_do_with_someone_anonymised(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let create = "/v1/views/contacts/actions/create";
    let zoe = json!({ "values": { "last_name": "Martin" } });
    // Only an administrator does it, and so only for one.
    let agent = program(&ada, BOTH).await;
    let key = agent.ok("POST", create, zoe).await["key"].clone();
    let key = key.as_str().unwrap();
    let contact = Record::new(&agent, "contacts", key);
    assert!(!contact.actions().await.contains(&"anonymise".to_owned()));

    let agent = program(&ada, &["contacts.write", "admin"]).await;
    let contact = Record::new(&agent, "contacts", key);
    let told = contact.describe("anonymise").await;
    assert_eq!(told["parameters"], json!([]));
    let sure = told["confirmation"].as_str().unwrap();
    assert!(sure.ends_with("C'est définitif."), "{sure}");
    contact.act("anonymise", json!({})).await;
    let path = format!("/contacts/{key}");
    let now = ada.ok("GET", &path, Value::Null).await;
    assert_eq!(now["last_name"], "Personne anonymisée");
    assert_eq!(contact.actions().await, Vec::<String>::new());
    assert_eq!(contact.refused("anonymise", json!({})).await.0, 404);
    // It is done again after a backup is put back.
    let kept = "SELECT count(*) FROM system.anonymised WHERE record_id = $1::uuid";
    let kept: i64 = sqlx::query_scalar(kept)
        .bind(key)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(kept, 1);
}
