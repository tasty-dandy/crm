//! « Modules », for the programs that build them: what each module is made of, and what each
//! of its elements has. It is a view like the others, last in the list, for those who can
//! make modules. What is told comes from the modules of the program: see
//! [`crm_kernel::elements`].

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use crm_kernel::building::Site;
use crm_kernel::culture::{Labels, Names};
use crm_kernel::elements::{self, Element, GROUPS, Group, KINDS, Kind as Of, fixed_id};
use crm_kernel::structure::MODULE;
use crm_kernel::views::{Column, Kind, Line, Lines, Listing, Page, Sort, Table};
use crm_kernel::{Batch, Context, Error, Result, TenantTx};
use crm_schemas::{CREATE_MODULES, MODULES, OwnModule, every_module};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::contract::{FieldValue, Record, Records, Section, View, ViewSummary};
use crate::sheet::{Named, Wanted};
use crate::teller::Teller;
use crate::{batch, building, listing, reason};

/// Its name among the views. Those of the menu are named after a type of record.
pub const VIEW: &str = "modules";

/// What a person sees of « Modules » on the screen takes this.
pub fn is_seen(ctx: &Context) -> bool {
    ctx.allows(CREATE_MODULES)
}

/// For those who do not see it, it is a view that does not exist.
pub fn is_it(ctx: &Context, view: &str) -> bool {
    view == VIEW && is_seen(ctx)
}

pub fn summary(teller: &Teller, position: usize) -> ViewSummary {
    ViewSummary {
        name: VIEW.to_owned(),
        label: teller.words.text(&LABEL.into()),
        group: None,
        position,
    }
}

const LABEL: Names = Names::new("Modules", "Modules", "Módulos", "Module", "Moduli");
const NAME: Names = Names::new("Nom", "Name", "Nombre", "Name", "Nome");
const KEY: Names = Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave");
const DESCRIPTION: Names = Names::new(
    "Description",
    "Description",
    "Descripción",
    "Beschreibung",
    "Descrizione",
);
const TRANSLATIONS: Names = Names::new(
    "Traductions du nom",
    "Translations of the name",
    "Traducciones del nombre",
    "Übersetzungen des Namens",
    "Traduzioni del nome",
);
const SUPPLIED: Names = Names::new(
    "Fourni par le CRM",
    "From the CRM",
    "Del CRM",
    "Vom CRM",
    "Fornito dal CRM",
);
const ONE: Names = Names::new("Module", "Module", "Módulo", "Modul", "Modulo");

const NEEDS: &str = "needs";
const NEEDED_BY: &str = "needed_by";
const ARCHIVED: &str = "archived";

/// One of the tenant, or a block of the program.
struct Module {
    id: Uuid,
    key: String,
    labels: Labels,
    descriptions: Labels,
    needs: Vec<String>,
    archived_at: Option<DateTime<Utc>>,
    supplied: bool,
}

impl From<OwnModule> for Module {
    fn from(own: OwnModule) -> Self {
        Self {
            id: own.id,
            key: own.key,
            labels: own.labels,
            descriptions: own.descriptions,
            needs: own.needs,
            archived_at: own.archived_at,
            supplied: false,
        }
    }
}

impl Module {
    fn line(&self) -> Line {
        let described = self.descriptions.iter().next().is_some();
        Line {
            id: Some(self.id),
            values: map(json!({
                "name": self.labels, "key": self.key,
                "description": described.then_some(&self.descriptions), "supplied": self.supplied,
            })),
        }
    }
}

pub fn map(values: Value) -> Map<String, Value> {
    match values {
        Value::Object(values) => values,
        _ => Map::new(),
    }
}

/// Those of the program, then those of the tenant, archived ones included.
async fn every(tx: &mut TenantTx) -> Result<Vec<Module>> {
    let blocks = tx.blocks().into_iter().map(|block| Module {
        id: fixed_id(MODULE, block.key),
        key: block.key.to_owned(),
        labels: block.names.into(),
        descriptions: Labels::default(),
        needs: Vec::new(),
        archived_at: None,
        supplied: true,
    });
    let mut all: Vec<_> = blocks.collect();
    all.extend(every_module(tx).await?.into_iter().map(Module::from));
    Ok(all)
}

fn columns() -> Vec<Column> {
    vec![
        Column::new("name", NAME, Kind::Labels),
        Column::new("key", KEY, Kind::Text),
        Column::new("description", DESCRIPTION, Kind::Labels),
        Column::new("supplied", SUPPLIED, Kind::Boolean),
    ]
}

fn told() -> Listing {
    Listing {
        columns: columns(),
        filters: Vec::new(),
        sorts: vec![Sort::new("name", NAME)],
        head: Vec::new(),
    }
}

pub async fn describe(
    tx: &mut TenantTx,
    teller: &mut Teller,
    summary: ViewSummary,
    batch: Option<Batch>,
) -> Result<View> {
    let view = listing::tell(tx, teller, &summary, CREATE_MODULES, &told()).await?;
    let told = batch::tell(tx, teller, batch.as_ref()).await?;
    let mut actions = batch::actions(teller, batch);
    actions.extend(building::actions(tx, teller, &Site::Modules).await?);
    Ok(View {
        batch: Some(told),
        actions,
        ..view
    })
}

/// By name, as people read it: there are never many modules.
pub async fn records(
    tx: &mut TenantTx,
    teller: &mut Teller,
    parameters: Vec<(String, String)>,
) -> Result<Records> {
    let listing = told();
    let asked = listing::asked(tx, teller, CREATE_MODULES, &listing, parameters).await?;
    let mut all = every(tx).await?;
    all.retain(|one| one.archived_at.is_some() == asked.archived);
    if let Some(search) = &asked.search {
        let search = plain(tx, std::slice::from_ref(search)).await?;
        let names = all.iter().map(|one| teller.words.text(&one.labels));
        let names = plain(tx, &names.collect::<Vec<_>>()).await?;
        let mut names = names.into_iter();
        all.retain(|_| names.next().is_some_and(|name| name.contains(&search[0])));
    }
    let lines = all.iter().map(Module::line).collect();
    let lines = page_of(sorted(tx, teller, lines).await?, asked.page);
    let total = lines.total;
    Ok(Records {
        records: teller.lines(tx, &listing.columns, lines).await?,
        total,
        limit: asked.page.limit,
        offset: asked.page.offset,
    })
}

/// Without accents nor capitals, as the other searches by name.
async fn plain(tx: &mut TenantTx, names: &[String]) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT coalesce(schemas.plain_label(name), '')
         FROM unnest($1::text[]) WITH ORDINALITY AS names (name, rank) ORDER BY rank",
    )
    .bind(names)
    .fetch_all(tx.conn())
    .await?)
}

/// By what people read in the column `name`.
async fn sorted(tx: &mut TenantTx, teller: &Teller, lines: Vec<Line>) -> Result<Vec<Line>> {
    let names = lines.iter().map(|line| {
        let labels = serde_json::from_value(line.values["name"].clone());
        teller.words.text(&labels.unwrap_or_default())
    });
    let names = plain(tx, &names.collect::<Vec<_>>()).await?;
    let mut lines: Vec<_> = names.into_iter().zip(lines).collect();
    lines.sort_by(|(one, a), (other, b)| (one, a.id).cmp(&(other, b.id)));
    Ok(lines.into_iter().map(|(_, line)| line).collect())
}

pub fn page_of(lines: Vec<Line>, page: Page) -> Lines {
    let total = i64::try_from(lines.len()).unwrap_or(i64::MAX);
    let (skip, take) = (usize::try_from(page.offset), usize::try_from(page.limit));
    let lines = lines.into_iter().skip(skip.unwrap_or(usize::MAX));
    Lines {
        lines: lines.take(take.unwrap_or(0)).collect(),
        total,
    }
}

/// A module, or something that one is made of: both have a key that never changes.
pub async fn open(
    tx: &mut TenantTx,
    ctx: &Context,
    teller: &mut Teller,
    id: Uuid,
    wanted: &Wanted,
) -> Result<Record> {
    let modules = every(tx).await?;
    let names = modules.iter().map(|one| (one.id, one.labels.clone()));
    teller.know(MODULE, VIEW, names.collect());
    let mut all = elements::all(tx).await?;
    all.retain(|one| is_shown(ctx, one));
    let site = site_of(tx, &modules, &all, id).await?;
    let record = match &site {
        Site::Element(element) => of_element(tx, teller, &modules, element, wanted).await?,
        _ => {
            let module = modules.iter().find(|one| one.id == id);
            let module = module.ok_or(Error::NotFound)?;
            of_module(tx, teller, &modules, module, all, wanted).await?
        }
    };
    Ok(Record {
        actions: building::actions(tx, teller, &site).await?,
        ..record
    })
}

/// Where something is done. `id`: none for the view itself.
pub async fn site(tx: &mut TenantTx, ctx: &Context, id: Option<Uuid>) -> Result<Site> {
    let Some(id) = id else {
        return Ok(Site::Modules);
    };
    let modules = every(tx).await?;
    let mut all = elements::all(tx).await?;
    all.retain(|one| is_shown(ctx, one));
    site_of(tx, &modules, &all, id).await
}

async fn site_of(tx: &mut TenantTx, modules: &[Module], all: &[Element], id: Uuid) -> Result<Site> {
    if let Some(module) = modules.iter().find(|one| one.id == id) {
        let key = module.key.clone();
        return Ok(Site::Module { id, key });
    }
    let element = match all.iter().find(|one| one.id == id) {
        Some(element) => Some(element.clone()),
        None => elements::inner(tx, id).await?,
    };
    Ok(Site::Element(element.ok_or(Error::NotFound)?))
}

/// What it is called in the settings, which never changes. None once it is gone.
pub async fn name_of(tx: &mut TenantTx, ctx: &Context, id: Uuid) -> Result<Option<String>> {
    Ok(match site(tx, ctx, Some(id)).await {
        Ok(Site::Module { key, .. }) => Some(key),
        Ok(Site::Element(element)) => element.key,
        Ok(Site::Modules) | Err(Error::NotFound) => None,
        Err(error) => return Err(error),
    })
}

/// The services have a right of their own on the screen. The others are for every member.
fn is_shown(ctx: &Context, element: &Element) -> bool {
    let of_services = matches!(
        element.kind,
        Of::Contract | Of::Service | Of::ServiceCategory
    );
    !of_services || ctx.allows(crm_schemas::WRITE)
}

/// A part of a page, before its lines are told.
struct Part {
    name: String,
    names: Labels,
    within: Option<Group>,
    table: Table,
    /// Its lines are opened with the same view.
    opens: bool,
    on_request: bool,
}

async fn of_module(
    tx: &mut TenantTx,
    teller: &mut Teller,
    modules: &[Module],
    module: &Module,
    all: Vec<Element>,
    wanted: &Wanted,
) -> Result<Record> {
    let among = |is: &dyn Fn(&Module) -> bool| -> Vec<Line> {
        modules
            .iter()
            .filter(|one| is(one))
            .map(Module::line)
            .collect()
    };
    let needs = among(&|one| module.needs.contains(&one.key));
    let needed_by = among(&|one| one.archived_at.is_none() && one.needs.contains(&module.key));
    let mut parts = vec![
        of_modules(
            NEEDS,
            Names::new(
                "A besoin de",
                "Needs",
                "Necesita",
                "Benötigt",
                "Ha bisogno di",
            ),
            sorted(tx, teller, needs).await?,
        ),
        of_modules(
            NEEDED_BY,
            Names::new(
                "Utilisé par",
                "Used by",
                "Utilizado por",
                "Verwendet von",
                "Utilizzato da",
            ),
            sorted(tx, teller, needed_by).await?,
        ),
    ];

    // What is common to the company is beside each of them, as on the screen.
    let here = |one: &Element| one.module.as_ref().is_none_or(|key| *key == module.key);
    let mut by_kind: HashMap<&str, Vec<Line>> = HashMap::new();
    let mut archived = Vec::new();
    for element in all.iter().filter(|one| here(one)) {
        // A module that is put aside is opened to see what is in it.
        let aside = element.archived_at.is_some()
            && (module.archived_at.is_none() || element.module.is_none());
        if aside {
            archived.push(line_of(element));
        } else {
            let lines = by_kind.entry(element.kind.told().key).or_default();
            lines.push(line_of(element));
        }
    }
    for kind in Of::ALL {
        let name = kind.told().key;
        let lines = by_kind.remove(name).unwrap_or_default();
        parts.push(Part {
            name: name.to_owned(),
            names: kind.plural().into(),
            within: Some(kind.group()),
            table: table(element_columns(), sorted(tx, teller, lines).await?),
            opens: true,
            on_request: false,
        });
    }
    parts.push(Part {
        name: ARCHIVED.to_owned(),
        names: Names::new(
            "Éléments archivés",
            "Archived elements",
            "Elementos archivados",
            "Archivierte Elemente",
            "Elementi archiviati",
        )
        .into(),
        within: None,
        table: table(element_columns(), sorted(tx, teller, archived).await?),
        opens: true,
        on_request: true,
    });

    let mut head = columns();
    head.push(Column::new("names", TRANSLATIONS, Kind::Raw));
    head.push(Column::new(
        "descriptions",
        Names::new(
            "Traductions de la description",
            "Translations of the description",
            "Traducciones de la descripción",
            "Übersetzungen der Beschreibung",
            "Traduzioni della descrizione",
        ),
        Kind::Raw,
    ));
    let mut values = module.line().values;
    values.insert("names".to_owned(), json!(module.labels));
    values.insert("descriptions".to_owned(), json!(module.descriptions));
    let rows = match module.supplied {
        true => Vec::new(),
        false => vec![(MODULES, module.id)],
    };
    let opened = Opened {
        id: module.id,
        labels: &module.labels,
        archived_at: module.archived_at,
        rows,
        fields: teller.values(tx, &head, &values).await?,
    };
    opened.record(tx, teller, parts, wanted).await
}

fn of_modules(name: &'static str, names: Names, lines: Vec<Line>) -> Part {
    Part {
        name: name.to_owned(),
        names: names.into(),
        within: None,
        table: table(columns(), lines),
        opens: true,
        on_request: false,
    }
}

fn table(columns: Vec<Column>, lines: Vec<Line>) -> Table {
    let total = i64::try_from(lines.len()).unwrap_or(i64::MAX);
    Table {
        object: None,
        columns,
        lines: Lines { lines, total },
    }
}

fn element_columns() -> Vec<Column> {
    vec![
        Column::new("name", NAME, Kind::Labels),
        Column::new("key", KEY, Kind::Text),
        Column::new(
            "type",
            Names::new("Type", "Type", "Tipo", "Typ", "Tipo"),
            Kind::Choice((&KINDS).into()),
        ),
        Column::new(
            "group",
            Names::new("Groupe", "Group", "Grupo", "Gruppe", "Gruppo"),
            Kind::Choice((&GROUPS).into()),
        ),
        Column::new(
            "shared",
            Names::new(
                "Commun à tous les modules",
                "Shared by all the modules",
                "Común a todos los módulos",
                "Für alle Module",
                "Comune a tutti i moduli",
            ),
            Kind::Boolean,
        ),
        Column::new("supplied", SUPPLIED, Kind::Boolean),
    ]
}

fn line_of(element: &Element) -> Line {
    Line {
        id: Some(element.id),
        values: map(json!({
            "name": element.labels, "key": element.key, "type": element.kind.told().key,
            "group": element.kind.group().told().key, "shared": element.module.is_none(),
            "supplied": element.supplied,
        })),
    }
}

async fn of_element(
    tx: &mut TenantTx,
    teller: &mut Teller,
    modules: &[Module],
    element: &Element,
    wanted: &Wanted,
) -> Result<Record> {
    let detail = elements::detail(tx, element).await?;
    let mut head = element_columns();
    head.push(Column::new("module", ONE, Kind::Record(MODULE.to_owned())));
    head.push(Column::new("names", TRANSLATIONS, Kind::Raw));
    head.extend(detail.columns);
    let mut values = line_of(element).values;
    let module = element.module.as_ref();
    let module = module.and_then(|key| modules.iter().find(|one| one.key == *key));
    values.insert("module".to_owned(), json!(module.map(|one| one.id)));
    values.insert("names".to_owned(), json!(element.labels));
    values.extend(detail.values);
    let parts = detail.sections.into_iter().map(|section| Part {
        name: section.key,
        names: section.names,
        within: None,
        table: section.table,
        opens: section.opens,
        on_request: section.on_request,
    });
    let own = element.table.map(|table| (table, element.id));
    let opened = Opened {
        id: element.id,
        labels: &element.labels,
        archived_at: element.archived_at,
        rows: own.into_iter().chain(detail.rows).collect(),
        fields: teller.values(tx, &head, &values).await?,
    };
    opened.record(tx, teller, parts.collect(), wanted).await
}

struct Opened<'a> {
    id: Uuid,
    labels: &'a Labels,
    archived_at: Option<DateTime<Utc>>,
    /// The rows that it is made of, for its dates.
    rows: Vec<(&'static str, Uuid)>,
    fields: Vec<FieldValue>,
}

impl Opened<'_> {
    async fn record(
        self,
        tx: &mut TenantTx,
        teller: &mut Teller,
        mut parts: Vec<Part>,
        wanted: &Wanted,
    ) -> Result<Record> {
        let asked = wanted.section.as_deref();
        if let Some(name) = asked {
            let known: Vec<_> = parts.iter().map(|one| one.name.clone()).collect();
            parts.retain(|one| one.name == name);
            if parts.is_empty() {
                return Err(reason::unknown_section(name, &known));
            }
        }
        let page = wanted.page()?;
        let mut sections = Vec::new();
        for part in parts {
            let hidden = part.on_request && asked.is_none();
            sections.push(part.tell(tx, teller, page, hidden).await?);
        }
        let dates = elements::dates(tx, &self.rows).await?;
        Ok(Record {
            view: VIEW.to_owned(),
            key: self.id,
            merged_key: None,
            name: teller.words.text(self.labels),
            version: dates.version,
            created_at: dates.created_at,
            updated_at: dates.updated_at,
            archived_at: self.archived_at,
            fields: self.fields,
            sections,
            actions: Vec::new(),
        })
    }
}

impl Part {
    async fn tell(
        self,
        tx: &mut TenantTx,
        teller: &mut Teller,
        page: Page,
        hidden: bool,
    ) -> Result<Section> {
        let Table { lines, .. } = self.table;
        let mut lines = page_of(lines.lines, page);
        if hidden {
            lines.lines.clear();
        }
        if !self.opens {
            // The key of a line is for what it opens.
            lines.lines.iter_mut().for_each(|line| line.id = None);
        }
        let within = self.within.map(Group::told);
        let named = Named {
            name: self.name,
            label: teller.words.text(&self.names),
        };
        let table = Table {
            object: None,
            columns: self.table.columns,
            lines,
        };
        let view = self.opens.then(|| VIEW.to_owned());
        let within = within.map(|one| one.names.get(teller.words.language).to_owned());
        Ok(Section {
            within: within.into_iter().collect(),
            ..named.lines(tx, teller, table, view).await?
        })
    }
}
