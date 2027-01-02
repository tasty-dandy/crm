//! What links two records of any objects: its types change in the production too, at once.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join;
use crate::batches::{lines, open};
use crate::common::{Client, db, inside};
use crate::copies::{Company, count};
use crate::modules::{MODULES, change, refusal, why};
use crate::objects::{DEAL, DEALS, add, field, id, object, ready, schema_of};
use crate::removal::{SALES, apply, delete, ended_batch, get, record};
use crate::updates::{ended, update_of, used};

pub const TYPES: &str = "/relations/types";

pub fn kind(name: &str, inverse: &str, objects: [&str; 2], sides: [&str; 2]) -> Value {
    json!({ "module": "sales", "labels": { "fr": name, "en": name },
            "inverse": { "fr": inverse, "en": inverse },
            "source": objects[0], "target": objects[1],
            "sources": sides[0], "targets": sides[1],
            "middle": null, "guard": null, "offer_guard": null, "search_guard": null })
}

/// The same without what never changes.
fn update(mut kind: Value) -> Value {
    kind.as_object_mut().unwrap().remove("module");
    kind
}

fn partner() -> Value {
    kind(
        "Partner of",
        "Partner of",
        ["account", "account"],
        ["many", "many"],
    )
}

pub fn of(object: &str, one: &str) -> String {
    format!("/relations/records/{object}/{one}")
}

pub fn relation(kind: &Value, side: &str, record: &str) -> Value {
    json!({ "type": id(kind), "side": side, "record": record })
}

/// Norelia, whose module is in production, with an object for what is in the middle.
pub async fn in_production(db: &crm_kernel::Db) -> (Company, Value, Client) {
    let (norelia, copy, recette) = ready(db).await;
    recette.ok("PUT", SALES, change("Ventes", &["base"])).await;
    let share = object("share", "Apport", "Apports");
    add(&recette, "sales", share).await;
    let fields = schema_of(&recette, "m_sales.share").await;
    recette
        .ok("POST", &fields, field("rate", "Taux", "number"))
        .await;
    let ended = json!({ "labels": { "fr": "En cours" }, "object": DEAL, "key": "going",
        "definition": { "matching": "all", "conditions": [
            { "type": "field", "field": "name", "is": "contains", "value": "Toit" }] } });
    recette.ok("POST", "/guards", ended).await;
    let role = json!({ "name": "Comptes", "permissions": ["accounts.read", "accounts.write"] });
    let role = recette.ok("POST", "/roles", role).await;
    let profile = json!({ "name": "hugo", "role_id": role["id"] });
    recette.ok("POST", "/profiles", profile).await;
    apply(&norelia, &copy, &recette, "erase").await;
    (norelia, copy, recette)
}

/// What each relation of a record says: its name, the other record, and its conditions.
pub async fn told(client: &Client, path: &str) -> Vec<(String, String, bool)> {
    let all = get(client, path).await;
    let all = all.as_array().unwrap().iter();
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    all.map(|one| {
        let off = one["off_guard"].as_bool().unwrap();
        (
            text(&one["labels"]["fr"]),
            text(&one["record"]["name"]),
            off,
        )
    })
    .collect()
}

async fn names(client: &Client, path: &str) -> Vec<String> {
    let found = get(client, path).await;
    let found = found.as_array().unwrap().iter();
    found
        .map(|one| one["name"].as_str().unwrap().to_owned())
        .collect()
}

#[sqlx::test(migrations = false)]
async fn two_accounts_are_related_in_the_production_at_once(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, ..) = in_production(&db).await;
    let claire = &norelia.client;
    let database = inside(&pool, "Norélia").await;
    let tables = "information_schema.columns";
    let (before, versions) = (
        count(&database, tables).await,
        get(claire, "/environments").await["version"].clone(),
    );

    let brought = kind(
        "Brought by",
        "Brought",
        ["account", "account"],
        ["many", "one"],
    );
    let made = claire.ok("POST", TYPES, brought.clone()).await;
    assert_eq!(made["key"], "brought_by");
    assert_eq!(count(&database, tables).await, before);
    assert_eq!(get(claire, "/environments").await["version"], versions);

    let durand = claire.create("Durand", None).await;
    let martin = claire.create("Martin", None).await;
    let petit = claire.create("Petit", None).await;
    let here = of("account", &durand);
    let forward = relation(&made, "forward", &martin);
    claire.ok("POST", &here, forward.clone()).await;
    assert_eq!(
        told(claire, &here).await,
        [("Brought by".to_owned(), "Martin".to_owned(), false)]
    );
    assert_eq!(
        told(claire, &of("account", &martin)).await,
        [("Brought".to_owned(), "Durand".to_owned(), false)]
    );

    // Only one on this side, and never with oneself, nor twice, whichever way.
    let answer = claire
        .send("POST", &here, relation(&made, "forward", &petit))
        .await;
    assert_eq!(why(&answer), refusal(409, "type", "already_related"));
    let answer = claire
        .send("POST", &here, relation(&made, "forward", &durand))
        .await;
    assert_eq!(why(&answer), refusal(422, "record", "related_to_itself"));
    let answer = claire
        .send(
            "POST",
            &of("account", &martin),
            relation(&made, "forward", &durand),
        )
        .await;
    assert_eq!(why(&answer), refusal(409, "record", "same_relation"));
    let answer = claire
        .send(
            "POST",
            &of("account", &petit),
            relation(&made, "inverse", &durand),
        )
        .await;
    assert_eq!(
        why(&answer),
        refusal(409, "record", "other_already_related")
    );
    let nobody = relation(&made, "forward", &uuid::Uuid::now_v7().to_string());
    let answer = claire.send("POST", &here, nobody).await;
    assert_eq!(why(&answer), refusal(422, "record", "unknown_record"));

    // Both histories tell it, and the past shows it.
    let relation = get(claire, &here).await[0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let then = chrono::Utc::now().to_rfc3339().replace('+', "%2B");
    delete(claire, &format!("{here}/{relation}")).await;
    assert!(told(claire, &here).await.is_empty());
    assert_eq!(told(claire, &format!("{here}?at={then}")).await.len(), 1);
    for one in [&durand, &martin] {
        let history = get(claire, &format!("/accounts/{one}/history")).await;
        let kinds = history.as_array().unwrap().iter();
        let kinds: Vec<_> = kinds.map(|event| event["kind"].as_str().unwrap()).collect();
        assert_eq!(
            kinds,
            ["relation.deleted", "relation.created", "account.created"]
        );
    }
}

#[sqlx::test(migrations = false)]
async fn two_people_cannot_both_add_the_only_one(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, ..) = in_production(&db).await;
    let claire = &norelia.client;
    let only = kind(
        "Brought by",
        "Brought",
        ["account", "account"],
        ["many", "one"],
    );
    let made = claire.ok("POST", TYPES, only).await;
    let durand = claire.create("Durand", None).await;
    let (martin, petit) = (
        claire.create("Martin", None).await,
        claire.create("Petit", None).await,
    );
    let here = of("account", &durand);
    let (one, other) = tokio::join!(
        claire.send("POST", &here, relation(&made, "forward", &martin)),
        claire.send("POST", &here, relation(&made, "forward", &petit)),
    );
    let mut codes = [one.0.as_u16(), other.0.as_u16()];
    codes.sort_unstable();
    assert_eq!(codes, [201, 409]);
    assert_eq!(told(claire, &here).await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn guards_say_who_can_be_related(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, ..) = in_production(&db).await;
    let claire = &norelia.client;
    let (roof, wall) = (record(claire, "Toiture").await, record(claire, "Mur").await);
    let durand = claire.create("Durand", None).await;
    let mut about = kind("About", "Has", ["account", DEAL], ["many", "many"]);
    about["search_guard"] = json!("going");
    let made = claire.ok("POST", TYPES, about.clone()).await;
    let here = of("account", &durand);
    let search = format!("{here}/search?type={}&side=forward&search=", id(&made));
    assert_eq!(names(claire, &search).await, ["Toiture"]);
    let answer = claire
        .send("POST", &here, relation(&made, "forward", id(&wall)))
        .await;
    assert_eq!(why(&answer), refusal(422, "record", "relation_off_guard"));
    assert_eq!(answer.1["error"]["guard"]["fr"], "En cours");
    claire
        .ok("POST", &here, relation(&made, "forward", id(&roof)))
        .await;
    // Once is enough.
    assert!(names(claire, &search).await.is_empty());
    let offered = get(claire, &format!("{here}/offered")).await;
    assert_eq!(offered[0]["guard"]["fr"], "En cours");

    // It no longer meets it: the relation stays, and says so.
    let path = format!("{DEALS}/{}", id(&roof));
    let rename = |version: i64, name: &str| {
        json!({ "version": version, "record": { "name": name, "assigned_user_id": null,
                "extended": {}, "specializations": {} } })
    };
    claire.ok("PUT", &path, rename(1, "Mur nord")).await;
    assert!(told(claire, &here).await[0].2);
    assert!(told(claire, &of(DEAL, id(&roof))).await[0].2);
    claire.ok("PUT", &path, rename(2, "Toit nord")).await;
    assert!(!told(claire, &here).await[0].2);

    // The guard is used: it stays. So does what the type is about.
    let guards = get(claire, "/guards").await;
    let guard = id(&guards[0]).to_owned();
    let used = guards[0]["used_by"][0]["object"].clone();
    assert_eq!(used, "relation_type", "{guard}");

    // About the source, from both sides.
    let mut from = kind("For", "Gets", [DEAL, "account"], ["many", "many"]);
    from["guard"] = json!("going");
    let made = claire.ok("POST", TYPES, from).await;
    let of_wall = of(DEAL, id(&wall));
    assert_eq!(
        get(claire, &format!("{of_wall}/offered"))
            .await
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let answer = claire
        .send("POST", &of_wall, relation(&made, "forward", &durand))
        .await;
    assert_eq!(why(&answer), refusal(422, "type", "relation_off_guard"));
    let answer = claire
        .send("POST", &here, relation(&made, "inverse", id(&wall)))
        .await;
    assert_eq!(why(&answer), refusal(422, "record", "relation_off_guard"));
    let search = format!("{here}/search?type={}&side=inverse&search=", id(&made));
    assert_eq!(names(claire, &search).await, ["Toit nord"]);
    // A guard on another object is refused.
    let mut wrong = kind("Wrong", "Wrong", ["account", DEAL], ["many", "many"]);
    wrong["guard"] = json!("going");
    let answer = claire.send("POST", TYPES, wrong).await;
    assert_eq!(why(&answer), refusal(422, "guard", "unknown_guard"));
}

#[sqlx::test(migrations = false)]
async fn what_is_in_the_middle_is_saved_with_it_or_nothing_is(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, ..) = in_production(&db).await;
    let claire = &norelia.client;
    let mut brought = kind(
        "Brought by",
        "Brought",
        ["account", "account"],
        ["many", "many"],
    );
    brought["middle"] = json!("m_sales:share");
    let made = claire.ok("POST", TYPES, brought).await;
    let durand = claire.create("Durand", None).await;
    let martin = claire.create("Martin", None).await;
    let here = of("account", &durand);
    let mut input = relation(&made, "forward", &martin);
    input["middle"] = json!({ "extended": { "rate": "much" } });
    let answer = claire.send("POST", &here, input.clone()).await;
    let (status, at, _) = why(&answer);
    assert_eq!((status, at.as_str()), (422, "middle.extended.rate"));
    let shares = "/records/sales/share";
    assert_eq!(get(claire, shares).await["total"], 0);

    input["middle"] = json!({ "extended": { "rate": 5 } });
    let all = claire.ok("POST", &here, input).await;
    let middle = &all[0]["middle"];
    assert_eq!(middle["name"], "Durand · Martin");
    assert_eq!(middle["extended"]["rate"], 5);
    let then = chrono::Utc::now().to_rfc3339().replace('+', "%2B");
    let one = format!("{here}/{}", id(&all[0]));
    let now = claire
        .ok(
            "PUT",
            &one,
            json!({ "middle": { "extended": { "rate": 7 } } }),
        )
        .await;
    assert_eq!(now[0]["middle"]["extended"]["rate"], 7);
    let past = get(claire, &format!("{here}?at={then}")).await;
    assert_eq!(past[0]["middle"]["extended"]["rate"], 5);

    delete(claire, &one).await;
    assert_eq!(get(claire, shares).await["total"], 0);
    assert_eq!(
        get(claire, &format!("{shares}?archived=true")).await["total"],
        1
    );

    // An object of the program is never in the middle.
    let mut wrong = partner();
    wrong["middle"] = json!("contact");
    let answer = claire.send("POST", TYPES, wrong).await;
    assert_eq!(why(&answer), refusal(422, "middle", "middle_not_own"));
}

#[sqlx::test(migrations = false)]
async fn a_used_type_keeps_its_relations(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, ..) = in_production(&db).await;
    let claire = &norelia.client;
    let made = claire.ok("POST", TYPES, partner()).await;
    let one = format!("{TYPES}/{}", id(&made));
    let answer = claire.send("POST", TYPES, partner()).await;
    assert_eq!(
        why(&answer),
        refusal(409, "labels.en", "relation_type_exists")
    );
    // Never used, it can be between others.
    let other = kind(
        "Partner of",
        "Partner of",
        ["account", "contact"],
        ["many", "many"],
    );
    claire.ok("PUT", &one, update(other)).await;
    claire.ok("PUT", &one, update(partner())).await;

    let durand = claire.create("Durand", None).await;
    let here = of("account", &durand);
    for name in ["Martin", "Petit"] {
        let record = claire.create(name, None).await;
        claire
            .ok("POST", &here, relation(&made, "forward", &record))
            .await;
    }
    let other = kind(
        "Partner of",
        "Partner of",
        ["account", "contact"],
        ["many", "many"],
    );
    let answer = claire.send("PUT", &one, update(other)).await;
    assert_eq!(
        why(&answer),
        refusal(409, "target", "relation_objects_fixed")
    );
    let fewer = kind(
        "Partner of",
        "Partner of",
        ["account", "account"],
        ["many", "one"],
    );
    let answer = claire.send("PUT", &one, update(fewer)).await;
    assert_eq!(why(&answer), refusal(409, "targets", "several_relations"));
    assert_eq!(answer.1["error"]["count"], 1);
    // The other way around, each has one at most.
    let fewer = kind(
        "Partner of",
        "Partner of",
        ["account", "account"],
        ["one", "many"],
    );
    claire.ok("PUT", &one, update(fewer)).await;
    let answer = claire.send("DELETE", &one, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "relation_type_used"));

    claire
        .ok("POST", &format!("{one}/archive"), Value::Null)
        .await;
    assert_eq!(told(claire, &here).await.len(), 2);
    assert_eq!(get(claire, &format!("{here}/offered")).await, json!([]));
    let noir = claire.create("Noir", None).await;
    let answer = claire
        .send("POST", &here, relation(&made, "forward", &noir))
        .await;
    assert_eq!(why(&answer), refusal(409, "type", "relation_type_archived"));
    let shown = get(claire, TYPES).await;
    assert_eq!(shown["types"][0]["count"], 2);
    assert_eq!(shown["types"][0]["actions"][0]["key"], "restore");
    claire
        .ok("POST", &format!("{one}/restore"), Value::Null)
        .await;
    claire
        .ok("POST", &here, relation(&made, "forward", &noir))
        .await;

    // An archived record keeps its relations, and nobody changes them.
    claire
        .ok("POST", &format!("/accounts/{noir}/archive"), Value::Null)
        .await;
    let all = get(claire, &here).await;
    assert_eq!(all[2]["record"]["archived"], true);
    assert_eq!(all[2]["off"]["reason"], "related_record_archived");
    let answer = claire
        .send("DELETE", &format!("{here}/{}", id(&all[2])), Value::Null)
        .await;
    assert_eq!(why(&answer), refusal(409, "-", "related_record_archived"));
}

#[sqlx::test(migrations = false)]
async fn nobody_learns_of_a_record_that_they_do_not_see(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, ..) = in_production(&db).await;
    let claire = &norelia.client;
    let about = kind("About", "Has", ["account", DEAL], ["many", "many"]);
    let made = claire.ok("POST", TYPES, about).await;
    let durand = claire.create("Durand", None).await;
    let roof = record(claire, "Toiture").await;
    let here = of("account", &durand);
    claire
        .ok("POST", &here, relation(&made, "forward", id(&roof)))
        .await;

    let profiles = get(claire, "/profiles").await;
    let mut profiles = profiles.as_array().unwrap().iter();
    let profile = profiles.find(|one| one["name"] == "hugo").unwrap();
    let hugo = join(claire, "hugo", &profile["id"]).await;
    assert!(told(&hugo, &here).await.is_empty());
    assert_eq!(get(&hugo, &format!("{here}/offered")).await, json!([]));
    let history = get(&hugo, &format!("/accounts/{durand}/history")).await;
    assert_eq!(history.as_array().unwrap().len(), 1, "{history}");
    assert_eq!(
        hugo.status("GET", &of(DEAL, id(&roof)), Value::Null).await,
        403
    );
    // Nor do they set the types.
    let answer = hugo.send("POST", TYPES, partner()).await;
    assert_eq!(answer.0, 403);
    assert_eq!(
        get(&hugo, TYPES).await["add"]["off"]["reason"],
        "missing_permission"
    );
}

#[sqlx::test(migrations = false)]
async fn a_version_keeps_the_types_of_the_production(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = in_production(&db).await;
    let claire = &norelia.client;
    let made = claire.ok("POST", TYPES, partner()).await;
    let durand = claire.create("Durand", None).await;
    let martin = claire.create("Martin", None).await;
    let here = of("account", &durand);
    claire
        .ok("POST", &here, relation(&made, "forward", &martin))
        .await;

    // A copy is changed in a batch, and its types go with its version.
    open(&recette).await;
    let about = kind("About", "Has", ["account", DEAL], ["many", "many"]);
    recette.ok("POST", TYPES, about).await;
    // The same one as the production has.
    recette.ok("POST", TYPES, partner()).await;
    let version = ended_batch(&recette).await;
    let update = update_of(&copy);
    let shown = get(claire, &update).await;
    let replaced = shown["changes"].as_array().unwrap().iter();
    let replaced: Vec<_> = replaced.filter(|one| one["replaces"] == true).collect();
    assert_eq!(replaced.len(), 1, "{shown}");
    let input = json!({ "version": version, "choices": {} });
    claire.ok("POST", &update, input).await;
    let done = ended(claire).await;
    assert_eq!(done["update"]["failure"], Value::Null, "{done}");
    let types = get(claire, TYPES).await;
    assert_eq!(types["types"].as_array().unwrap().len(), 2, "{types}");
    assert_eq!(told(claire, &here).await.len(), 1);

    // The object goes away: so does what relates it, even added since in the production.
    let more = kind("Follows", "Followed by", [DEAL, DEAL], ["many", "many"]);
    let more = claire.ok("POST", TYPES, more).await;
    let (roof, wall) = (record(claire, "Toiture").await, record(claire, "Mur").await);
    claire
        .ok(
            "POST",
            &of(DEAL, id(&roof)),
            relation(&more, "forward", id(&wall)),
        )
        .await;
    open(&recette).await;
    delete(&recette, "/schemas/modules/sales/objects/deal").await;
    let version = ended_batch(&recette).await;
    let shown = get(claire, &update).await;
    assert!(
        lines(&shown).iter().any(|line| line.contains("Follows")),
        "{shown}"
    );
    let choices: serde_json::Map<_, _> = used(&shown)
        .into_iter()
        .map(|(_, _, id)| (id.as_str().unwrap().to_owned(), json!("erase")))
        .collect();
    let input = json!({ "version": version, "choices": choices });
    claire.ok("POST", &update, input).await;
    let done = ended(claire).await;
    assert_eq!(done["update"]["failure"], Value::Null, "{done}");
    let types = get(claire, TYPES).await;
    assert_eq!(types["types"].as_array().unwrap().len(), 1, "{types}");
    assert_eq!(told(claire, &here).await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn its_types_leave_with_the_module_and_come_back(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = in_production(&db).await;
    let claire = &norelia.client;
    let made = claire.ok("POST", TYPES, partner()).await;
    let durand = claire.create("Durand", None).await;
    let martin = claire.create("Martin", None).await;
    let here = of("account", &durand);
    claire
        .ok("POST", &here, relation(&made, "forward", &martin))
        .await;
    open(&recette).await;
    delete(&recette, &format!("{MODULES}/sales")).await;
    apply(&norelia, &copy, &recette, "keep").await;
    assert!(told(claire, &here).await.is_empty());
    assert_eq!(get(claire, "/accounts").await["total"], 2);
    open(&recette).await;
    recette
        .ok("POST", &format!("{SALES}/restore"), Value::Null)
        .await;
    apply(&norelia, &copy, &recette, "keep").await;
    assert_eq!(told(claire, &here).await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn programs_relate_records_as_people_do(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, ..) = in_production(&db).await;
    let claire = &norelia.client;
    let durand = claire.create("Durand", None).await;
    let actions = format!("/views/account/records/{durand}/actions");
    let keys = |all: Value| -> Vec<String> {
        let all = all.as_array().unwrap().clone().into_iter();
        let keys = all.map(|one| one["key"].as_str().unwrap().to_owned());
        keys.filter(|key| key.ends_with("_relation")).collect()
    };
    assert!(keys(get(claire, &actions).await).is_empty());
    let mut brought = kind(
        "Brought by",
        "Brought",
        ["account", "account"],
        ["many", "many"],
    );
    brought["middle"] = json!("m_sales:share");
    let made = claire.ok("POST", TYPES, brought).await;
    assert_eq!(keys(get(claire, &actions).await), ["add_relation"]);
    let martin = claire.create("Martin", None).await;
    claire
        .ok(
            "POST",
            &of("account", &durand),
            relation(&made, "forward", &martin),
        )
        .await;
    assert_eq!(
        keys(get(claire, &actions).await),
        ["add_relation", "edit_relation", "remove_relation"]
    );
}
