//! The search of the whole CRM: which fields it looks in, and what each person finds.

use crm_kernel::events::Dispatcher;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join_as;
use crate::batches::{BATCH, lines, open};
use crate::common::{Client, app, db, db_of, inside, registry};
use crate::copies::reason;
use crate::guards::percent;
use crate::merging::merge;
use crate::modules::hugo;
use crate::objects::{close, field, id, ready, schema_of};
use crate::removal::get;
use crate::users::tenant;

const SEARCHABLE: &str = "/schemas/searchable";
const NAME: &str = "accounts.accounts/name";
const LAST_NAME: &str = "contacts.contacts/last_name";
const EMAIL: &str = "contacts.emails/value";
const PHONE: &str = "contacts.phones/value";
const IBAN: &str = "FR7630006000011234567890189";

fn say(searchable: bool) -> Value {
    json!({ "searchable": searchable })
}

async fn check(client: &Client, fields: &[&str]) {
    for field in fields {
        let path = format!("{SEARCHABLE}/{field}");
        assert_eq!(client.ok("PUT", &path, say(true)).await["searchable"], true);
    }
}

struct Company {
    ada: Client,
    work: Dispatcher,
    within: PgPool,
}

impl Company {
    async fn ready(pool: &PgPool) -> Self {
        let registry = registry();
        let db = db_of(pool, &registry).await;
        let (_, ada) = tenant(&db, &app(&db), "Tenant", "ada@example.com").await;
        Self {
            ada,
            work: registry.dispatcher(db),
            within: inside(pool, "Tenant").await,
        }
    }

    /// Everything that was chosen is indexed.
    async fn settle(&self) {
        self.work.run_pending().await.unwrap();
    }

    /// How many values are kept to be found.
    async fn kept(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM search.entries")
            .fetch_one(&self.within)
            .await
            .unwrap()
    }
}

async fn find(client: &Client, text: &str) -> Value {
    get(client, &format!("/search?text={}", percent(text))).await
}

/// Names of the records that are found, in order.
async fn names(client: &Client, text: &str) -> Vec<String> {
    let found = find(client, text).await;
    let results = found["results"].as_array().unwrap().iter();
    let names: Vec<_> = results
        .map(|one| one["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(found["total"], names.len(), "{found}");
    names
}

/// Where the first one was found.
async fn spot(client: &Client, text: &str) -> String {
    let found = find(client, text).await;
    let spots = found["results"][0]["spots"].as_array().unwrap().iter();
    let spots = spots.map(|one| {
        let text = |key: &str| one[key].as_str().unwrap();
        format!("{}: {}", text("label"), text("text"))
    });
    spots.collect::<Vec<_>>().join(" | ")
}

async fn contact(client: &Client, first: &str, last: &str, email: &str, phone: &str) -> String {
    let body = json!({ "contact": { "first_name": first, "last_name": last },
        "emails": [{ "kind": "work", "value": email }],
        "phones": [{ "kind": "mobile", "value": phone }] });
    id(&client.ok("POST", "/contacts", body).await).to_owned()
}

fn account(name: &str) -> Value {
    json!({ "name": name, "status": "customer" })
}

async fn rename(client: &Client, one: &str, account: Value) {
    let path = format!("/accounts/{one}");
    let version = get(client, &path).await["version"].clone();
    let body = json!({ "version": version, "account": account });
    client.ok("PUT", &path, body).await;
}

#[sqlx::test(migrations = false)]
async fn nothing_is_searched_until_someone_says_so(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let ada = &company.ada;
    ada.create("Morel SA", None).await;
    let shown = get(ada, SEARCHABLE).await;
    let tables = shown["supplied"].as_object().unwrap();
    let fields = tables
        .values()
        .flat_map(|table| table.as_object().unwrap().values());
    assert!(fields.clone().count() > 10);
    assert!(fields.clone().all(|field| field["searchable"] == false));
    assert_eq!(shown["added"], json!([]));
    // A box that means nothing is not there: yes or no, and who it belongs to.
    let emails = tables["contacts.emails"].as_object().unwrap();
    assert!(emails.contains_key("value") && !emails.contains_key("contact_id"));
    let found = find(ada, "morel").await;
    assert_eq!(
        (&found["is_set"], &found["total"]),
        (&json!(false), &json!(0))
    );
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM search.names")
        .fetch_one(&company.within)
        .await
        .unwrap();
    assert_eq!(kept, 0);

    // What is there already is found too, once it was read. Until then, it is told.
    check(ada, &[NAME]).await;
    let found = find(ada, "morel").await;
    assert_eq!(
        (&found["is_set"], &found["complete"]),
        (&json!(true), &json!(false))
    );
    // What is added meanwhile is there at once.
    ada.create("Morel et fils", None).await;
    assert_eq!(names(ada, "morel").await, ["Morel et fils"]);
    company.settle().await;
    assert_eq!(find(ada, "morel").await["complete"], true);
    assert_eq!(names(ada, "morel").await, ["Morel et fils", "Morel SA"]);

    // And no longer once the box is unticked.
    let path = format!("{SEARCHABLE}/{NAME}");
    ada.ok("PUT", &path, say(false)).await;
    assert_eq!(find(ada, "morel").await["is_set"], false);
    company.settle().await;
    assert_eq!(company.kept().await, 0);
    for nowhere in [
        "accounts.accounts/nothing",
        "contacts.emails/contact_id",
        "a/b",
    ] {
        let path = format!("{SEARCHABLE}/{nowhere}");
        assert_eq!(ada.status("PUT", &path, say(true)).await, 404);
    }
    let events = get(ada, "/events?object=searchable_field").await;
    let events = events.as_array().unwrap().iter();
    let events: Vec<_> = events.map(|event| event["event"].clone()).collect();
    assert_eq!(
        events,
        ["searchable_field.unmarked", "searchable_field.marked"]
    );
}

#[sqlx::test(migrations = false)]
async fn a_record_is_found_by_all_its_words(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let ada = &company.ada;
    check(ada, &[NAME, LAST_NAME, EMAIL, PHONE]).await;
    company.settle().await;
    ada.create("Établissements Morél", None).await;
    let claire = contact(
        ada,
        "Claire",
        "Martin",
        "claire.morel@exemple.fr",
        "06 12 34 56 78",
    )
    .await;
    contact(
        ada,
        "Paul",
        "Durand",
        "paul@exemple.fr",
        "+33 6 99 88 77 66",
    )
    .await;

    // Neither case nor accents count, and a part of a word is enough.
    for typed in ["morel", "MORÉL", "  morel "] {
        let found = names(ada, typed).await;
        assert_eq!(found, ["Établissements Morél", "Claire Martin"], "{typed}");
    }
    assert_eq!(names(ada, "orel").await.len(), 2);
    assert!(
        spot(ada, "claire morel")
            .await
            .ends_with(": claire.morel@exemple.fr")
    );
    // All the words, in any order, wherever they are. Once, even if several values have it.
    assert_eq!(names(ada, "exemple martin").await, ["Claire Martin"]);
    assert_eq!(names(ada, "martin exemple").await, ["Claire Martin"]);
    assert_eq!(names(ada, "martin durand").await, Vec::<String>::new());
    // However a phone is written.
    for typed in [
        "06 12 34 56 78",
        "0612345678",
        "+33612345678",
        "12 34 56",
        "061234",
    ] {
        assert_eq!(names(ada, typed).await, ["Claire Martin"], "{typed}");
    }
    for typed in [
        "06 99 88 77 66",
        "0699887766",
        "+33 6 99 88 77 66",
        "0033699887766",
    ] {
        assert_eq!(names(ada, typed).await, ["Paul Durand"], "{typed}");
    }
    // What means something to the database is only text here.
    for typed in ["%", "_", "\\", "'", "$1", "%%%%"] {
        assert_eq!(names(ada, typed).await, Vec::<String>::new(), "{typed}");
    }
    for short in ["m", "mo"] {
        assert!(
            names(ada, short)
                .await
                .contains(&"Claire Martin".to_owned())
        );
    }
    assert_eq!(find(ada, "  ").await["total"], 0);

    // Each type has its count, the most first. One without any result gives them all.
    let found = find(ada, "exemple").await;
    assert_eq!(found["types"].as_array().unwrap().len(), 1, "{found}");
    assert_eq!(found["types"][0]["object"], "contact");
    assert_eq!(found["types"][0]["count"], 2);
    let only = get(ada, "/search?text=morel&object=account").await;
    assert_eq!(
        (&only["total"], &only["object"]),
        (&json!(1), &json!("account"))
    );
    assert_eq!(only["types"].as_array().unwrap().len(), 2);
    let only = get(ada, "/search?text=exemple&object=account").await;
    assert_eq!((&only["total"], &only["object"]), (&json!(2), &Value::Null));
    assert_eq!(found["results"][0]["id"], claire);
}

#[sqlx::test(migrations = false)]
async fn they_come_ten_at_a_time(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let ada = &company.ada;
    check(ada, &[NAME]).await;
    for number in 10..33 {
        ada.another("POST", "/accounts", account(&format!("Le Quai {number}")))
            .await;
    }
    ada.create("Quai du Port", None).await;
    company.settle().await;
    let first = find(ada, "quai").await;
    assert_eq!(first["total"], 24);
    let of = |page: &Value| -> Vec<String> {
        let results = page["results"].as_array().unwrap().iter();
        let names = results.map(|one| one["name"].as_str().unwrap().to_owned());
        names.collect()
    };
    // Those that begin with it come first.
    assert_eq!(of(&first)[..2], ["Quai du Port", "Le Quai 10"]);
    assert_eq!(of(&first).len(), 10);
    let last = get(ada, "/search?text=quai&skip=20").await;
    assert_eq!(
        of(&last),
        ["Le Quai 29", "Le Quai 30", "Le Quai 31", "Le Quai 32"]
    );
    let some = get(ada, "/search?text=quai&skip=1&take=2").await;
    assert_eq!(of(&some), ["Le Quai 10", "Le Quai 11"]);
    let after = get(ada, "/search?text=quai&skip=90&take=500").await;
    assert_eq!((of(&after).len(), &after["total"]), (0, &json!(24)));
}

#[sqlx::test(migrations = false)]
async fn what_changes_is_followed_at_once(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let ada = &company.ada;
    check(ada, &[NAME, LAST_NAME, EMAIL]).await;
    company.settle().await;
    let quai = ada.create("Brasserie du Quai", None).await;
    rename(ada, &quai, account("Brasserie du Port")).await;
    assert_eq!(names(ada, "quai").await, Vec::<String>::new());
    assert_eq!(names(ada, "port").await, ["Brasserie du Port"]);
    let path = format!("/accounts/{quai}");
    ada.ok("POST", &format!("{path}/archive"), Value::Null)
        .await;
    assert_eq!(names(ada, "port").await, Vec::<String>::new());
    ada.ok("POST", &format!("{path}/restore"), Value::Null)
        .await;
    assert_eq!(names(ada, "port").await, ["Brasserie du Port"]);

    // The one that was merged is not there any more.
    let other = ada.create("Taverne", None).await;
    let (status, body) = merge(ada, "account", &quai, &json!({ "with": other })).await;
    assert!(status.is_success(), "{body}");
    assert_eq!(
        names(ada, "brasserie").await.len() + names(ada, "taverne").await.len(),
        1
    );

    // Nothing is left of someone anonymised.
    let zoe = contact(ada, "Zoé", "Riou", "zoe.riou@exemple.fr", "0102030405").await;
    assert_eq!(names(ada, "riou").await, ["Zoé Riou"]);
    let path = format!("/contacts/{zoe}/anonymise");
    assert_eq!(ada.status("POST", &path, Value::Null).await, 204);
    assert_eq!(names(ada, "riou").await, Vec::<String>::new());
    let left: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM search.entries WHERE plain LIKE '%riou%')
              + (SELECT count(*) FROM search.names WHERE plain LIKE '%riou%')",
    )
    .fetch_one(&company.within)
    .await
    .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrations = false)]
async fn the_fields_of_a_company_are_found_by_what_they_say(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let ada = &company.ada;
    let fields = schema_of(ada, "accounts").await;
    let searched = |mut field: Value| {
        field["searchable"] = json!(true);
        field
    };
    let made = ada
        .ok("POST", &fields, searched(field("code", "Code", "text")))
        .await;
    assert_eq!(made["searchable"], true);
    assert_eq!(get(ada, SEARCHABLE).await["added"], json!([id(&made)]));
    ada.ok(
        "POST",
        &fields,
        searched(field("signed", "Signé le", "date")),
    )
    .await;
    ada.ok(
        "POST",
        &fields,
        searched(field("amount", "Montant", "number")),
    )
    .await;
    let mut parent = searched(field("seat", "Siège", "link"));
    parent["target"] = json!("accounts");
    ada.ok("POST", &fields, parent).await;
    let mut person = searched(field("sponsor", "Parrain", "link"));
    person["target"] = json!("user");
    ada.ok("POST", &fields, person).await;
    // A yes or no, a file or a group cannot.
    for kind in ["boolean", "object"] {
        let refused = ada
            .send("POST", &fields, searched(field("no", "Non", kind)))
            .await;
        assert_eq!(refused.0, 422, "{kind}: {}", refused.1);
    }
    // But what is in a group can.
    let group = ada
        .ok("POST", &fields, field("shop", "Magasin", "object"))
        .await;
    let inner = group["nested_schema_id"].as_str().unwrap();
    let inner = format!("/schemas/{inner}/fields");
    ada.ok("POST", &inner, searched(field("city", "Ville", "text")))
        .await;
    company.settle().await;

    let seat = ada.create("Maison mère", None).await;
    let me = get(ada, "/auth/me").await["user"]["id"].clone();
    let mut input = account("Filiale");
    input["extended"] = json!({ "code": "ZX-4417", "signed": "2026-12-01", "amount": 12500.5,
        "seat": seat, "sponsor": me, "shop": { "city": "Nîmes" } });
    ada.ok("POST", "/accounts", input).await;
    for (typed, told) in [
        ("4417", "Code: ZX-4417"),
        ("01/12/2026", "Signé le: 2026-12-01"),
        ("12500,5", "Montant: 12500.5"),
        ("mere", "Siège: Maison mère"),
        ("nimes", "Magasin – Ville: Nîmes"),
        (
            "4417 nimes mere",
            "Code: ZX-4417 | Magasin – Ville: Nîmes | Siège: Maison mère",
        ),
    ] {
        assert_eq!(names(ada, typed).await, ["Filiale"], "{typed}");
        assert_eq!(spot(ada, typed).await, told, "{typed}");
    }
    assert_eq!(names(ada, "ada").await, ["Filiale"]);
    // What it leads to changes its name: nothing has to be indexed again.
    rename(ada, &seat, account("Holding")).await;
    assert_eq!(names(ada, "holding").await, ["Filiale"]);

    // A value of a list, in the language of whoever asks. Its schema says which ones it has.
    check(ada, &["accounts.accounts/status"]).await;
    company.settle().await;
    assert_eq!(names(ada, "client").await, ["Filiale", "Holding"]);
}

#[sqlx::test(migrations = false)]
async fn nobody_finds_what_they_cannot_see(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let ada = &company.ada;
    check(ada, &[NAME, LAST_NAME, EMAIL]).await;
    company.settle().await;
    let role = json!({ "name": "Commercial", "permissions": ["accounts.write"],
                       "scopes": { "accounts.read": "own" } });
    let role = ada.ok("POST", "/roles", role).await["id"].clone();
    let paul = join_as(ada, "paul", &role).await;
    let me = get(&paul, "/auth/me").await["user"]["id"].clone();
    ada.create("Morel Hidden", None).await;
    let mut mine = account("Morel Mine");
    mine["assigned_user_id"] = me;
    paul.ok("POST", "/accounts", mine).await;
    contact(ada, "Claire", "Morel", "claire@exemple.fr", "0102030405").await;
    assert_eq!(find(ada, "morel").await["total"], 3);
    // Neither the records, nor their count, nor the types that he has no right to.
    let found = find(&paul, "morel").await;
    assert_eq!(found["total"], 1, "{found}");
    assert_eq!(found["types"].as_array().unwrap().len(), 1, "{found}");
    assert_eq!(names(&paul, "morel").await, ["Morel Mine"]);
    assert_eq!(names(&paul, "exemple").await, Vec::<String>::new());

    // Nor is another company told of anything.
    let registry = registry();
    let db = db_of(&pool, &registry).await;
    let (_, eve) = tenant(&db, &app(&db), "Other", "eve@example.com").await;
    check(&eve, &[NAME]).await;
    registry.dispatcher(db).run_pending().await.unwrap();
    assert_eq!(names(&eve, "morel").await, Vec::<String>::new());
}

#[sqlx::test(migrations = false)]
async fn a_masked_value_is_only_found_whole(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let ada = &company.ada;
    let role = json!({ "name": "Commercial", "permissions": ["accounts.read"] });
    let role = ada.ok("POST", "/roles", role).await["id"].clone();
    let paul = join_as(ada, "paul", &role).await;
    let fields = schema_of(ada, "accounts").await;
    let mut iban = field("iban", "IBAN", "text");
    iban["masked"] = json!(true);
    iban["searchable"] = json!(true);
    ada.ok("POST", &fields, iban).await;
    check(ada, &[NAME]).await;
    company.settle().await;
    let mut quai = account("Quai");
    quai["extended"] = json!({ "iban": IBAN });
    ada.ok("POST", "/accounts", quai).await;
    for whole in [IBAN, "fr76 3000 6000 0112 3456 7890 189"] {
        assert_eq!(names(ada, whole).await, ["Quai"]);
        assert_eq!(names(&paul, whole).await, Vec::<String>::new());
    }
    assert_eq!(spot(ada, IBAN).await, "IBAN: •••• 0189");
    for part in ["0189", "FR76", &IBAN[..20]] {
        assert_eq!(names(ada, part).await, Vec::<String>::new(), "{part}");
    }
    let clear: i64 =
        sqlx::query_scalar("SELECT count(*) FROM search.entries e WHERE e::text LIKE '%3000600%'")
            .fetch_one(&company.within)
            .await
            .unwrap();
    assert_eq!(clear, 0);
}

/// It is a setting: it goes from a copy to the production with the others.
#[sqlx::test(migrations = false)]
async fn it_follows_the_versions(pool: PgPool) {
    let registry = registry();
    let db = db_of(&pool, &registry).await;
    let work = registry.dispatcher(db.clone());
    let (norelia, _, recette) = ready(&db).await;
    let claire = &norelia.client;
    let locked = claire
        .send("PUT", &format!("{SEARCHABLE}/{NAME}"), say(true))
        .await;
    assert_eq!(reason(&locked), (409, "settings_locked"));
    let deal = "m_sales.deal/name";
    check(&recette, &[NAME, deal]).await;
    let batch = get(&recette, BATCH).await;
    let told = lines(&batch).join("\n");
    assert!(
        told.contains("Trouvable") || told.contains("name"),
        "{told}"
    );
    close(&recette).await;
    let made = recette
        .ok("POST", crate::objects::DEALS, json!({ "name": "Toiture" }))
        .await;
    work.run_pending().await.unwrap();
    assert_eq!(names(&recette, "toit").await, ["Toiture"]);
    assert_eq!(find(claire, "toit").await["is_set"], false);

    // What is not there any more takes its boxes with it.
    open(&recette).await;
    assert!(made["id"].is_string());
    let module = format!("{}/sales", crate::modules::MODULES);
    let gone = recette.status("DELETE", &module, Value::Null).await;
    assert!([204, 409].contains(&gone), "{gone}");
    close(&recette).await;
}

#[sqlx::test(migrations = false)]
async fn whoever_cannot_change_the_fields_only_sees_it(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let (hugo, _) = hugo(&recette, json!(["accounts.read"])).await;
    let shown = get(&hugo, SEARCHABLE).await;
    let change = &shown["supplied"]["accounts.accounts"]["name"]["change"];
    assert_eq!(change["off"]["reason"], "missing_permission");
    let path = format!("{SEARCHABLE}/{NAME}");
    assert_eq!(hugo.status("PUT", &path, say(true)).await, 403);
}

#[sqlx::test(migrations = false)]
async fn a_record_is_told_before_it_is_opened(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let ada = &company.ada;
    let quai = ada.create("Quai", None).await;
    let claire = contact(ada, "Claire", "Morel", "claire@exemple.fr", "0102030405").await;
    let shown = get(ada, &format!("/search/preview/account/{quai}")).await;
    assert_eq!(
        (&shown["name"], &shown["archived"]),
        (&json!("Quai"), &json!(false))
    );
    let fields = shown["fields"].as_array().unwrap();
    // Only those that have something, without its name again.
    assert!(!fields.is_empty() && fields.iter().all(|one| one["values"][0] != "Quai"));
    assert!(
        fields
            .iter()
            .all(|one| !one["values"].as_array().unwrap().is_empty())
    );
    let role = json!({ "name": "Commercial", "permissions": ["accounts.read"] });
    let role = ada.ok("POST", "/roles", role).await["id"].clone();
    let paul = join_as(ada, "paul", &role).await;
    let path = format!("/search/preview/contact/{claire}");
    let shown = get(ada, &path).await;
    assert_eq!(shown["name"], "Claire Morel");
    let told = shown["fields"].as_array().unwrap().iter();
    let told: Vec<_> = told.map(|one| one["values"][0].clone()).collect();
    assert!(told.contains(&json!("claire@exemple.fr")), "{shown}");
    assert_eq!(paul.status("GET", &path, Value::Null).await, 404);
    // Looking is not opening.
    assert_eq!(get(ada, "/search/opened").await, json!([]));
}

#[sqlx::test(migrations = false)]
async fn everyone_finds_what_they_opened_last(pool: PgPool) {
    let company = Company::ready(&pool).await;
    let ada = &company.ada;
    let role = json!({ "name": "Commercial", "permissions": ["accounts.write"] });
    let role = ada.ok("POST", "/roles", role).await["id"].clone();
    let paul = join_as(ada, "paul", &role).await;
    let mut accounts = Vec::new();
    for number in 10..22 {
        let input = account(&format!("Quai {number}"));
        let made = ada.another("POST", "/accounts", input).await;
        accounts.push(id(&made).to_owned());
    }
    let opened = async |client: &Client| -> Vec<String> {
        let all = get(client, "/search/opened").await;
        let all = all.as_array().unwrap().iter();
        all.map(|one| one["name"].as_str().unwrap().to_owned())
            .collect()
    };
    let open = async |client: &Client, one: &str| {
        let path = format!("/search/opened/account/{one}");
        client.status("POST", &path, Value::Null).await
    };
    let before: i64 = sqlx::query_scalar("SELECT count(*) FROM kernel.events")
        .fetch_one(&company.within)
        .await
        .unwrap();
    for one in &accounts {
        assert_eq!(open(ada, one).await, 204);
    }
    open(ada, &accounts[0]).await;
    let mine = opened(ada).await;
    assert_eq!(mine.len(), 10);
    assert_eq!(mine[..3], ["Quai 10", "Quai 21", "Quai 20"]);
    // Nobody else is told, and nothing else comes of it.
    assert_eq!(opened(&paul).await, Vec::<String>::new());
    let after: i64 = sqlx::query_scalar("SELECT count(*) FROM kernel.events")
        .fetch_one(&company.within)
        .await
        .unwrap();
    assert_eq!(before, after);

    // One that is archived goes, and one that was merged leads to the one that is kept.
    let path = format!("/accounts/{}/archive", accounts[11]);
    ada.ok("POST", &path, Value::Null).await;
    assert!(!opened(ada).await.contains(&"Quai 21".to_owned()));
    open(&paul, &accounts[5]).await;
    let given = json!({ "with": accounts[5] });
    let (status, body) = merge(ada, "account", &accounts[4], &given).await;
    assert!(status.is_success(), "{body}");
    assert_eq!(opened(&paul).await.len(), 1);
    assert_eq!(open(ada, &uuid::Uuid::nil().to_string()).await, 404);

    // Nothing stays of someone who no longer has access.
    let me = get(&paul, "/auth/me").await["user"]["id"].clone();
    let path = format!("/users/{}", me.as_str().unwrap());
    assert_eq!(ada.status("DELETE", &path, Value::Null).await, 204);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM search.opened WHERE user_id = $1")
        .bind(me.as_str().unwrap().parse::<uuid::Uuid>().unwrap())
        .fetch_one(&company.within)
        .await
        .unwrap();
    assert_eq!(left, 0);
}
