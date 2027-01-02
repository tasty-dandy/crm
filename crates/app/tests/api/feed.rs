//! The data for reports: what an administrator exposes, and what a program reads of it.

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::api_keys::{key_for_now, profile};
use crate::backups::{join_as, put};
use crate::batches::open;
use crate::common::{Client, app, db, inside};
use crate::linked_tables::both;
use crate::modules::{refusal, why};
use crate::objects::{DEAL, DEALS, close, field, id, ready, schema_of};
use crate::users::tenant;

const EXPOSURE: &str = "/feed/exposure";
pub const DATA: &str = "/v1/data";
const READ: &str = "feed.read";

/// A key that reads the data for reports, with what else it may see.
pub async fn reader(client: &Client, name: &str, permissions: &[&str]) -> (Client, Value) {
    let all = profile(client, name, &[permissions, &[READ]].concat()).await;
    key_for_now(client, name, &all).await
}

/// Exposes these only: what is proposed, and these columns besides.
pub async fn expose(client: &Client, objects: &[(&str, &[&str])]) {
    let shown = client.ok("GET", EXPOSURE, Value::Null).await;
    let all = shown["objects"].as_array().unwrap();
    let inputs = objects.iter().map(|(name, more)| {
        let object = all.iter().find(|one| one["object"] == *name).unwrap();
        let columns = object["columns"].as_array().unwrap().iter();
        let keys = columns.filter(|one| !one["key"].is_null());
        let (included, excluded): (Vec<_>, Vec<_>) = keys.partition(|one| {
            one["included"] == true || more.contains(&one["key"].as_str().unwrap())
        });
        let named = |all: Vec<&Value>| all.iter().map(|one| one["key"].clone()).collect::<Value>();
        json!({ "object": name, "included": named(included), "excluded": named(excluded) })
    });
    let input = json!({ "objects": inputs.collect::<Vec<_>>() });
    client.ok("PUT", EXPOSURE, input).await;
}

/// Status, type of the content and text.
async fn raw(
    program: &Client,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
) -> (u16, String, String) {
    let mut request = Request::builder()
        .method(method)
        .uri(format!("/api{path}"))
        .header("host", "crm.example.com");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    if !headers.iter().any(|(name, _)| *name == "authorization") {
        request = request.header("authorization", format!("Bearer {}", program.token));
    }
    let request = request.body(Body::empty()).unwrap();
    let response = tower::ServiceExt::oneshot(program.app.clone(), request)
        .await
        .unwrap();
    let status = response.status().as_u16();
    let told = response.headers().get("www-authenticate");
    let kind = told.or(response.headers().get("content-type"));
    let kind = kind.map_or("", |kind| kind.to_str().unwrap()).to_owned();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, kind, String::from_utf8(bytes.to_vec()).unwrap())
}

async fn metadata(program: &Client) -> String {
    let (status, kind, text) = raw(program, "GET", &format!("{DATA}/$metadata"), &[]).await;
    assert_eq!((status, kind.as_str()), (200, "application/xml"), "{text}");
    text
}

/// For the address.
fn encoded(text: &str) -> String {
    text.replace('%', "%25")
        .replace(' ', "%20")
        .replace('+', "%2B")
        .replace('\'', "%27")
        .replace('é', "%C3%A9")
}

async fn asked(program: &Client, path: &str) -> (StatusCode, Value) {
    program.get(&format!("{DATA}/{}", encoded(path))).await
}

pub async fn rows(program: &Client, path: &str) -> Vec<Value> {
    let (status, page) = asked(program, path).await;
    assert_eq!(status, 200, "{path}: {page}");
    page["value"].as_array().unwrap().clone()
}

async fn names(program: &Client, path: &str) -> Vec<String> {
    let rows = rows(program, path).await;
    let names = rows
        .iter()
        .map(|row| row["name"].as_str().unwrap().to_owned());
    names.collect()
}

/// The names of the tables that it reads.
pub async fn tables(program: &Client) -> Vec<String> {
    let (status, all) = program.get(DATA).await;
    assert_eq!(status, 200, "{all}");
    let all = all["value"].as_array().unwrap().iter();
    all.map(|one| one["name"].as_str().unwrap().to_owned())
        .collect()
}

/// What tells a refusal, without what it is about.
fn refused((status, body): (StatusCode, Value)) -> (u16, String, String) {
    let text = |key: &str| body["error"][key].as_str().unwrap_or_default().to_owned();
    (status.as_u16(), text("code"), text("message"))
}

#[sqlx::test(migrations = false)]
async fn nothing_comes_out_before_it_is_chosen(pool: PgPool) {
    let db = db(&pool).await;
    let (_, ada) = tenant(&db, &app(&db), "Tenant", "ada@example.com").await;
    let account = ada.create("Café Élan", None).await;
    let contact = json!({ "contact": { "first_name": "Awa", "last_name": "Diallo" },
        "emails": [{ "kind": "work", "value": "awa@example.com" }],
        "account": { "account_id": account, "job_title": "Gérante" } });
    ada.ok("POST", "/contacts", contact).await;
    let (program, _) = reader(&ada, "Excel", &["accounts.read", "contacts.read"]).await;
    assert_eq!(tables(&program).await, Vec::<String>::new());
    let missing = refused(asked(&program, "nothing").await);
    let hidden = refused(asked(&program, "account").await);
    assert_eq!(hidden.2.replace("account", "nothing"), missing.2);

    expose(&ada, &[("account", &[]), ("contact", &[])]).await;
    let all = tables(&program).await;
    for name in ["account", "contact", "list__accounts__industries"] {
        assert!(all.iter().any(|one| one == name), "{name}: {all:?}");
    }
    assert!(!all.contains(&"people".to_owned()));
    assert_eq!(names(&program, "account").await, ["Café Élan"]);
    // Who it is stays here until someone says otherwise, in the same words as what is not
    // there at all.
    let contacts = rows(&program, "contact").await;
    assert!(contacts[0].get("last_name").is_none(), "{contacts:?}");
    let told = metadata(&program).await;
    assert!(!told.contains("last_name") && !told.contains("awa@example.com"));
    for path in [
        "contact?$select=last_name",
        "contact?$filter=last_name eq 'Diallo'",
        "contact?$orderby=last_name",
        "contact?$filter=contains(last_name,'D')",
        "account?$expand=contact__accounts($select=last_name)",
    ] {
        let hidden = refused(asked(&program, path).await);
        let missing = refused(asked(&program, &path.replace("last_name", "nothing")).await);
        assert_eq!(hidden.0, 400, "{path}: {hidden:?}");
        assert_eq!(hidden.2.replace("last_name", "nothing"), missing.2);
    }

    expose(
        &ada,
        &[("account", &[]), ("contact", &["contact.last_name"])],
    )
    .await;
    let contacts = rows(&program, "contact").await;
    assert_eq!(contacts[0]["last_name"], "Diallo");
    let told = metadata(&program).await;
    assert!(told.contains("Nom — Donnée personnelle (RGPD)"), "{told}");

    // From the contact to the account, through the table that links them.
    let links = rows(&program, "contact__accounts").await;
    assert_eq!(links[0]["account_id"], account, "{links:?}");
    let path = "contact?$expand=contact__accounts($expand=account_id__link($select=name))";
    let found = rows(&program, path).await;
    let link = &found[0]["contact__accounts"][0];
    assert_eq!(link["account_id__link"], json!({ "name": "Café Élan" }));
    for expected in [
        "<NavigationProperty Name=\"contact__accounts\" \
         Type=\"Collection(CRM.contact__accounts)\" Partner=\"contact_id__link\"/>",
        "<ReferentialConstraint Property=\"account_id\" ReferencedProperty=\"id\"/>",
    ] {
        assert!(told.contains(expected), "{told}");
    }
}

#[sqlx::test(migrations = false)]
async fn only_a_key_with_the_right_reads(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let (_, other) = tenant(&db, &app, "Other", "eve@example.com").await;
    expose(&ada, &[("account", &[])]).await;
    ada.create("Zinc", None).await;
    let (program, connection) = reader(&ada, "Excel", &["accounts.read"]).await;
    let (foreign, _) = reader(&other, "Excel", &["accounts.read"]).await;

    // The key as a password, whatever the name.
    let path = format!("{DATA}/account");
    let basic = |password: &str| format!("Basic {}", STANDARD.encode(format!("x:{password}")));
    let given = basic(&program.token);
    let (status, _, text) = raw(&program, "GET", &path, &[("authorization", &given)]).await;
    assert_eq!(status, 200, "{text}");
    // Only there.
    let views = raw(&program, "GET", "/v1/views", &[("authorization", &given)]).await;
    assert_eq!(views.0, 401);

    // Every key that does not work gets the same answer.
    let unknown = format!("crmkey_{}", "0".repeat(64));
    let refused_as = raw(
        &program,
        "GET",
        &path,
        &[("authorization", &basic(&unknown))],
    )
    .await;
    assert_eq!(refused_as.0, 401);
    assert!(refused_as.1.starts_with("Basic "), "{refused_as:?}");
    let header = raw(&program, "GET", &path, &[("authorization", "")]).await;
    assert_eq!(header, refused_as);
    let password = basic("a long enough password");
    let session = basic(&ada.token);
    for sent in [&password, &session] {
        assert_eq!(
            raw(&program, "GET", &path, &[("authorization", sent)]).await,
            refused_as
        );
    }
    let tenant = ada.tenant.clone().unwrap();
    let bearer = format!("Bearer {}", foreign.token);
    let elsewhere = [
        ("authorization", bearer.as_str()),
        ("x-tenant", tenant.as_str()),
    ];
    assert_eq!(raw(&program, "GET", &path, &elsewhere).await, refused_as);
    let in_address = format!("{path}?key={}", program.token);
    assert_ne!(raw(&program, "GET", &in_address, &[]).await.0, 200);

    // Without the right, and for a person.
    let only = profile(&ada, "Only", &["accounts.read"]).await;
    let (without, _) = crate::api_keys::key(&ada, "Site", &only).await;
    assert_eq!(refused(without.get(&path).await).0, 403);
    assert_eq!(refused(ada.get(&path).await).1, "KeyNeeded");

    // Nothing is written.
    for method in ["POST", "PUT", "PATCH", "DELETE"] {
        assert_eq!(raw(&program, method, &path, &[]).await.0, 405, "{method}");
    }

    let cut = format!("/connections/{}", id(&connection));
    ada.ok("DELETE", &cut, Value::Null).await;
    let (status, kind, text) = raw(&program, "GET", &path, &[]).await;
    assert_eq!((status, kind, text), refused_as);
}

#[sqlx::test(migrations = false)]
async fn such_a_key_lasts_a_year_at_most(pool: PgPool) {
    let db = db(&pool).await;
    let (_, ada) = tenant(&db, &app(&db), "Tenant", "ada@example.com").await;
    let reads = profile(&ada, "Reports", &["accounts.read", READ]).await;
    let plain = profile(&ada, "Site", &["accounts.read"]).await;
    let today = chrono::Utc::now().date_naive();
    let end = |days: i64| json!({ "last_day": today + chrono::Duration::days(days) });
    for (wanted, status) in [(json!("never"), 422), (end(400), 422), (end(360), 201)] {
        let asked = json!({ "name": "Excel", "access_profile_id": reads["id"], "end": wanted });
        let answer = ada.send("POST", "/connections", asked).await;
        assert_eq!(answer.0, status, "{answer:?}");
        if status == 422 {
            assert_eq!(why(&answer), refusal(422, "end", "reports_for_a_year"));
        }
    }

    // One that lasts for ever is told before its profile gets the right, and refused after.
    let (site, _) = crate::api_keys::key(&ada, "Site web", &plain).await;
    let all = ada.ok("GET", "/access-profiles", Value::Null).await;
    let all = all["profiles"]
        .as_array()
        .or(all.as_array())
        .unwrap()
        .clone();
    let shown = all.iter().find(|one| one["name"] == "Site").unwrap();
    assert_eq!(shown["too_long"], json!(["Site web"]), "{shown}");
    let more = crate::access_profiles::input("Site", &["accounts.read", READ]);
    ada.ok("PUT", &format!("/access-profiles/{}", id(&plain)), more)
        .await;
    assert_eq!(refused(site.get(DATA).await).1, "KeyLastsTooLong");
    assert_eq!(site.get("/v1/views").await.0, 200);
    let shown = ada.ok("GET", EXPOSURE, Value::Null).await;
    let readers = shown["readers"].as_array().unwrap().iter();
    let readers: Vec<_> = readers
        .map(|one| (one["name"].clone(), one["too_long"].clone()))
        .collect();
    assert_eq!(
        readers,
        [
            (json!("Excel"), json!(false)),
            (json!("Site web"), json!(true))
        ]
    );
}

#[sqlx::test(migrations = false)]
async fn it_only_reads_what_its_owner_sees(pool: PgPool) {
    let db = db(&pool).await;
    let (_, ada) = tenant(&db, &app(&db), "Tenant", "ada@example.com").await;
    let role = json!({ "name": "Sales", "scopes": { "accounts.read": "own" },
        "permissions": ["accounts.write", "contacts.read", "api.create_key", READ] });
    let role = ada.ok("POST", "/roles", role).await;
    let bob = join_as(&ada, "bob", &role["id"]).await;
    let zoe = join_as(&ada, "zoe", &role["id"]).await;
    for (client, name) in [(&bob, "De Bob"), (&zoe, "De Zoé")] {
        let me = client.ok("GET", "/auth/me", Value::Null).await["user"]["id"].clone();
        let account = json!({ "name": name, "status": "prospect", "assigned_user_id": me });
        client.ok("POST", "/accounts", account).await;
    }
    ada.create("D'Ada", None).await;
    expose(
        &ada,
        &[
            ("account", &[]),
            ("contact", &[]),
            ("user", &["people.name"]),
        ],
    )
    .await;
    let (of_bob, _) = reader(&bob, "Bob", &["accounts.read"]).await;
    let (of_zoe, _) = reader(&zoe, "Zoe", &["accounts.read"]).await;
    let (of_ada, _) = reader(&ada, "Ada", &["accounts.read"]).await;
    assert_eq!(names(&of_bob, "account").await, ["De Bob"]);
    assert_eq!(names(&of_zoe, "account").await, ["De Zoé"]);
    assert_eq!(names(&of_ada, "account").await.len(), 3);
    assert_eq!(asked(&of_bob, "account/$count").await.1, json!(1));
    let zoes = rows(&of_zoe, "account").await;
    let path = format!("account({})", id(&zoes[0]));
    assert_eq!(asked(&of_zoe, &path).await.1["name"], "De Zoé");
    assert_eq!(asked(&of_bob, &path).await.0, 404);

    // Its profile does not have the contacts: they do not exist.
    assert!(!tables(&of_bob).await.contains(&"contact".to_owned()));
    let hidden = refused(asked(&of_bob, "contact").await);
    let missing = refused(asked(&of_bob, "nothing").await);
    assert_eq!(
        (hidden.0, hidden.2.replace("contact", "nothing")),
        (missing.0, missing.2)
    );
    // The people in charge.
    let path = "account?$expand=assigned_user_id__link($select=name)";
    let found = rows(&of_bob, path).await;
    assert_eq!(
        found[0]["assigned_user_id__link"]["name"], "bob",
        "{found:?}"
    );
}

#[sqlx::test(migrations = false)]
async fn what_a_module_adds_is_there_at_once(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    both(&recette).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    let amount = recette
        .ok("POST", &fields, field("amount", "Montant", "number"))
        .await;
    let mut secret = field("mood", "Humeur", "text");
    secret["personal"] = json!(true);
    recette.ok("POST", &fields, secret).await;
    expose(&recette, &[(DEAL, &[])]).await;
    close(&recette).await;
    let deal = json!({ "name": "Toit", "assigned_user_id": null,
                       "extended": { "amount": 12345678901234.56_f64, "mood": "x" } });
    let deal = recette.ok("POST", DEALS, deal).await;
    let lines = format!("/linked/m_sales.deal__lines/{}", id(&deal));
    let line = json!({ "extended": { "product": "Tuile", "quantity": 3, "tags": ["a", "b"] } });
    let (status, answer) = recette.send("POST", &lines, line).await;
    assert!(status.is_success(), "{answer}");

    let (program, _) = reader(&recette, "Excel", &["m_sales:deal.read"]).await;
    let all = tables(&program).await;
    assert!(all.contains(&"m_sales__deal".to_owned()), "{all:?}");
    let deals = rows(&program, "m_sales__deal").await;
    assert_eq!(deals[0]["amount"].to_string(), "12345678901234.56");
    assert!(deals[0].get("mood").is_none());
    let lines = rows(&program, "m_sales__deal__lines").await;
    assert_eq!(
        (&lines[0]["product"], &lines[0]["record_id"]),
        (&json!("Tuile"), &deal["id"])
    );
    let tags = rows(&program, "m_sales__deal__lines__tags__values").await;
    let tags: Vec<_> = tags
        .iter()
        .map(|one| (&one["parent_id"], &one["value"]))
        .collect();
    assert_eq!(
        tags,
        [
            (&lines[0]["id"], &json!("a")),
            (&lines[0]["id"], &json!("b"))
        ]
    );
    // A value is always that of a line: the programs are told so.
    let always = "<NavigationProperty Name=\"parent_id__link\" \
                  Type=\"CRM.m_sales__deal__lines\" Nullable=\"false\"";
    assert!(metadata(&program).await.contains(always));
    let path = "m_sales__deal?$expand=m_sales__deal__lines($expand=\
                m_sales__deal__lines__tags__values($select=value))";
    let found = rows(&program, path).await;
    let line = &found[0]["m_sales__deal__lines"][0];
    assert_eq!(
        line["m_sales__deal__lines__tags__values"],
        json!([{ "value": "a" }, { "value": "b" }])
    );

    // The choice is a setting: it goes to the production with the others.
    let claire = &norelia.client;
    put(claire, &copy, 2).await;
    let (of_claire, _) = reader(claire, "Excel", &["m_sales:deal.read"]).await;
    assert_eq!(rows(&of_claire, "m_sales__deal").await, Vec::<Value>::new());
    assert_eq!(
        of_claire.get(DATA).await.1["value"],
        program.get(DATA).await.1["value"]
    );
    // A key is for where it was made.
    assert_eq!(program.get(DATA).await.0, 200);

    // A new field comes by itself, unless it tells who someone is.
    open(&recette).await;
    recette
        .ok("POST", &fields, field("stage", "Étape", "text"))
        .await;
    let mut told = field("nickname", "Surnom", "text");
    told["personal"] = json!(true);
    recette.ok("POST", &fields, told).await;
    let now = rows(&program, "m_sales__deal").await;
    assert_eq!(now[0].get("stage"), Some(&Value::Null));
    assert!(now[0].get("nickname").is_none());
    let shown = recette.ok("GET", EXPOSURE, Value::Null).await;
    let object = shown["objects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["object"] == DEAL);
    let columns = object.unwrap()["columns"].as_array().unwrap().iter();
    let new: Vec<_> = columns.filter(|one| one["is_new"] == true).collect();
    let new: Vec<_> = new
        .iter()
        .map(|one| (one["key"].as_str().unwrap(), one["included"] == true))
        .collect();
    assert_eq!(
        new,
        [
            ("m_sales__deal.stage", true),
            ("m_sales__deal.nickname", false)
        ]
    );

    // Another name for people changes nothing for the programs.
    let renamed = json!({ "labels": { "fr": "Valeur" }, "position": 1, "multiple": false, "required": false });
    let path = format!("{fields}/{}", id(&amount));
    recette.ok("PUT", &path, renamed).await;
    let told = metadata(&program).await;
    let expected = "<Property Name=\"amount\" Type=\"Edm.Decimal\" Scale=\"variable\">\
                    <Annotation Term=\"Core.Description\" String=\"Valeur\"/>";
    assert!(told.contains(expected), "{told}");
}

/// Some programs read what is linked to a row at an address of its own, one row at a time.
#[sqlx::test(migrations = false)]
async fn what_is_linked_to_a_row_has_an_address(pool: PgPool) {
    let db = db(&pool).await;
    let (_, ada) = tenant(&db, &app(&db), "Tenant", "ada@example.com").await;
    let role = json!({ "name": "Sales", "scopes": { "accounts.read": "own" },
        "permissions": ["accounts.write", "api.create_key", READ] });
    let role = ada.ok("POST", "/roles", role).await;
    let bob = join_as(&ada, "bob", &role["id"]).await;
    let me = bob.ok("GET", "/auth/me", Value::Null).await["user"]["id"].clone();
    let group = ada.create("Groupe", None).await;
    for name in ["Un", "Deux", "Trois"] {
        ada.create(name, Some(&group)).await;
    }
    let his = json!({ "name": "De Bob", "status": "prospect", "assigned_user_id": me,
                      "parent_id": group });
    let his = ada.ok("POST", "/accounts", his).await;
    expose(&ada, &[("account", &[])]).await;
    let (program, _) = reader(&ada, "Excel", &["accounts.read"]).await;
    let (of_bob, _) = reader(&bob, "Bob", &["accounts.read"]).await;

    let below = format!("account({group})/account__parent_id");
    let found = names(
        &program,
        &format!("{below}?$orderby=name&$filter=name ne 'Un'"),
    )
    .await;
    assert_eq!(found, ["De Bob", "Deux", "Trois"]);
    assert_eq!(
        asked(&program, &format!("{below}/$count")).await.1,
        json!(4)
    );
    // By pages, as a whole table.
    let wanted = [("prefer", "odata.maxpagesize=3")];
    let path = format!("{DATA}/{below}?$select=name&$count=true");
    let (_, _, text) = raw(&program, "GET", &path, &wanted).await;
    let page: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(page["@odata.count"], 4);
    assert_eq!(
        page["@odata.context"],
        "http://crm.example.com/api/v1/data/$metadata#account"
    );
    let next = page["@odata.nextLink"].as_str().unwrap();
    let next = next.strip_prefix("http://crm.example.com/api").unwrap();
    assert!(next.starts_with(&format!("{DATA}/{below}?")), "{next}");
    let (status, rest) = program.get(next).await;
    assert_eq!(
        (status.as_u16(), rest["value"].as_array().unwrap().len()),
        (200, 1)
    );

    // The other way there is one, or nothing at all.
    let above = format!("account({})/parent_id__link", id(&his));
    let (_, found) = asked(&program, &format!("{above}?$select=name")).await;
    assert_eq!(found["name"], "Groupe");
    assert!(
        found["@odata.context"]
            .as_str()
            .unwrap()
            .ends_with("#account/$entity")
    );
    let none = format!("{DATA}/account({group})/parent_id__link");
    let (status, _, text) = raw(&program, "GET", &none, &[]).await;
    assert_eq!((status, text.as_str()), (204, ""));

    // Bob only sees his own, from either side.
    let hidden = format!("{DATA}/{above}");
    assert_eq!(raw(&of_bob, "GET", &hidden, &[]).await.0, 204);
    assert_eq!(asked(&of_bob, &below).await.0, 404);
    // Nor what does not exist.
    for path in [
        format!("account({group})/nothing"),
        format!("account({group})/name"),
        format!("account({})/account__parent_id", uuid::Uuid::nil()),
    ] {
        assert_eq!(asked(&program, &path).await.0, 404, "{path}");
    }
    let count = format!("{above}/$count");
    assert_eq!(asked(&program, &count).await.0, 400);
    assert_eq!(asked(&program, &format!("{below}/x")).await.0, 501);
}

/// Puts accounts straight in the database.
async fn many(pool: &PgPool, how_many: i32) {
    let inner = inside(pool, "Tenant").await;
    let mut tx = inner.begin().await.unwrap();
    // Without the history and the events that so many would make: nothing here reads them.
    for quiet in ["DISABLE", "ENABLE"] {
        if quiet == "ENABLE" {
            let added = "INSERT INTO accounts.accounts (id, name, status)
                         SELECT gen_random_uuid(), 'Compte ' || (n % 1000), 'prospect'
                         FROM generate_series(1, $1) n";
            let added = sqlx::query(added).bind(how_many);
            added.execute(&mut *tx).await.unwrap();
        }
        let triggers = format!("ALTER TABLE accounts.accounts {quiet} TRIGGER USER");
        let triggers = sqlx::query(sqlx::AssertSqlSafe(triggers));
        triggers.execute(&mut *tx).await.unwrap();
    }
    tx.commit().await.unwrap();
}

/// Follows the pages to the end: the identifiers, and how many calls it took.
async fn all_pages(program: &Client, path: &str) -> (Vec<String>, usize) {
    let (mut found, mut calls) = (Vec::new(), 0);
    let mut next = Some(format!("{DATA}/{}", encoded(path)));
    while let Some(path) = next.take() {
        let (status, page) = program.get(&path).await;
        assert_eq!(status, 200, "{page}");
        let rows = page["value"].as_array().unwrap().iter();
        found.extend(rows.map(|row| id(row).to_owned()));
        calls += 1;
        let link = page["@odata.nextLink"].as_str();
        next = link.map(|link| link.split_once("/api").unwrap().1.to_owned());
    }
    (found, calls)
}

#[sqlx::test(migrations = false)]
async fn a_hundred_thousand_rows_come_once_each(pool: PgPool) {
    let db = db(&pool).await;
    let (_, ada) = tenant(&db, &app(&db), "Tenant", "ada@example.com").await;
    expose(&ada, &[("account", &[])]).await;
    many(&pool, 100_000).await;
    let (program, _) = reader(&ada, "Excel", &["accounts.read"]).await;
    // Most have the name of a hundred others: the order still has to be a whole one.
    for path in [
        "account?$select=id",
        "account?$select=id&$orderby=name desc",
    ] {
        let (found, calls) = all_pages(&program, path).await;
        let apart: std::collections::HashSet<_> = found.iter().collect();
        assert_eq!((found.len(), apart.len()), (100_000, 100_000), "{path}");
        // Far from the 120 calls that a key has in a minute.
        assert!(calls <= 21, "{path}: {calls}");
    }
}

#[sqlx::test(migrations = false)]
async fn a_question_gets_what_it_asks(pool: PgPool) {
    let db = db(&pool).await;
    let (_, ada) = tenant(&db, &app(&db), "Tenant", "ada@example.com").await;
    expose(&ada, &[("account", &[])]).await;
    let long = "é".repeat(200);
    for name in ["Zinc", "L'Écluse", "acier", long.as_str()] {
        ada.create(name, None).await;
    }
    let first = ada.create("Groupe", None).await;
    ada.create("Filiale", Some(&first)).await;
    let (program, _) = reader(&ada, "Excel", &["accounts.read"]).await;
    let about = async |query: &str| names(&program, &format!("account?{query}")).await;
    assert_eq!(about("$filter=name eq 'L''Écluse'").await, ["L'Écluse"]);
    assert_eq!(about("$filter=contains(name,'É')").await, ["L'Écluse"]);
    assert_eq!(about("$filter=length(name) eq 200").await, [long.as_str()]);
    assert_eq!(
        about(&format!("$filter=parent_id eq {first}")).await,
        ["Filiale"]
    );
    assert_eq!(about("$filter=parent_id ne null").await, ["Filiale"]);
    assert_eq!(
        about("$filter=name in ('Zinc','Groupe')&$orderby=name desc").await,
        ["Zinc", "Groupe"]
    );
    assert_eq!(
        about("$filter=updated_at gt 2100-01-01T00:00:00Z").await,
        Vec::<String>::new()
    );
    assert_eq!(
        about("$filter=updated_at ge 2020-01-01T00:00:00+02:00")
            .await
            .len(),
        6
    );
    assert_eq!(
        about("$orderby=parent_id desc,name&$top=1").await,
        ["Filiale"]
    );
    let (_, page) = asked(&program, "account?$count=true&$top=2&$skip=1&$select=name").await;
    assert_eq!(
        (
            &page["@odata.count"],
            page["value"].as_array().unwrap().len()
        ),
        (&json!(6), 2)
    );
    assert_eq!(page["value"][0].as_object().unwrap().len(), 1);
    assert!(page.get("@odata.nextLink").is_none());
    assert_eq!(page["@odata.context"], "/api/v1/data/$metadata#account");

    // An archived record stays, with its date.
    ada.ok("POST", &format!("/accounts/{first}/archive"), Value::Null)
        .await;
    let found = rows(&program, "account?$filter=archived_at ne null").await;
    assert_eq!(found[0]["name"], "Groupe");

    // Pages of the size that it prefers, and numbers as it prefers them.
    let wanted = [
        ("prefer", "odata.maxpagesize=4"),
        ("accept", "application/json;IEEE754Compatible=true"),
    ];
    let (status, kind, text) = raw(&program, "GET", "/v1/data/account?$count=true", &wanted).await;
    let page: Value = serde_json::from_str(&text).unwrap();
    assert_eq!((status, page["value"].as_array().unwrap().len()), (200, 4));
    assert_eq!(page["@odata.count"], "6");
    assert!(kind.contains("IEEE754Compatible=true"));
    let next = page["@odata.nextLink"].as_str().unwrap();
    assert!(
        next.starts_with("http://crm.example.com/api/v1/data/account?"),
        "{next}"
    );

    for (query, status) in [
        ("$filter=name eq", 400),
        ("$filter=name eq 5", 400),
        ("$filter=round(1) eq 1 and name lt 'é\u{0}'", 400),
        ("$orderby=nothing", 400),
        ("$top=-1", 400),
        ("$skiptoken=x", 400),
        ("$expand=nothing", 400),
        ("$apply=aggregate(size with sum as total)", 501),
        ("$search=zinc", 501),
    ] {
        let path = format!("/v1/data/account?{}", encoded(query).replace('\0', "%00"));
        assert_eq!(program.get(&path).await.0, status, "{query}");
    }
}

const VIEWS: &str = "/feed/views";

/// A guard on the accounts.
async fn guard(client: &Client, name: &str, field: &str, more: Value) -> Value {
    let mut condition = json!({ "type": "field", "field": field });
    let more = more.as_object().unwrap().clone();
    condition.as_object_mut().unwrap().extend(more);
    let asked = json!({ "object": "account", "labels": { "fr": name },
        "definition": { "matching": "all", "conditions": [condition] } });
    client.ok("POST", "/guards", asked).await
}

fn view(key: &str, guard: &Value, columns: &[&str]) -> Value {
    json!({ "key": key, "object": "account", "labels": { "fr": format!("Vue {key}") },
            "guard": guard, "columns": columns })
}

#[sqlx::test(migrations = false)]
async fn a_prepared_view_is_one_more_table(pool: PgPool) {
    let db = db(&pool).await;
    let (_, ada) = tenant(&db, &app(&db), "Tenant", "ada@example.com").await;
    let role = json!({ "name": "Sales", "scopes": { "accounts.read": "own" },
        "permissions": ["accounts.write", "api.create_key", READ] });
    let role = ada.ok("POST", "/roles", role).await;
    let bob = join_as(&ada, "bob", &role["id"]).await;
    let me = bob.ok("GET", "/auth/me", Value::Null).await["user"]["id"].clone();
    let group = ada.create("Groupe", None).await;
    for (name, status, of) in [
        ("Un", "customer", &me),
        ("Deux", "customer", &Value::Null),
        ("Trois", "prospect", &me),
    ] {
        let account = json!({ "name": name, "status": status, "parent_id": group,
                              "assigned_user_id": of });
        ada.ok("POST", "/accounts", account).await;
    }
    let customers = guard(
        &ada,
        "Clients",
        "status",
        json!({ "is": "is", "value": "customer" }),
    )
    .await;
    let key = &customers["key"];
    let columns = ["parent_id__name", "name", "assigned_user_id__name"];

    // Before it is published.
    let path = format!(
        "{VIEWS}/preview?object=account&guard={}&columns={}",
        key.as_str().unwrap(),
        columns.join(",")
    );
    let shown = ada.ok("GET", &path, Value::Null).await;
    assert_eq!((&shown["met"], &shown["total"]), (&json!(2), &json!(4)));
    let names: Vec<_> = shown["rows"].as_array().unwrap().iter().collect();
    assert_eq!(
        (&names[0]["name"], &names[0]["parent_id__name"]),
        (&json!("Un"), &json!("Groupe"))
    );
    assert_eq!(names[0]["assigned_user_id__name"], "bob");

    let all = ada.ok("GET", VIEWS, Value::Null).await;
    let account = all["objects"].as_array().unwrap().iter();
    let account = { account }
        .find(|one| one["object"] == "account")
        .unwrap()
        .clone();
    let who = account["columns"].as_array().unwrap().iter();
    let who = { who }
        .find(|one| one["key"] == "assigned_user_id__name")
        .unwrap()
        .clone();
    assert_eq!(
        (&account["exposed"], &who["personal"]),
        (&json!(false), &json!(true))
    );

    let (excel, _) = reader(&ada, "Excel", &["accounts.read"]).await;
    let (of_bob, _) = reader(&bob, "Bob", &["accounts.read"]).await;
    let (blind, _) = reader(&ada, "Blind", &["contacts.read"]).await;
    let made = ada
        .ok("POST", VIEWS, view("active_customers", key, &columns))
        .await;
    // Its type of record stays here.
    let read = tables(&excel).await;
    assert!(
        read.contains(&"active_customers".to_owned()) && !read.contains(&"account".to_owned()),
        "{read:?}"
    );
    let found = rows(&excel, "active_customers").await;
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].as_object().unwrap().len(), 4, "{found:?}");
    assert!(metadata(&excel).await.contains("parent_id__name"));
    let path = "active_customers?$filter=parent_id__name eq 'Groupe'&$orderby=name";
    assert_eq!(self::names(&excel, path).await, ["Deux", "Un"]);
    // Only what its owner sees, there and in the linked records.
    let found = rows(&of_bob, "active_customers").await;
    assert_eq!(found.len(), 1);
    assert_eq!(
        (&found[0]["name"], &found[0]["parent_id__name"]),
        (&json!("Un"), &Value::Null)
    );
    assert_eq!(asked(&blind, "active_customers").await.0, 404);
    assert_eq!(bob.send("GET", VIEWS, Value::Null).await.0, 403);

    // One that does not meet it any more, then one that is archived.
    let path = format!(
        "/accounts/{}",
        id(&rows(&excel, "active_customers").await[1])
    );
    let (_, mut deux) = ada.get(&path).await;
    if deux.get("account").is_some() {
        deux = deux["account"].clone();
    }
    assert_eq!(deux["name"], "Deux", "{deux}");
    ada.ok("POST", &format!("{path}/archive"), Value::Null)
        .await;
    assert_eq!(self::names(&excel, "active_customers").await, ["Un"]);

    // Its name for the programs never changes.
    let path = format!("{VIEWS}/{}", id(&made));
    let less = json!({ "labels": { "fr": "Clients" }, "guard": null, "columns": ["name"] });
    let saved = ada.ok("PUT", &path, less).await;
    assert_eq!(saved["key"], "active_customers");
    assert_eq!(rows(&excel, "active_customers").await.len(), 3);
    ada.ok("DELETE", &path, Value::Null).await;
    assert_eq!(asked(&excel, "active_customers").await.0, 404);
}

#[sqlx::test(migrations = false)]
async fn a_view_keeps_what_it_relies_on(pool: PgPool) {
    let db = db(&pool).await;
    let (_, ada) = tenant(&db, &app(&db), "Tenant", "ada@example.com").await;
    let none = Value::Null;
    for (key, reason) in [
        ("account", "view_key_taken"),
        ("people", "view_key_taken"),
        ("Clients", "view_key_format"),
        ("m_sales__deal", "view_key_format"),
        ("1st", "view_key_format"),
        ("", "required"),
    ] {
        let answer = ada.send("POST", VIEWS, view(key, &none, &["name"])).await;
        let status = answer.0.as_u16();
        assert_eq!(why(&answer), refusal(status, "key", reason), "{key}");
    }
    let mine = guard(&ada, "À moi", "assigned_user_id", json!({ "is": "me" })).await;
    let about_me = view("mine", &mine["key"], &["name"]);
    let answer = ada.send("POST", VIEWS, about_me).await;
    assert_eq!(why(&answer), refusal(422, "guard", "view_guard_about_me"));
    let answer = ada.send("POST", VIEWS, view("a", &none, &["id"])).await;
    assert_eq!(
        why(&answer),
        refusal(422, "columns", "unknown_exposed_column")
    );
    let answer = ada.send("POST", VIEWS, view("a", &none, &[])).await;
    assert_eq!(why(&answer), refusal(422, "columns", "required"));

    let fields = schema_of(&ada, "accounts").await;
    let size = ada
        .ok("POST", &fields, field("crew", "Équipage", "number"))
        .await;
    let big = guard(
        &ada,
        "Gros",
        "extended.crew",
        json!({ "is": "above", "value": 10 }),
    )
    .await;
    ada.ok("POST", VIEWS, view("big", &big["key"], &["name"]))
        .await;
    let linked = view("all_of_them", &none, &["parent_id__crew"]);
    ada.ok("POST", VIEWS, linked).await;
    let answer = ada.send("POST", VIEWS, view("big", &none, &["name"])).await;
    assert_eq!(why(&answer), refusal(409, "key", "view_key_taken"));

    let guard = format!("/guards/{}", id(&big));
    let (status, told) = ada.send("DELETE", &guard, Value::Null).await;
    assert_eq!(status, 409, "{told}");
    assert!(told.to_string().contains("Vue big"), "{told}");
    let path = format!("{fields}/{}", id(&size));
    let (status, told) = ada.send("DELETE", &path, Value::Null).await;
    assert_eq!(status, 409, "{told}");
    assert!(told.to_string().contains("Vue all_of_them"), "{told}");

    // A guard that is changed afterwards: nothing comes out rather than too much.
    let (excel, _) = reader(&ada, "Excel", &["accounts.read"]).await;
    assert!(tables(&excel).await.contains(&"big".to_owned()));
    let changed = json!({ "labels": { "fr": "Gros" }, "definition": { "matching": "all",
        "conditions": [{ "type": "field", "field": "assigned_user_id", "is": "me" }] } });
    ada.ok("PUT", &guard, changed).await;
    assert!(!tables(&excel).await.contains(&"big".to_owned()));
    let all = ada.ok("GET", VIEWS, Value::Null).await;
    assert_eq!(all["views"][0]["broken"], true, "{all}");
}

#[sqlx::test(migrations = false)]
async fn what_is_exposed_is_told_in_the_history(pool: PgPool) {
    let db = db(&pool).await;
    let (_, ada) = tenant(&db, &app(&db), "Tenant", "ada@example.com").await;
    let role = json!({ "name": "Sales", "permissions": ["contacts.read", "contacts.write"] });
    let role = ada.ok("POST", "/roles", role).await;
    let bob = join_as(&ada, "bob", &role["id"]).await;
    assert_eq!(bob.send("GET", EXPOSURE, Value::Null).await.0, 403);
    let input = json!({ "objects": [] });
    assert_eq!(bob.send("PUT", EXPOSURE, input).await.0, 403);

    let copies = "/feed/copies/contact";
    reader(&ada, "Excel", &["contacts.read"]).await;
    expose(&ada, &[("contact", &[])]).await;
    assert_eq!(bob.ok("GET", copies, Value::Null).await, json!([]));
    expose(&ada, &[("contact", &["contact.last_name"])]).await;
    assert_eq!(bob.ok("GET", copies, Value::Null).await, json!(["Excel"]));
    expose(&ada, &[]).await;
    assert_eq!(bob.ok("GET", copies, Value::Null).await, json!([]));
    let told: Vec<String> = sqlx::query_scalar(
        "SELECT kind FROM kernel.events WHERE kind LIKE 'data_exposure.%' ORDER BY id",
    )
    .fetch_all(&inside(&pool, "Tenant").await)
    .await
    .unwrap();
    assert_eq!(
        told,
        [
            "data_exposure.created",
            "data_exposure.updated",
            "data_exposure.deleted"
        ]
    );
}
