//! The texts with holes that a workflow writes, and those that a guard chooses.

use chrono::Utc;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join_as;
use crate::batches::open;
use crate::common::{Client, db, fill};
use crate::modules::{refusal, why};
use crate::objects::{close, field, id, schema_of};
use crate::workflow_actions::{
    DELIVERIES, DELIVERY, SUPPORT, TICKET, TICKETS, WORKFLOWS, account, at, button, constant,
    create, detail, followed, labels, link, made, names, press, ready, save, settle, step,
};

fn typed(text: &str) -> Value {
    json!({ "text": text })
}

fn hole(source: &str) -> Value {
    json!({ "hole": { "source": source } })
}

fn shown(source: &str, look: &str) -> Value {
    json!({ "hole": { "source": source, "look": look } })
}

fn or(source: &str, otherwise: &str) -> Value {
    json!({ "hole": { "source": source, "otherwise": otherwise } })
}

fn text(parts: Value) -> Value {
    json!({ "mode": "text", "text": parts })
}

/// A ticket whose name is that, and its folder.
fn ticket(key: &str, name: Value, folder: Value) -> Value {
    let mut action = create(key, TICKET, "", json!({ "extended.folder": folder }));
    action["values"]["name"] = name;
    action
}

/// Clicking on « Lancer » does all these.
fn workflow(actions: Value) -> Value {
    let mut running = step("running", "En cours", json!([]));
    running["actions"] = actions;
    json!({ "key": "installation", "labels": labels("Installation"), "object": "account",
        "definition": {
            "starts": [{ "event": "account.created" }],
            "steps": [step("ready", "À préparer", json!([button("Lancer", "running")])), running],
        } })
}

/// Accounts that also have a budget, a visit and activities.
async fn more_fields(recette: &Client) {
    let accounts = schema_of(recette, "accounts").await;
    for input in [
        field("budget", "Budget", "number"),
        field("visit", "Visite", "date"),
    ] {
        recette.ok("POST", &accounts, input).await;
    }
    let mut sectors = field("sectors", "Secteurs", "list");
    sectors["multiple"] = json!(true);
    sectors["new_list"] = json!({ "labels": { "fr": "Secteurs" }, "tree": false });
    let sectors = recette.ok("POST", &accounts, sectors).await;
    fill(
        recette,
        sectors["list"].as_str().unwrap(),
        &["Bière", "Cidre"],
    )
    .await;
}

async fn brewery(client: &Client, name: &str, more: Value) -> String {
    let mut account = json!({ "name": name, "status": "customer", "extended": {} });
    for (key, value) in more.as_object().unwrap() {
        account[key] = value.clone();
    }
    id(&client.ok("POST", "/accounts", account).await).to_owned()
}

async fn refused_at(client: &Client, name: Value) -> (u16, String, String) {
    let one = ticket("one", name, constant(json!("D-1")));
    let answer = client.send("POST", SUPPORT, workflow(json!([one]))).await;
    let (status, field, reason) = why(&answer);
    let start = "definition.steps[1].actions[0].values.name";
    let rest = field.strip_prefix(start).unwrap_or(&field).to_owned();
    (status, rest, reason)
}

#[sqlx::test(migrations = false)]
async fn holes_are_filled_with_what_is_there_that_day(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    more_fields(&recette).await;
    let mut delivery = create("delivery", DELIVERY, "", json!({}));
    delivery["values"]["name"] = text(json!([typed("Livraison "), hole("step.name")]));
    let all = json!([
        delivery,
        // The record, what it leads to, the step, and what was made before.
        ticket(
            "names",
            text(json!([
                typed("Livrer la tireuse chez "),
                shown("record.fields.name", "uppercase"),
                typed(" ("),
                hole("record.parent.fields.name"),
                typed(") le "),
                shown("step.entered", "short_date"),
                typed(" : "),
                hole("made.delivery.fields.name"),
            ])),
            // Several values, a value of a list, a choice of the program, a country.
            text(json!([
                hole("record.extended.sectors"),
                typed(" / "),
                hole("record.fields.status"),
                typed(" / "),
                hole("record.fields.country"),
                typed(" / "),
                hole("record.fields.assigned_user_id"),
            ])),
        ),
        ticket(
            "looks",
            text(json!([
                shown("record.extended.budget", "amount"),
                typed(" € avant le "),
                shown("record.extended.visit", "long_date"),
                typed(", "),
                hole("record.extended.budget"),
                typed(", "),
                hole("record.extended.visit"),
            ])),
            // Nothing there: the text instead, or nothing at all.
            text(json!([
                typed("Dossier "),
                hole("record.extended.folder"),
                typed(" à "),
                or("record.extended.folder", "numéro à préciser"),
            ])),
        ),
    ]);
    recette.ok("POST", SUPPORT, workflow(all)).await;
    close(&recette).await;

    let me = recette.ok("GET", "/users", Value::Null).await;
    let me = me["items"].as_array().or(me.as_array()).unwrap()[0].clone();
    let group = brewery(&recette, "Groupe Quai", json!({})).await;
    // What looks like a hole there is only a name.
    let odd = "Brasserie {record.fields.status}  {{x}}";
    let more = json!({ "parent_id": group, "country": "DE", "assigned_user_id": id(&me),
        "extended": { "budget": 12500.5, "visit": "2027-01-01", "sectors": ["cidre", "biere"] } });
    let account = brewery(&recette, odd, more).await;
    settle(&db).await;
    assert_eq!(press(&recette, &account, 0).await.0, 204);

    let deliveries = made(&recette, DELIVERIES).await;
    assert_eq!(names(&deliveries), ["Livraison En cours"]);
    let tickets = made(&recette, TICKETS).await;
    let today = Utc::now().date_naive().format("%d/%m/%Y");
    assert_eq!(
        names(&tickets),
        [
            format!(
                "Livrer la tireuse chez BRASSERIE {{RECORD.FIELDS.STATUS}}  {{{{X}}}} \
                 (Groupe Quai) le {today} : Livraison En cours"
            ),
            "12\u{202f}500,50 € avant le 1er janvier 2027, 12500,5, 01/01/2027".to_owned(),
        ]
    );
    let folder = |ticket: Value| ticket["extended"]["folder"].as_str().unwrap().to_owned();
    let first = folder(detail(&recette, TICKETS, &tickets[0]).await);
    let me = me["name"].as_str().unwrap();
    // In the order in which the record has them.
    assert_eq!(first, format!("Cidre, Bière / Client / Allemagne / {me}"));
    let second = folder(detail(&recette, TICKETS, &tickets[1]).await);
    assert_eq!(second, "Dossier à numéro à préciser");
}

#[sqlx::test(migrations = false)]
async fn a_text_is_in_the_language_of_the_company(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    more_fields(&recette).await;
    let cultures = json!({ "cultures": ["en-US", "fr-FR"], "culture": "en-US" });
    let all = json!([ticket(
        "one",
        text(json!([
            hole("record.fields.status"),
            typed(", "),
            shown("record.extended.visit", "long_date"),
            typed(", "),
            hole("record.extended.visit"),
        ])),
        constant(json!("D-1")),
    )]);
    recette.ok("POST", SUPPORT, workflow(all)).await;
    let answer = recette.send("PUT", "/tenant/cultures", cultures).await;
    assert!(answer.0.is_success(), "{}", answer.1);
    close(&recette).await;
    // Whoever clicks reads French.
    let more = json!({ "extended": { "visit": "2026-12-31" } });
    let account = brewery(&recette, "ACME", more).await;
    settle(&db).await;
    assert_eq!(press(&recette, &account, 0).await.0, 204);
    let tickets = made(&recette, TICKETS).await;
    assert_eq!(names(&tickets), ["Customer, December 31, 2026, 12/31/2026"]);
}

#[sqlx::test(migrations = false)]
async fn a_text_that_is_too_long_is_refused_and_never_cut(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let name = text(json!([
        hole("record.fields.name"),
        typed(" "),
        hole("record.fields.name"),
    ]));
    let one = ticket("one", name.clone(), constant(json!("D-1")));
    let filling = json!({ "key": "fill", "service": "crm:fill_field",
        "context": { "object": "account", "field": "extended.folder" },
        "values": { "record": link("record"), "value": name } });
    recette
        .ok("POST", SUPPORT, workflow(json!([filling, one])))
        .await;
    close(&recette).await;
    let long = "é".repeat(128);
    for (name, fits) in [(&long[..], false), (&long[2..], true)] {
        let acme = account(&recette, name, None).await;
        settle(&db).await;
        let answer = press(&recette, &acme, 0).await;
        if fits {
            assert_eq!(answer.0, 204);
            continue;
        }
        assert_eq!(why(&answer), refusal(409, "-", "action_failed"));
        let error = &answer.1["error"];
        assert_eq!(error["on"]["fr"], "Nom");
        assert_eq!(error["cause"], json!({ "reason": "too_long", "max": 255 }));
        // Not even what the first action did.
        assert_eq!(at(&recette, &acme).await, "ready");
        let path = format!("/accounts/{acme}");
        let shown = recette.ok("GET", &path, Value::Null).await;
        assert_eq!(shown["extended"]["folder"], Value::Null);
        assert!(made(&recette, TICKETS).await.is_empty());

        // The same is told before anything is saved.
        let input = json!({ "fill": name_twice(), "into": into("name") });
        let tried = compose(&recette, "account", &acme, input).await;
        assert_eq!(tried["refused"], error["cause"]);
        assert_eq!(
            tried["parts"],
            json!([{ "text": format!("{long} {long}") }])
        );
        // A property is longer, and a name is not.
        let input = json!({ "fill": name_twice(), "into": into("extended.folder") });
        let tried = compose(&recette, "account", &acme, input).await;
        assert_eq!(tried["refused"], Value::Null);
        let tried = compose(&recette, "account", &acme, json!({ "fill": name_twice() })).await;
        assert_eq!(tried["refused"]["reason"], "too_long");
    }
    let tickets = made(&recette, TICKETS).await;
    assert_eq!(names(&tickets), [format!("{0} {0}", &long[2..])]);
}

fn name_twice() -> Value {
    let name = hole("record.fields.name");
    text(json!([name, typed(" "), name]))
}

fn into(field: &str) -> Value {
    json!({ "service": "crm:create_record", "context": { "object": TICKET }, "field": field })
}

async fn compose(client: &Client, object: &str, record: &str, input: Value) -> Value {
    let path = format!("{WORKFLOWS}/compose/{object}/{record}");
    client.ok("POST", &path, input).await
}

/// « Client » or « ACME », then anyone else.
fn by_case() -> Value {
    let name = hole("record.fields.name");
    json!({ "mode": "cases",
        "cases": [
            { "guard": "acme", "text": [typed("Appeler "), name] },
            { "guard": "client", "text": [typed("Livraison habituelle pour "), name] },
        ],
        "otherwise": [typed("Première livraison")] })
}

async fn acme_guard(recette: &Client) {
    let named = json!({ "type": "field", "field": "name", "is": "is", "value": "ACME" });
    let guard = json!({ "labels": labels("Acme"), "object": "account",
        "definition": { "matching": "all", "conditions": [named] } });
    recette.ok("POST", "/guards", guard).await;
}

#[sqlx::test(migrations = false)]
async fn a_guard_chooses_the_text(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    acme_guard(&recette).await;
    // Nothing is written when nothing is said of a case.
    let mut only = by_case();
    only["cases"].as_array_mut().unwrap().remove(1);
    only["otherwise"] = json!([]);
    let filling = json!({ "key": "fill", "service": "crm:create_record",
        "context": { "object": "contact" },
        "values": { "last_name": constant(json!("Dupont")), "first_name": only } });
    let one = ticket("one", by_case(), constant(json!("D-1")));
    let saved = recette
        .ok("POST", SUPPORT, workflow(json!([one, filling])))
        .await;
    close(&recette).await;
    // A guard of a text goes away no more than the others.
    let guards = recette.ok("GET", "/guards", Value::Null).await;
    let guard = guards.as_array().unwrap().iter();
    let mut guard = guard.filter(|one| one["key"] == "acme");
    let guard = guard.next().unwrap();
    let path = format!("/guards/{}", id(guard));
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(why(&answer).2, "setting_used", "{saved}");

    let mut expected = Vec::new();
    for (name, status, text, case) in [
        // The first one that is met, even if another is too.
        ("ACME", "customer", "Appeler ACME", json!(0)),
        (
            "Quai",
            "customer",
            "Livraison habituelle pour Quai",
            json!(1),
        ),
        ("Port", "prospect", "Première livraison", Value::Null),
    ] {
        let account = account(&recette, name, None).await;
        save(&recette, &account, status, None).await;
        settle(&db).await;
        let input = json!({ "fill": by_case() });
        let tried = compose(&recette, "account", &account, input).await;
        assert_eq!(tried["case"], case);
        assert_eq!(tried["parts"], json!([{ "text": text }]));
        assert_eq!(press(&recette, &account, 0).await.0, 204);
        expected.push(text);
    }
    assert_eq!(names(&made(&recette, TICKETS).await), expected);
    let contacts = made(&recette, "/contacts").await;
    let mut titles = Vec::new();
    for contact in &contacts {
        let shown = detail(&recette, "/contacts", contact).await;
        titles.push(shown["first_name"].clone());
    }
    assert_eq!(titles, [json!("Appeler ACME"), Value::Null, Value::Null]);
}

#[sqlx::test(migrations = false)]
async fn an_example_never_shows_what_the_person_cannot_read(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let role = json!({ "name": "Support", "permissions": [format!("{TICKET}.read")] });
    let role = recette.ok("POST", "/roles", role).await;
    let lea = join_as(&recette, "lea", &role["id"]).await;
    close(&recette).await;
    let acme = account(&recette, "Brasserie secrète", Some("D-7")).await;
    let ticket = json!({ "name": "Panne", "assigned_user_id": null,
                         "extended": { "folder": "?", "account": acme } });
    let ticket = recette.ok("POST", TICKETS, ticket).await;
    let parts = json!([
        hole("record.fields.name"),
        typed(" chez "),
        or("record.extended.account.fields.name", "personne"),
        typed(", "),
        hole("made.delivery.fields.name"),
        typed(", "),
        or("record.extended.delivery.fields.name", "sans livraison"),
        typed(" : "),
        hole("step.name"),
    ]);
    let input = json!({ "fill": text(parts), "step": labels("En cours"),
                        "into": into("name") });
    let mine = compose(&recette, TICKET, id(&ticket), input.clone()).await;
    let later = json!({ "unknown": { "source": "made.delivery.fields.name", "why": "later" } });
    let end = json!({ "text": ", sans livraison : En cours" });
    assert_eq!(
        mine["parts"],
        json!([{ "text": "Panne chez Brasserie secrète, " }, later, end])
    );
    // Léa sees the ticket, and not the account.
    let theirs = compose(&lea, TICKET, id(&ticket), input.clone()).await;
    let source = "record.extended.account.fields.name";
    let hidden = json!({ "unknown": { "source": source, "why": "hidden" } });
    assert_eq!(
        theirs["parts"],
        json!([{ "text": "Panne chez " }, hidden, { "text": ", " }, later, end])
    );
    assert!(!theirs.to_string().contains("secrète"));
    // Nor can she try anything on the account itself.
    let path = format!("{WORKFLOWS}/compose/account/{acme}");
    let name = json!({ "fill": name_twice() });
    assert_eq!(lea.status("POST", &path, name).await, 404);

    // Whatever the screens offer can be read, but links.
    for (object, record) in [("account", &acme[..]), (TICKET, id(&ticket))] {
        let offers = "/services/offers/crm:create_record/fields?object";
        let offered = recette
            .ok("GET", &format!("{offers}={object}"), Value::Null)
            .await;
        let kinds = ["record", "group"].map(Value::from);
        let fields = offered.as_array().unwrap().iter();
        for field in fields.filter(|field| !kinds.contains(&field["type"])) {
            let key = field["key"].as_str().unwrap();
            // Several rows have those of a linked table: they are only given.
            if key.contains('.') && !key.starts_with("extended.") {
                continue;
            }
            let source = match key.starts_with("extended.") {
                true => format!("record.{key}"),
                false => format!("record.fields.{key}"),
            };
            let input = json!({ "fill": text(json!([typed("x"), hole(&source)])) });
            compose(&recette, object, record, input).await;
        }
    }

    let path = format!("{WORKFLOWS}/compose/{TICKET}/{}", id(&ticket));
    for (fill, place, reason) in [
        (constant(json!("x")), "fill", "unsuited_source"),
        (
            text(json!([typed("a"), hole("record.extended.nothing")])),
            "fill.text[1]",
            "unknown_source",
        ),
        (
            text(json!([hole("record")])),
            "fill.text[0]",
            "unknown_source",
        ),
    ] {
        let answer = recette.send("POST", &path, json!({ "fill": fill })).await;
        assert_eq!(why(&answer), refusal(422, place, reason));
    }
}

#[sqlx::test(migrations = false)]
async fn what_a_text_uses_is_checked_and_stays(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    more_fields(&recette).await;
    let name = "record.fields.name";
    let cases = |cases: Value, otherwise: Value| json!({ "mode": "cases", "cases": cases, "otherwise": otherwise });
    let one = json!([typed("x")]);
    for (value, place, reason) in [
        (text(json!([])), "", "required"),
        (text(json!([typed("  ")])), "", "required"),
        (
            text(json!([typed("a"), hole("record.fields.nothing")])),
            ".text[1]",
            "unknown_source",
        ),
        (text(json!([hole("")])), ".text[0]", "unknown_source"),
        // It has not left the step yet.
        (
            text(json!([hole("step.left")])),
            ".text[0]",
            "unknown_source",
        ),
        (
            text(json!([hole("made.one.fields.name")])),
            ".text[0]",
            "made_after",
        ),
        (
            text(json!([hole("event.contact.fields.last_name")])),
            ".text[0]",
            "unknown_source",
        ),
        (
            text(json!([shown(name, "amount")])),
            ".text[0]",
            "unsuited_look",
        ),
        (
            text(json!([shown("record.extended.visit", "uppercase")])),
            ".text[0]",
            "unsuited_look",
        ),
        (
            text(json!([typed(&"x".repeat(256)), hole(name)])),
            ".text",
            "too_long",
        ),
        (
            text(json!([typed("a\nb")])),
            ".text[0]",
            "forbidden_character",
        ),
        (cases(json!([]), one.clone()), ".cases", "required"),
        (
            cases(json!([{ "guard": "", "text": one }]), one.clone()),
            ".cases[0].guard",
            "required",
        ),
        (
            cases(json!([{ "guard": "nothing", "text": one }]), one.clone()),
            ".cases[0].guard",
            "unknown_guard",
        ),
        // The name is required, whatever the case.
        (
            cases(json!([{ "guard": "client", "text": one }]), json!([])),
            ".otherwise",
            "required",
        ),
        (
            cases(
                json!([{ "guard": "client", "text": [typed("a"), hole("record")] }]),
                one.clone(),
            ),
            ".cases[0].text[1]",
            "unknown_source",
        ),
    ] {
        let expected = refusal(422, place, reason);
        assert_eq!(
            refused_at(&recette, value.clone()).await,
            expected,
            "{value}"
        );
    }
    // Only a text goes in a text.
    let mut action = ticket("one", constant(json!("x")), constant(json!("D-1")));
    action["values"]["extended.gravity"] = text(json!([typed("3")]));
    let answer = recette
        .send("POST", SUPPORT, workflow(json!([action])))
        .await;
    let at = "definition.steps[1].actions[0].values.extended.gravity";
    assert_eq!(why(&answer), refusal(422, at, "unsuited_source"));

    // A field that only a hole reads, even in a version that a record still follows.
    let accounts = schema_of(&recette, "accounts").await;
    let schema = accounts.trim_end_matches("/fields").to_owned();
    let shown_now = recette.ok("GET", &schema, Value::Null).await;
    let find = |key: &str| {
        let mut fields = shown_now["fields"].as_array().unwrap().iter();
        let one = fields.find(|one| one["key"] == key).unwrap();
        (format!("{accounts}/{}", id(one)), one["position"].clone())
    };
    let guarded = cases(
        json!([{ "guard": "client", "text": [typed("Budget "), hole("record.extended.budget")] }]),
        json!([typed("Dossier "), hole("record.extended.folder")]),
    );
    let action = ticket("one", guarded, constant(json!("D-1")));
    let saved = recette.ok("POST", SUPPORT, workflow(json!([action]))).await;
    for key in ["budget", "folder"] {
        let answer = recette.send("DELETE", &find(key).0, Value::Null).await;
        assert_eq!(why(&answer), refusal(409, "-", "setting_used"), "{key}");
        let used = &answer.1["error"]["used_by"][0]["labels"]["fr"];
        assert_eq!(used, "Installation");
    }
    let free = recette.send("DELETE", &find("visit").0, Value::Null).await;
    assert!(free.0.is_success(), "{}", free.1);
    // Another name changes nothing: the hole knows the field, not what it is called.
    let (path, position) = find("folder");
    let renamed = json!({ "labels": labels("Référence interne"), "multiple": false,
                          "required": false, "position": position });
    recette.ok("PUT", &path, renamed).await;
    // Records only change without a batch, and settings with one.
    close(&recette).await;
    let account = account(&recette, "ACME", Some("D-7")).await;
    settle(&db).await;
    open(&recette).await;
    let without = json!({ "version": saved["version"], "labels": saved["labels"],
        "definition": workflow(json!([]))["definition"] });
    let own = format!("{SUPPORT}/installation");
    recette.ok("PUT", &own, without).await;
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
    close(&recette).await;
    assert_eq!(press(&recette, &account, 0).await.0, 204);
    assert_eq!(names(&made(&recette, TICKETS).await), ["Dossier D-7"]);
    let shown = followed(&recette, "account", &account).await;
    assert_eq!(shown["failures"], json!([]));
}
