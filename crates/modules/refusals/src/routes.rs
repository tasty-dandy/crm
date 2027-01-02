use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, put};
use crm_kernel::actions::Action;
use crm_kernel::culture::{Labels, Names};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::parameters::{Parameter, ParameterGroup};
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx, settings_lock};
use crm_schemas::WRITE;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::asked::{self, Offer};
use crate::model::{Rule, RuleInput, RuleUpdate};
use crate::store;

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/rules", get(rules).post(create))
        .route("/rules/form", get(new_form))
        .route("/rules/{id}", put(update).delete(delete))
        .route("/rules/{id}/form", get(form))
}

/// What can be done with a rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RefusalRuleAction {
    Add,
    Update,
    Delete,
}

type Told = Action<RefusalRuleAction>;

impl RefusalRuleAction {
    const fn names(self) -> Names {
        match self {
            Self::Add => Names::new(
                "Ajouter une règle",
                "Add a rule",
                "Añadir una regla",
                "Regel hinzufügen",
                "Aggiungi una regola",
            ),
            Self::Update => Names::new("Modifier", "Change", "Modificar", "Ändern", "Modifica"),
            Self::Delete => Names::new("Supprimer", "Delete", "Eliminar", "Löschen", "Elimina"),
        }
    }

    fn told(self, off: Option<&Error>) -> Told {
        Action::new(self, self.names(), off)
    }
}

/// What would refuse to change the rules now, to tell it before anyone tries.
async fn lock(tx: &mut TenantTx) -> Result<Option<Error>> {
    Ok(match tx.context().require(WRITE).err() {
        None => settings_lock(tx).await?.any,
        refused => refused,
    })
}

/// A rule, for the screens.
#[derive(Serialize, TS)]
#[ts(export, rename = "RefusalRuleDetail")]
struct Detail {
    #[serde(flatten)]
    rule: Rule,
    /// Name of its action. None if it is no longer there.
    action_names: Option<Labels>,
    /// The same for its guard.
    guard_labels: Option<Labels>,
    /// Something that it relies on is no longer there: it needs fixing.
    broken: bool,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "RefusalRules")]
struct Rules {
    rules: Vec<Detail>,
    add: Told,
}

/// Everyone knows of them, as of the fields.
async fn rules(State(db): State<Db>, ctx: Context) -> Result<Json<Rules>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let lock = lock(&mut tx).await?;
    let all = store::all(&mut tx).await?;
    let guards = match all.is_empty() {
        true => Vec::new(),
        false => crm_guards::all(&mut tx).await?,
    };
    let mut rules = Vec::with_capacity(all.len());
    let mut here: Option<(String, Offer)> = None;
    for rule in all {
        if !matches!(&here, Some((object, _)) if *object == rule.object) {
            let record = store::record(&mut tx, &rule.object).await?;
            here = Some((rule.object.clone(), Offer::of(&mut tx, &record).await?));
        }
        let Some((_, offer)) = &here else { continue };
        let action = offer.actions.iter().find(|(key, _)| *key == rule.action);
        let guard = guards.iter().find(|guard| guard.key == rule.guard);
        rules.push(Detail {
            action_names: action.map(|(_, names)| names.clone()),
            guard_labels: guard.map(|guard| guard.labels.clone()),
            broken: !store::is_sound(&rule, &guards, offer),
            rule,
        });
    }
    Ok(Json(Rules {
        rules,
        add: RefusalRuleAction::Add.told(lock.as_ref()),
    }))
}

/// What a rule asks for, and what can be done with it.
#[derive(Serialize, TS)]
#[ts(export, rename = "RefusalRuleForm")]
struct Form {
    /// To add it, or to change it.
    action: Told,
    /// None for a new one.
    delete: Option<Told>,
    groups: Vec<ParameterGroup>,
    parameters: Vec<Parameter>,
    /// The fields that make it refuse, and that nobody could correct any more with what is
    /// chosen so far.
    stuck: Vec<Labels>,
}

/// What is chosen so far.
#[derive(Deserialize)]
struct Chosen {
    action: Option<String>,
    /// Separated by commas.
    fields: Option<String>,
    guard: Option<String>,
}

#[derive(Deserialize)]
struct NewQuery {
    object: String,
    action: Option<String>,
    fields: Option<String>,
    guard: Option<String>,
}

async fn form_of(
    tx: &mut TenantTx,
    object: &str,
    new: bool,
    chosen: &Chosen,
) -> Result<Json<Form>> {
    let record = store::record(tx, object).await?;
    let offer = Offer::of(tx, &record).await?;
    let lock = lock(tx).await?;
    let action = chosen.action.as_deref();
    let parameters = asked::parameters(tx, object, &offer, action, new).await?;
    let fields = chosen.fields.iter().flat_map(|all| all.split(','));
    let fields: Vec<_> = fields
        .filter(|field| !field.is_empty())
        .map(str::to_owned)
        .collect();
    let guards = crm_guards::all(tx).await?;
    let guard = guards
        .iter()
        .find(|guard| Some(&guard.key) == chosen.guard.as_ref() && guard.object == object);
    Ok(Json(Form {
        action: match new {
            true => RefusalRuleAction::Add.told(lock.as_ref()),
            false => RefusalRuleAction::Update.told(lock.as_ref()),
        },
        delete: (!new).then(|| RefusalRuleAction::Delete.told(lock.as_ref())),
        groups: asked::groups(&parameters),
        parameters,
        stuck: guard.map_or_else(Vec::new, |guard| {
            asked::stuck(&offer, action, &fields, guard)
        }),
    }))
}

async fn new_form(
    State(db): State<Db>,
    ctx: Context,
    Query(query): Query<NewQuery>,
) -> Result<Json<Form>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let chosen = Chosen {
        action: query.action,
        fields: query.fields,
        guard: query.guard,
    };
    form_of(&mut tx, &query.object, true, &chosen).await
}

/// Without anything chosen, as the rule is.
async fn form(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(chosen): Query<Chosen>,
) -> Result<Json<Form>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let rule = store::get(&mut tx, id).await?;
    let chosen = match chosen.action {
        Some(_) => chosen,
        None => Chosen {
            action: Some(rule.action),
            fields: Some(rule.fields.join(",")),
            guard: Some(rule.guard),
        },
    };
    form_of(&mut tx, &rule.object, false, &chosen).await
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<RuleInput>,
) -> Result<(StatusCode, Json<Rule>)> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let created = store::create(&mut tx, input).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(created)))
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<RuleUpdate>,
) -> Result<Json<Rule>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let saved = store::update(&mut tx, id, input).await?;
    tx.commit().await?;
    Ok(Json(saved))
}

async fn delete(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    store::delete(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
