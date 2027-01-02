//! How long the records of an object of the tenant are kept: a setting of the object, that
//! goes where its module goes. When they leave, and who is told, is up to
//! [`crm_kernel::retention`]. What leaving does to them is up to whoever has the records.

use std::collections::{HashMap, HashSet};

use axum::Router;
use axum::extract::State;
use axum::routing::get;
use chrono::{DateTime, Duration, Utc};
use crm_kernel::culture::{self, Labels, Names};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterKind};
use crm_kernel::retention::leaving::{self, Kept, NOTICE_DAYS, Since};
use crm_kernel::retention::{self, Sooner, YEARS};
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{Context, Db, Error, OWN_PREFIX, Permission, Result, SettingsState, TenantTx};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::linked::Linked;
use crate::links::FIELD;
use crate::objects::OBJECT;
use crate::own::{self, Object, Own};
use crate::structure::Properties;
use crate::{Field, FieldType, Reason, Table, WRITE, linked, links, personal, store};

/// Key of its group, in the grid of an object.
pub const RETENTION: &str = "retention";
pub const YEARS_KEY: &str = "retention_years";
pub const FROM_KEY: &str = "retention_from";

/// They stay for ever.
const NO_LIMIT: &str = "none";
const LAST_ACTIVITY: &str = "last_activity";
/// Before the key of a field, as in the rules that compare them.
const EXTENDED: &str = "extended.";

pub fn routes() -> Router<Db> {
    Router::new().route("/modules/{module}/objects/{key}/retention", get(foreseen))
}

/// What was chosen for an object.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Chosen {
    pub years: Option<i32>,
    /// `extended.` then the key of a date. None: since the last activity.
    pub from: Option<String>,
}

impl Chosen {
    pub fn of(object: &Object) -> Self {
        Self {
            years: object.retention_years,
            from: object.retention_from.clone(),
        }
    }

    /// Refuses a date that is not one of the object. Without a duration, nothing is counted.
    pub async fn validated(self, tx: &mut TenantTx, object: &Object) -> Result<Self> {
        let Some(years) = self.years else {
            return Ok(Self::default());
        };
        retention::check(years).map_err(|error| error.on(YEARS_KEY))?;
        if let Some(from) = &self.from {
            let properties = store::properties(tx).await?;
            let table = object.table().unwrap_or_default();
            if date(&properties, &table, from).is_none() {
                let object = object.plurals.clone();
                let error = Error::invalid(Reason::RetentionDateMissing { object });
                return Err(error.on(FROM_KEY));
            }
        }
        Ok(self)
    }
}

fn can_be(field: &Field) -> bool {
    field.field_type == FieldType::Date && !field.multiple && field.archived_at.is_none()
}

/// The dates of an object that a duration can be counted from.
fn dates<'a>(properties: &'a Properties, target: &str) -> Vec<&'a Field> {
    let mut schemas = properties.schemas.iter();
    let Some(schema) = schemas.find(|one| one.target.as_deref() == Some(target)) else {
        return Vec::new();
    };
    let fields = properties.fields.iter();
    let mut fields: Vec<_> = fields
        .filter(|field| field.schema_id == schema.id && can_be(field))
        .collect();
    fields.sort_by_key(|field| (field.position, field.id));
    fields
}

/// The one called so: `extended.end_date`.
fn date<'a>(properties: &'a Properties, target: &str, from: &str) -> Option<&'a Field> {
    let key = from.strip_prefix(EXTENDED)?;
    let mut all = dates(properties, target).into_iter();
    all.find(|field| field.key == key)
}

/// Refuses settings where the date that a duration is counted from is not there.
pub fn check(settings: &SettingsState) -> Result<()> {
    let properties = Properties::of(settings);
    for object in own::rows(settings) {
        let (Some(from), Some(table)) = (&object.retention_from, object.table()) else {
            continue;
        };
        if date(&properties, &table, from).is_none() {
            return Err(Error::conflict(Reason::RetentionDateMissing {
                object: object.plurals,
            }));
        }
    }
    Ok(())
}

/// The object whose duration is counted from a field.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    if setting.kind != FIELD {
        return Ok(Vec::new());
    }
    let from = format!("{EXTENDED}{}", setting.key);
    let all = own::find_every(tx).await?.into_iter();
    let all = all.filter(|one| {
        one.retention_from.as_ref() == Some(&from) && one.table().as_deref() == Some(setting.within)
    });
    Ok(all
        .map(|one| Usage {
            object: OBJECT.name,
            id: one.id,
            labels: one.plurals,
        })
        .collect())
}

/// What is known of the settings, to tell how each object is kept.
struct Book {
    objects: Vec<Object>,
    /// Those that are not archived, by the names of their tables.
    present: HashSet<String>,
    linked: Vec<Linked>,
    /// The same for the linked tables.
    linked_present: HashSet<String>,
    properties: Properties,
    /// Supplied fields that the tenant says are about people: table and key.
    told: HashSet<(String, String)>,
    /// Tables of the program, by their names in the schemas.
    program: HashMap<&'static str, &'static str>,
}

impl Book {
    async fn read(tx: &mut TenantTx) -> Result<Self> {
        let objects = own::find_every(tx).await?;
        let present = own::find_all(tx).await?;
        let linked_present = linked::find_all(tx).await?;
        let records = tx.records().await?;
        Ok(Self {
            objects,
            present: present.iter().filter_map(Object::table).collect(),
            linked: linked::find_every(tx).await?,
            linked_present: linked_present.iter().filter_map(Linked::table).collect(),
            properties: store::properties(tx).await?,
            told: personal::told(tx).await?,
            program: links::tables_by_target(&records),
        })
    }

    fn fields_of(&self, table: &Table) -> Vec<&Field> {
        let root = self.properties.root(table);
        root.map_or(Vec::new(), |root| self.properties.fields_of(root.schema))
    }

    fn kept(&self, object: &Object, own: &'static Own) -> Result<Kept> {
        let linked = linked::tell(&self.linked, &[&own.table], culture::Language::En);
        let mut tables = vec![(&own.table, true)];
        tables.extend(
            linked
                .iter()
                .map(|one| (&one.table, self.linked_present.contains(one.table.name))),
        );
        let (mut personal, mut empties) = (0, false);
        for key in own.object.object.fields {
            if self
                .told
                .contains(&(own.table.name.to_owned(), key.key.to_owned()))
            {
                personal += 1;
                empties = true;
            }
        }
        let (mut emails, mut phones) = (Vec::new(), Vec::new());
        said_in(
            &format!("SELECT id AS record_id, name AS v FROM {}", own.table.name),
            (&mut emails, &mut phones),
        );
        for (table, is_there) in tables {
            for field in self.fields_of(table) {
                if personal::tells(&self.properties.fields, field) {
                    empties = true;
                    if is_there && field.archived_at.is_none() {
                        personal += 1;
                    }
                }
            }
            for values in self.properties.texts(table) {
                said_in(&values, (&mut emails, &mut phones));
            }
        }
        let [.., kept] = own.object.object.events else {
            return Err(Error::Internal("an object without its events".to_owned()));
        };
        let chosen = Chosen::of(object);
        let since = match &chosen.from {
            None => Some(Since::Activity),
            Some(from) => self.since(&own.table, from),
        };
        Ok(Kept {
            object: &own.object.object,
            names: object.plurals.clone(),
            // Without its date, nothing tells when they leave: they stay.
            years: chosen.years.filter(|_| since.is_some()),
            since: since.unwrap_or(Since::Activity),
            own_date: "created_at",
            personal,
            empties,
            archived: !self.present.contains(own.table.name),
            // Those that come with a module belong to it.
            but: Some(
                "NOT EXISTS (SELECT FROM schemas.reference come WHERE come.record_id = c.id)",
            ),
            leading: self.leading_to(own.table.target),
            emails,
            phones,
            kept: *kept,
        })
    }

    fn since(&self, table: &Table, from: &str) -> Option<Since> {
        let field = date(&self.properties, table.target, from)?;
        Some(Since::Date {
            column: field.column_name.clone()?,
            names: field.labels.clone(),
        })
    }

    /// The tables with a link to these records, however deep: what is in their history says
    /// where it leads.
    fn leading_to(&self, target: &str) -> Vec<(&'static str, Option<String>)> {
        let fields = self.properties.fields.iter();
        let mut schemas: HashSet<_> = fields
            .filter(|field| field.target.as_deref() == Some(target))
            .map(|field| field.schema_id)
            .collect();
        loop {
            let fields = self.properties.fields.iter();
            let around: Vec<_> = fields
                .filter(|field| {
                    field
                        .nested_schema_id
                        .is_some_and(|one| schemas.contains(&one))
                        && !schemas.contains(&field.schema_id)
                })
                .map(|field| field.schema_id)
                .collect();
            if around.is_empty() {
                break;
            }
            schemas.extend(around);
        }
        let holders = self.properties.schemas.iter();
        let targets = holders.filter(|schema| schemas.contains(&schema.id));
        let tables = targets.filter_map(|schema| {
            let target = schema.target.as_deref()?;
            let own = target.starts_with(OWN_PREFIX) && target.contains('.');
            match own {
                true => Some(linked::lasting_name(target.to_owned())),
                false => self.program.get(target).copied(),
            }
        });
        let mut tables: Vec<_> = tables.map(|table| (table, None)).collect();
        tables.sort_unstable();
        tables
    }
}

/// Queries for the e-mails and the phones among some values, `v`, each with its `record_id`.
/// They have to find the same as `emails_in` and `phone_mark`. A short number is anything.
fn said_in(values: &str, (emails, phones): (&mut Vec<String>, &mut Vec<String>)) {
    emails.push(format!(
        "SELECT s.record_id, btrim(m.found[1], '.') AS said FROM ({values}) s,
             regexp_matches(lower(s.v), '[[:alnum:]._%+@-]*@[[:alnum:]._%+@-]*', 'g') m (found)
         WHERE strpos(s.v, '@') > 0"
    ));
    phones.push(format!(
        r"SELECT s.record_id, kernel.phone_mark(s.v) AS said FROM ({values}) s
         WHERE s.v ~ '^[^[:alpha:]]{{9,30}}$'
             AND length(regexp_replace(s.v, '\D', '', 'g')) BETWEEN 9 AND 15"
    ));
}

/// Every object that the tenant made, archived ones included, and how its records leave.
pub async fn kept(tx: &mut TenantTx) -> Result<Vec<Kept>> {
    let book = Book::read(tx).await?;
    let reference = culture::reference(tx).await?.language();
    let all = book.objects.iter();
    all.filter_map(|object| Some((object, object.told(reference)?)))
        .map(|(object, own)| book.kept(object, own))
        .collect()
}

/// One of them, as the program knows it. None if it is not one of the tenant.
pub async fn ever(tx: &mut TenantTx, object: &str) -> Result<Option<&'static Own>> {
    if !object.starts_with(OWN_PREFIX) {
        return Ok(None);
    }
    let all = own::find_every(tx).await?;
    let reference = culture::reference(tx).await?.language();
    let mut all = all.iter().filter_map(|one| one.told(reference));
    Ok(all.find(|own| own.object.object.name == object))
}

/// The fields that the CRM supplies to an object, and that the tenant says are about people.
pub async fn supplied(tx: &mut TenantTx, own: &'static Own) -> Result<Vec<&'static str>> {
    let told = personal::told(tx).await?;
    let fields = own.object.object.fields.iter().map(|field| field.key);
    Ok(fields
        .filter(|key| told.contains(&(own.table.name.to_owned(), (*key).to_owned())))
        .collect())
}

/// The same type of record, with another duration.
fn with(now: &Kept, years: Option<i32>, since: Since) -> Kept {
    Kept {
        years,
        since,
        ..now.clone()
    }
}

/// The records that these settings would have leave sooner, in a tenant that has those before.
pub async fn sooner(
    tx: &mut TenantTx,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<Vec<Sooner>> {
    let (was, now) = (own::rows(before), own::rows(after));
    let changed: Vec<_> = now
        .into_iter()
        .filter(|one| one.retention_years.is_some())
        .filter_map(|one| Some((one.table()?, one)))
        .filter(|(table, one)| {
            let mut was = was.iter().filter(|was| was.table().as_ref() == Some(table));
            was.any(|was| Chosen::of(was) != Chosen::of(one))
        })
        .collect();
    if changed.is_empty() {
        return Ok(Vec::new());
    }
    let book = Book::read(tx).await?;
    let all = kept(tx).await?;
    let mut sooner = Vec::new();
    for (table, one) in changed {
        let Some(today) = all.iter().find(|kept| kept.object.table == table) else {
            continue;
        };
        let since = match &one.retention_from {
            None => Since::Activity,
            Some(from) => match date(&book.properties, &table, from) {
                Some(Field {
                    column_name: Some(column),
                    labels,
                    ..
                }) => Since::Date {
                    column: column.clone(),
                    names: labels.clone(),
                },
                // It comes with these settings: no record has one yet.
                _ => continue,
            },
        };
        let wanted = with(today, one.retention_years, since);
        let count = leaving::added(tx, today, &wanted).await?;
        if count > 0 {
            sooner.push(Sooner {
                object: today.object.name.to_owned(),
                names: one.plurals,
                count,
                empties: today.empties,
            });
        }
    }
    Ok(sooner)
}

#[derive(Deserialize)]
struct Asked {
    /// None: for ever.
    years: Option<i32>,
    from: Option<String>,
}

/// What a duration would do to the records that are there, before it is saved.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "RetentionForeseen")]
struct Foreseen {
    /// How many fields say who someone is.
    personal: usize,
    /// Whether something of the records is emptied then. Otherwise, they are only archived.
    empties: bool,
    /// The records that it adds to those that leave soon. None for whoever cannot change it.
    #[ts(type = "number | null")]
    added: Option<i64>,
    /// None of them leaves before.
    leaves_from: DateTime<Utc>,
    /// The records that stay, as their date is empty.
    #[ts(type = "number | null")]
    undated: Option<i64>,
}

async fn foreseen(
    State(db): State<Db>,
    ctx: Context,
    Path((module, key)): Path<(String, String)>,
    Query(asked): Query<Asked>,
) -> Result<Json<Foreseen>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let all = own::find_all(&mut tx).await?;
    let mut all = all.iter();
    let object = all.find(|one| one.module == module && one.key == key);
    let object = object.ok_or(Error::NotFound)?;
    let table = object.table().ok_or(Error::NotFound)?;
    let asked = Chosen {
        years: asked.years,
        from: asked.from,
    };
    let asked = asked.validated(&mut tx, object).await?;
    let book = Book::read(&mut tx).await?;
    let all = kept(&mut tx).await?;
    let now = all.iter().find(|kept| kept.object.table == table);
    let now = now.ok_or(Error::NotFound)?;
    let (mut added, mut undated) = (None, None);
    if ctx.allows(WRITE) {
        let from = asked.from.as_ref();
        let since = from.and_then(|from| {
            let field = date(&book.properties, &table, from)?;
            Some(Since::Date {
                column: field.column_name.clone()?,
                names: field.labels.clone(),
            })
        });
        let wanted = with(now, asked.years, since.unwrap_or(Since::Activity));
        added = Some(leaving::added(&mut tx, now, &wanted).await?);
        undated = Some(leaving::undated(&mut tx, &wanted).await?);
    }
    // What was worked out of their activity stays so.
    tx.commit().await?;
    Ok(Json(Foreseen {
        personal: now.personal,
        empties: now.empties,
        added,
        leaves_from: Utc::now() + Duration::days(NOTICE_DAYS),
        undated,
    }))
}

/// What is asked of an object about it. `dates`: those of the object.
pub fn parameters(dates: Vec<(String, Labels)>) -> Vec<Parameter> {
    let years = YEARS.map(|years| {
        let one = years == 1;
        let of = |one_year: &str, several: &str| match one {
            true => format!("1 {one_year}"),
            false => format!("{years} {several}"),
        };
        let names = Labels::in_each(|language| match language {
            culture::Language::Fr => of("an", "ans"),
            culture::Language::En => of("year", "years"),
            culture::Language::Es => of("año", "años"),
            culture::Language::De => of("Jahr", "Jahre"),
            culture::Language::It => of("anno", "anni"),
        });
        ParameterChoice::new(years.to_string(), names)
    });
    let choices = [ParameterChoice::new(NO_LIMIT, FOR_EVER)].into_iter();
    let limits: &'static [&'static str] = &["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"];
    let from = [ParameterChoice::new(LAST_ACTIVITY, ACTIVITY)].into_iter();
    let dates = dates
        .into_iter()
        .map(|(key, names)| ParameterChoice::new(key, names).group(DATES));
    vec![
        Parameter::new(YEARS_KEY, KEEP, RETENTION, ParameterKind::Choice)
            .required()
            .choices(choices.chain(years).collect()),
        Parameter::new(FROM_KEY, FROM, RETENTION, ParameterKind::Choice)
            .required()
            .choices(from.chain(dates).collect())
            .when(YEARS_KEY, limits),
    ]
}

/// The dates that can be chosen for an object.
pub async fn choices(tx: &mut TenantTx, table: &str) -> Result<Vec<(String, Labels)>> {
    let properties = store::properties(tx).await?;
    let all = dates(&properties, table).into_iter();
    Ok(all
        .map(|field| (format!("{EXTENDED}{}", field.key), field.labels.clone()))
        .collect())
}

/// The values of the [`parameters`] for an object.
pub fn told(chosen: &Chosen) -> [(String, Value); 2] {
    let years = chosen.years.map(|years| years.to_string());
    let from = chosen.from.clone();
    [
        (
            YEARS_KEY.to_owned(),
            years.unwrap_or(NO_LIMIT.into()).into(),
        ),
        (
            FROM_KEY.to_owned(),
            from.unwrap_or(LAST_ACTIVITY.into()).into(),
        ),
    ]
}

/// What a program chose: the same values. What it does not say stays as it was.
pub fn given(values: &serde_json::Map<String, Value>, before: Chosen) -> Result<Chosen> {
    let text = |key: &str| values.get(key).and_then(Value::as_str);
    let years = match text(YEARS_KEY) {
        None => before.years,
        Some(NO_LIMIT) => None,
        Some(years) => Some(years.parse().map_err(|_| {
            let (min, max) = (i64::from(*YEARS.start()), i64::from(*YEARS.end()));
            Error::invalid(crm_kernel::Reason::OutOfRange { min, max }).on(YEARS_KEY)
        })?),
    };
    let from = match text(FROM_KEY) {
        None => before.from,
        Some(LAST_ACTIVITY) => None,
        Some(from) => Some(from.to_owned()),
    };
    Ok(Chosen {
        from: from.filter(|_| years.is_some()),
        years,
    })
}

/// The same, in the journal.
pub const KEEP_YEARS: Names = Names::new(
    "Années de conservation",
    "Years of retention",
    "Años de conservación",
    "Aufbewahrung in Jahren",
    "Anni di conservazione",
);
const KEEP: Names = Names::new(
    "Garder les fiches",
    "Keep the records",
    "Conservar las fichas",
    "Einträge aufbewahren",
    "Conserva le schede",
);
pub const FROM: Names = Names::new(
    "À compter de",
    "Counted from",
    "A partir de",
    "Gerechnet ab",
    "A partire da",
);
const FOR_EVER: Names = Names::new(
    "Sans limite",
    "No limit",
    "Sin límite",
    "Unbegrenzt",
    "Senza limite",
);
const ACTIVITY: Names = Names::new(
    "La dernière activité",
    "The last activity",
    "La última actividad",
    "Letzte Aktivität",
    "L'ultima attività",
);
const DATES: Names = Names::new(
    "Une date de la fiche",
    "A date of the record",
    "Una fecha de la ficha",
    "Ein Datum des Eintrags",
    "Una data della scheda",
);
pub const GROUP: Names = Names::new(
    "Conservation",
    "Retention",
    "Conservación",
    "Aufbewahrung",
    "Conservazione",
);
pub const HELP: Names = Names::new(
    "Ensuite, les champs « RGPD » sont vidés et la fiche est archivée. Rien n'est effacé. Annoncé 30 jours avant.",
    "Then the “GDPR” fields are emptied and the record is archived. Nothing is erased. Announced 30 days before.",
    "Después, los campos «RGPD» se vacían y la ficha se archiva. No se borra nada. Se avisa 30 días antes.",
    "Danach werden die „DSGVO“-Felder geleert und der Eintrag archiviert. Nichts wird gelöscht. 30 Tage vorher angekündigt.",
    "Poi i campi «GDPR» vengono svuotati e la scheda archiviata. Nulla viene cancellato. Annunciato 30 giorni prima.",
);
