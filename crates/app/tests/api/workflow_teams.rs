//! Records that go to someone of a team: in turn, or to whoever has the fewest.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join;
use crate::batches::open;
use crate::common::{Client, db, inside};
use crate::modules::why;
use crate::objects::{close, field, id, schema_of};
use crate::workflow_actions::{
    SUPPORT, TICKET, TICKETS, account, at, button, constant, create, detail, labels, link, made,
    passages, press, ready, settle, step,
};

/// Ana, Bob and Cyd, who see the accounts, and their team.
struct Sales {
    team: String,
    people: Vec<(String, Client)>,
}

impl Sales {
    async fn new(claire: &Client) -> Self {
        let role = json!({ "name": "Ventes", "permissions": ["accounts.write"] });
        let role = claire.ok("POST", "/roles", role).await;
        let team = claire.ok("POST", "/teams", labels_of("Ventes")).await;
        let profile = json!({ "name": "Ventes", "role_id": role["id"], "team_id": team["id"] });
        let profile = claire.ok("POST", "/profiles", profile).await;
        let mut people = Vec::new();
        for name in ["ana", "bob", "cyd"] {
            let client = join(claire, name, &profile["id"]).await;
            people.push((person(claire, name).await, client));
        }
        let team = id(&team).to_owned();
        Self { team, people }
    }

    fn id(&self, rank: usize) -> &str {
        &self.people[rank].0
    }

    /// Names of those who have these accounts.
    async fn owners(&self, client: &Client, accounts: &[String]) -> String {
        let mut owners = String::new();
        for account in accounts {
            let owner = owner(client, account).await;
            let rank = self.people.iter().position(|(id, _)| owner == **id);
            owners.push(rank.map_or('-', |rank| ['a', 'b', 'c'][rank]));
        }
        owners
    }
}

fn labels_of(name: &str) -> Value {
    json!({ "name": name })
}

async fn person(client: &Client, name: &str) -> String {
    let members = client.ok("GET", "/users", Value::Null).await;
    let mut members = members.as_array().unwrap().iter();
    id(members.find(|one| one["name"] == name).unwrap()).to_owned()
}

async fn owner(client: &Client, account: &str) -> Value {
    let path = format!("/accounts/{account}");
    client.ok("GET", &path, Value::Null).await["assigned_user_id"].clone()
}

async fn away(client: &Client, person: &str, until: Value) -> (StatusCode, Value) {
    let path = format!("/users/{person}/absence");
    client.send("PUT", &path, json!({ "until": until })).await
}

fn someone(team: &str, more: Value) -> Value {
    let mut fill = json!({ "mode": "team", "team": team, "way": "turn", "guard": null,
                           "most": null, "otherwise": null });
    let more = more.as_object().unwrap().clone();
    fill.as_object_mut().unwrap().extend(more);
    fill
}

fn assign(someone: Value) -> Value {
    json!({ "key": "assign", "service": "crm:assign_owner", "context": { "object": "account" },
            "values": { "record": link("record"), "user": someone } })
}

/// The actions are done as soon as the account is there.
fn sharing(actions: Value) -> Value {
    let mut first = step("first", "À traiter", json!([button("Finir", "done")]));
    first["actions"] = actions;
    json!({ "key": "sharing", "labels": labels("Répartition"), "object": "account",
        "definition": { "starts": [{ "event": "account.created" }],
                        "steps": [first, step("done", "Fini", json!([]))] } })
}

async fn accounts(db: &crm_kernel::Db, client: &Client, count: usize) -> Vec<String> {
    let mut all = Vec::new();
    for rank in 0..count {
        all.push(account(client, &format!("Compte {rank}"), None).await);
        // One after the other.
        settle(db).await;
    }
    all
}

/// What the history of an account says of how someone was chosen.
async fn chosen(client: &Client, account: &str) -> Value {
    let told = passages(client, &format!("/accounts/{account}")).await;
    told.last().unwrap().1["chosen"][0].clone()
}

#[sqlx::test(migrations = false)]
async fn each_one_receives_in_turn(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let sales = Sales::new(&recette).await;
    let workflow = sharing(json!([assign(someone(&sales.team, json!({})))]));
    recette.ok("POST", SUPPORT, workflow).await;
    close(&recette).await;
    let company = inside(&pool, "Recette").await;

    let first = accounts(&db, &recette, 4).await;
    assert_eq!(sales.owners(&recette, &first).await, "abca");
    let told = chosen(&recette, &first[1]).await;
    let expected = json!({ "field": told["field"], "team": "Ventes", "way": "turn",
                           "person": sales.id(1) });
    assert_eq!(told, expected);
    assert_eq!(told["field"]["fr"], "Responsable");

    // Bob is away: what he has stays his. Once the day is over he receives some again.
    let (bob, his) = &sales.people[1];
    let answer = away(his, bob, json!("2999-01-11")).await;
    assert_eq!(answer.0, StatusCode::OK, "{}", answer.1);
    let then = accounts(&db, &recette, 3).await;
    assert_eq!(sales.owners(&recette, &then).await, "cac");
    assert_eq!(sales.owners(&recette, &first).await, "abca");
    let sql = format!(
        "ALTER TABLE kernel.members DISABLE TRIGGER USER;
         UPDATE kernel.members SET away_until = current_date - 2 WHERE user_id = '{bob}';
         ALTER TABLE kernel.members ENABLE TRIGGER USER;"
    );
    let sql = sqlx::raw_sql(sqlx::AssertSqlSafe(sql));
    sql.execute(&company).await.unwrap();
    let then = accounts(&db, &recette, 2).await;
    assert_eq!(sales.owners(&recette, &then).await, "ba");

    // So is someone whose access was closed.
    let path = format!("/users/{bob}");
    recette.ok("DELETE", &path, Value::Null).await;
    let then = accounts(&db, &recette, 3).await;
    assert_eq!(sales.owners(&recette, &then).await, "cac");
}

#[sqlx::test(migrations = false)]
async fn whoever_has_the_fewest_receives_it(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let sales = Sales::new(&recette).await;
    let more = json!({ "way": "least", "guard": "client", "most": 2 });
    let workflow = sharing(json!([assign(someone(&sales.team, more))]));
    recette.ok("POST", SUPPORT, workflow).await;
    close(&recette).await;
    let customer = async |owner: &str, name: &str| {
        let account = json!({ "name": name, "status": "customer", "assigned_user_id": owner });
        let made = recette.ok("POST", "/accounts", account).await;
        id(&made).to_owned()
    };
    // These are given by hand, and the workflow gives them again: only the count matters.
    let one = customer(sales.id(0), "Un").await;
    settle(&db).await;
    assert_eq!(
        sales.owners(&recette, std::slice::from_ref(&one)).await,
        "b"
    );

    // Two customers for Bob, one for Ana: Cyd, then whoever's turn it is.
    let (two, three) = (
        customer(sales.id(1), "Deux").await,
        customer(sales.id(0), "Trois").await,
    );
    settle(&db).await;
    let owners = sales.owners(&recette, &[one, two, three]).await;
    let mut sorted: Vec<_> = owners.chars().collect();
    sorted.sort_unstable();
    assert_eq!(sorted, ['a', 'b', 'c'], "{owners}");

    // A prospect counts for nobody: the turn decides, and the history gives the count.
    let prospects = accounts(&db, &recette, 3).await;
    let mut all: Vec<_> = (sales.owners(&recette, &prospects).await.chars()).collect();
    all.sort_unstable();
    assert_eq!(all, ['a', 'b', 'c']);
    let told = chosen(&recette, &prospects[0]).await;
    assert_eq!(told["count"], 1);
    assert_eq!(told["guard"]["fr"], "Client");

    // Three more, and everyone is full: nobody receives the next one.
    for name in ["Quatre", "Cinq", "Six"] {
        customer(sales.id(0), name).await;
        settle(&db).await;
    }
    let last = accounts(&db, &recette, 1).await;
    assert_eq!(sales.owners(&recette, &last).await, "-");
    let told = chosen(&recette, &last[0]).await;
    assert_eq!(told["person"], Value::Null);
    let passed = json!({ "away": 0, "full": 3, "barred": 0 });
    assert_eq!(told["passed_over"], passed);
}

#[sqlx::test(migrations = false)]
async fn when_nobody_is_free(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let sales = Sales::new(&recette).await;
    // Those of this team cannot see the accounts.
    let role = json!({ "name": "Rien", "permissions": [] });
    let role = recette.ok("POST", "/roles", role).await;
    let blind = recette.ok("POST", "/teams", labels_of("Stock")).await;
    let profile = json!({ "name": "Stock", "role_id": role["id"], "team_id": blind["id"] });
    let profile = recette.ok("POST", "/profiles", profile).await;
    join(&recette, "dan", &profile["id"]).await;
    let workflow = sharing(json!([assign(someone(id(&blind), json!({})))]));
    let workflow = recette.ok("POST", SUPPORT, workflow).await;
    close(&recette).await;

    let first = accounts(&db, &recette, 1).await;
    assert_eq!(at(&recette, &first[0]).await, "first");
    assert_eq!(owner(&recette, &first[0]).await, Value::Null);
    let told = chosen(&recette, &first[0]).await;
    assert_eq!(told["passed_over"]["barred"], 1, "{told}");

    // Someone was foreseen, but for when they are away too.
    open(&recette).await;
    let more = json!({ "otherwise": sales.id(2) });
    let mut changed = sharing(json!([assign(someone(id(&blind), more))]));
    changed.as_object_mut().unwrap().remove("key");
    changed.as_object_mut().unwrap().remove("object");
    changed["version"] = workflow["version"].clone();
    let path = format!("{SUPPORT}/sharing");
    recette.ok("PUT", &path, changed).await;
    close(&recette).await;
    let then = accounts(&db, &recette, 1).await;
    assert_eq!(sales.owners(&recette, &then).await, "c");
    assert_eq!(chosen(&recette, &then[0]).await["by_default"], true);
    away(&recette, sales.id(2), json!("2999-01-11")).await;
    let then = accounts(&db, &recette, 1).await;
    assert_eq!(sales.owners(&recette, &then).await, "-");
}

#[sqlx::test(migrations = false)]
async fn a_new_record_goes_to_someone_and_a_refusal_counts_for_nothing(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let sales = Sales::new(&recette).await;
    let tickets = schema_of(&recette, "m_support.ticket").await;
    let mut seller = field("seller", "Vendeur", "link");
    seller["target"] = json!("user");
    seller["required"] = json!(true);
    recette.ok("POST", &tickets, seller).await;
    let role = json!({ "name": "Ventes et tickets",
                       "permissions": ["accounts.write", "m_support:ticket.write"] });
    let role = recette.ok("POST", "/roles", role).await;
    let seller = someone(&sales.team, json!({}));
    // Nobody of the team sees the tickets: a required field stops it all.
    let make = |folder: Value| {
        let values = json!({ "extended.folder": folder, "extended.seller": seller });
        create("call", TICKET, "Appeler", values)
    };
    let source = json!({ "mode": "copy", "source": "record.extended.folder" });
    let mut workflow = sharing(json!([]));
    workflow["definition"]["steps"][1]["actions"] = json!([make(source)]);
    recette.ok("POST", SUPPORT, workflow).await;
    close(&recette).await;
    let acme = account(&recette, "ACME", Some("D-1")).await;
    let quai = account(&recette, "Quai", None).await;
    settle(&db).await;
    let answer = press(&recette, &acme, 0).await;
    assert!(answer.1.to_string().contains("nobody_free"), "{answer:?}");

    let profiles = recette.ok("GET", "/profiles", Value::Null).await;
    let mut profiles = profiles.as_array().unwrap().iter();
    let profile = profiles.find(|one| one["name"] == "Ventes").unwrap();
    let input = json!({ "name": "Ventes", "role_id": role["id"], "team_id": sales.team });
    let path = format!("/profiles/{}", id(profile));
    open(&recette).await;
    recette.ok("PUT", &path, input).await;
    close(&recette).await;

    // The ticket of Quai has no folder: refused after the choice, which counts for nothing.
    let answer = press(&recette, &quai, 0).await;
    assert_ne!(answer.0, StatusCode::NO_CONTENT, "{answer:?}");
    let answer = press(&recette, &acme, 0).await;
    assert_eq!(answer.0, StatusCode::NO_CONTENT, "{answer:?}");
    let ticket = made(&recette, TICKETS).await.remove(0);
    let ticket = detail(&recette, TICKETS, &ticket).await;
    assert_eq!(ticket["extended"]["seller"], sales.id(0));
    let told = passages(&recette, &format!("/accounts/{acme}")).await;
    assert_eq!(told[0].1["chosen"][0]["field"]["fr"], "Vendeur");
}

#[sqlx::test(migrations = false)]
async fn many_at_once_are_well_shared(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let sales = Sales::new(&recette).await;
    let mut workflow = sharing(json!([]));
    let action = assign(someone(&sales.team, json!({})));
    workflow["definition"]["steps"][1]["actions"] = json!([action]);
    recette.ok("POST", SUPPORT, workflow).await;
    close(&recette).await;
    let mut all = Vec::new();
    for rank in 0..18 {
        all.push(account(&recette, &format!("Compte {rank}"), None).await);
    }
    settle(&db).await;
    let pressed = all.iter().map(|account| press(&recette, account, 0));
    for answer in futures_util::future::join_all(pressed).await {
        assert_eq!(answer.0, StatusCode::NO_CONTENT, "{answer:?}");
    }
    let owners = sales.owners(&recette, &all).await;
    for one in ['a', 'b', 'c'] {
        assert_eq!(owners.matches(one).count(), 6, "{owners}");
    }
}

#[sqlx::test(migrations = false)]
async fn a_guard_keeps_the_person_who_is_there_and_an_automation_does_the_same(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let sales = Sales::new(&recette).await;
    let free = json!({ "type": "field", "field": "assigned_user_id", "is": "empty" });
    let guard = json!({ "labels": labels("Libre"), "object": "account",
        "definition": { "matching": "all", "conditions": [free] } });
    let guard = recette.ok("POST", "/guards", guard).await;
    let mut action = assign(someone(&sales.team, json!({})));
    action["guard"] = guard["key"].clone();
    recette.ok("POST", SUPPORT, sharing(json!([action]))).await;
    let make = create(
        "ticket",
        TICKET,
        "Appeler",
        json!({ "extended.folder": constant(json!("D-1")),
                "assigned_user_id": someone(&sales.team, json!({ "otherwise": sales.id(0) })) }),
    );
    let automation = json!({ "key": "mine", "labels": labels("Tickets"), "object": "account",
        "definition": { "starts": [{ "event": "account.created" }], "boxes": [make] } });
    recette
        .ok("POST", "/workflows/module-automations/support", automation)
        .await;
    close(&recette).await;

    let account = json!({ "name": "Pris", "status": "prospect", "assigned_user_id": sales.id(2) });
    let taken = recette.ok("POST", "/accounts", account).await;
    let taken = id(&taken).to_owned();
    settle(&db).await;
    settle(&db).await;
    assert_eq!(owner(&recette, &taken).await, sales.id(2));
    assert_eq!(chosen(&recette, &taken).await, Value::Null);
    let ticket = made(&recette, TICKETS).await.remove(0);
    let ticket = detail(&recette, TICKETS, &ticket).await;
    assert_eq!(ticket["assigned_user_id"], Value::Null, "{ticket}");
    let path = format!("/workflows/automation-runs/account/{taken}");
    let shown = recette.ok("GET", &path, Value::Null).await;
    assert!(shown.to_string().contains("passed_over"), "{shown}");
}

#[sqlx::test(migrations = false)]
async fn the_settings_show_who_is_next_and_refuse_what_is_not_there(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let sales = Sales::new(&recette).await;
    let nobody = "01890000-0000-7000-8000-000000000000";
    for (fill, expected) in [
        (someone(nobody, json!({})), "unknown_team"),
        (
            someone(&sales.team, json!({ "otherwise": nobody })),
            "unknown_member",
        ),
        (someone(&sales.team, json!({ "most": 0 })), "required"),
        (
            someone(&sales.team, json!({ "guard": "absent" })),
            "unknown_guard",
        ),
    ] {
        let answer = recette
            .send("POST", SUPPORT, sharing(json!([assign(fill)])))
            .await;
        assert_eq!(why(&answer).0, 422, "{answer:?}");
        assert!(answer.1.to_string().contains(expected), "{answer:?}");
    }
    let workflow = sharing(json!([assign(someone(&sales.team, json!({})))]));
    recette.ok("POST", SUPPORT, workflow).await;
    let query = "object=account&field=assigned_user_id&way=turn&most=5";
    let path = format!("/workflows/turns/{}?{query}", sales.team);
    let shown = recette.ok("GET", &path, Value::Null).await;
    let next = |shown: &Value| {
        let mut all = shown.as_array().unwrap().iter();
        all.find(|one| one["next"] == true).unwrap()["name"].clone()
    };
    assert_eq!(next(&shown), "ana");
    assert_eq!(shown[0]["count"], 0);
    assert_eq!(shown[0]["received_at"], Value::Null);
    let (_, ana) = &sales.people[0];
    assert_eq!(ana.status("GET", &path, Value::Null).await, 403);
    close(&recette).await;
    accounts(&db, &recette, 1).await;
    let shown = recette.ok("GET", &path, Value::Null).await;
    assert_eq!(next(&shown), "bob");
    assert_eq!(shown[0]["count"], 1);

    // The team goes away: the workflow is told to be unsound.
    open(&recette).await;
    let path = format!("/teams/{}", sales.team);
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert!(answer.1.to_string().contains("Répartition"), "{answer:?}");
}

#[sqlx::test(migrations = false)]
async fn an_absence_is_told_by_the_person_or_who_manages_them(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let sales = Sales::new(&recette).await;
    let (ana, her) = &sales.people[0];
    let bob = sales.id(1);

    let answer = away(her, ana, json!("2020-01-01")).await;
    assert_eq!(why(&answer).0, 422);
    assert!(answer.1.to_string().contains("absence_over"), "{answer:?}");
    assert_eq!(away(her, bob, json!("2999-01-11")).await.0, 403);
    let shown = away(her, ana, json!("2999-01-11")).await.1;
    assert_eq!(shown["away_until"], "2999-01-11");
    let shown = away(&recette, bob, json!("2999-01-12")).await.1;
    assert_eq!(shown["away_until"], "2999-01-12");

    let members = her.ok("GET", "/users", Value::Null).await;
    for member in members.as_array().unwrap() {
        let can = member["set_absence"]["key"] == "set_absence";
        assert_eq!(can, id(member) == ana, "{member}");
    }
    close(&recette).await;
    // She still comes in, and can be given records by hand.
    let account = json!({ "name": "Main", "status": "prospect", "assigned_user_id": ana });
    her.ok("POST", "/accounts", account).await;
    let shown = away(&recette, ana, Value::Null).await.1;
    assert_eq!(shown["away_until"], Value::Null);
}
