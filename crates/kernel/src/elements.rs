//! What the modules of « Modules » are made of: objects, pages, widgets, workflows. Each
//! module tells its own with [`Module::elements`], and what one of them has with
//! [`Module::element`]. Programs read them as they read records.
//!
//! [`Module::elements`]: crate::Module::elements
//! [`Module::element`]: crate::Module::element

use chrono::{DateTime, Utc};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::culture::{Labels, Names};
use crate::structure::Choice;
use crate::views::{Column, Table};
use crate::{Error, Result, TenantTx};

/// Where it is on the left of « Modules ».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Data,
    Screens,
    Automation,
    /// For all the modules: changing one can change something in any of them.
    Company,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Object,
    LinkedTable,
    RelationType,
    /// What the company refuses to do to some records.
    RefusalRule,
    List,
    Page,
    Widget,
    Form,
    /// What anyone can fill in, without an account.
    PublicForm,
    Transaction,
    Contract,
    Service,
    Workflow,
    Automation,
    Event,
    Guard,
    Preset,
    Norm,
    ServiceCategory,
    /// Inside a table, and never in the list of what a module has: see [`inner`].
    Field,
    /// The same, inside a list.
    Value,
    /// The same, inside an object: a record that comes with its module.
    Reference,
    /// The same, on a page: a section, a tab, or what is in them.
    Part,
    /// The same, in a workflow: what starts it.
    Start,
    Step,
    /// The same, at a step: an event, a button, or the records that it waits for.
    StepEvent,
    /// The same, for what can happen at a step: where it leads, and when.
    Case,
    /// The same, at a step: what it does by itself.
    Action,
    /// In an automation.
    Box,
    /// What leads from a box of an automation to another one.
    Arrow,
    /// In an event: a date of some records that has it leave.
    DateRule,
}

/// In the order of the screen.
pub static GROUPS: [Choice; 4] = [
    Choice {
        key: "data",
        names: Names::new("Données", "Data", "Datos", "Daten", "Dati"),
    },
    Choice {
        key: "screens",
        names: Names::new("Écrans", "Screens", "Pantallas", "Ansichten", "Schermate"),
    },
    Choice {
        key: "automation",
        names: Names::new(
            "Automatismes",
            "Automation",
            "Automatización",
            "Automatisierung",
            "Automazione",
        ),
    },
    Choice {
        key: "company",
        names: Names::new(
            "Commun à toute l'entreprise",
            "Shared by the whole company",
            "Común a toda la empresa",
            "Für das ganze Unternehmen",
            "Comune a tutta l'azienda",
        ),
    },
];

/// One of the rules by which a company refuses some actions.
pub const REFUSAL: Names = Names::new(
    "Règle « Refuser une action »",
    "“Refuse an action” rule",
    "Regla «Rechazar una acción»",
    "Regel „Aktion ablehnen“",
    "Regola «Rifiutare un'azione»",
);
pub const REFUSAL_RULES: Names = Names::new(
    "Règles « Refuser une action »",
    "“Refuse an action” rules",
    "Reglas «Rechazar una acción»",
    "Regeln „Aktion ablehnen“",
    "Regole «Rifiutare un'azione»",
);

/// The same order as [`Kind::ALL`], then those that are inside others.
pub static KINDS: [Choice; 31] = [
    Choice {
        key: "object",
        names: Names::new("Objet", "Object", "Objeto", "Objekt", "Oggetto"),
    },
    Choice {
        key: "linked_table",
        names: Names::new(
            "Table liée",
            "Linked table",
            "Tabla vinculada",
            "Verknüpfte Tabelle",
            "Tabella collegata",
        ),
    },
    Choice {
        key: "relation_type",
        names: Names::new(
            "Type de liaison",
            "Type of relation",
            "Tipo de relación",
            "Beziehungstyp",
            "Tipo di relazione",
        ),
    },
    Choice {
        key: "refusal_rule",
        names: REFUSAL,
    },
    Choice {
        key: "list",
        names: Names::new(
            "Liste de valeurs",
            "List of values",
            "Lista de valores",
            "Werteliste",
            "Elenco di valori",
        ),
    },
    Choice {
        key: "page",
        names: Names::new("Page", "Page", "Página", "Seite", "Pagina"),
    },
    Choice {
        key: "widget",
        names: Names::new("Widget", "Widget", "Widget", "Widget", "Widget"),
    },
    Choice {
        key: "form",
        names: Names::new(
            "Forme avec du code",
            "Look with code",
            "Forma con código",
            "Form mit Code",
            "Forma con codice",
        ),
    },
    Choice {
        key: "public_form",
        names: Names::new(
            "Formulaire public",
            "Public form",
            "Formulario público",
            "Öffentliches Formular",
            "Modulo pubblico",
        ),
    },
    Choice {
        key: "transaction",
        names: Names::new(
            "Quand un évènement arrive",
            "When an event comes in",
            "Cuando llega un evento",
            "Wenn ein Ereignis eintrifft",
            "Quando arriva un evento",
        ),
    },
    Choice {
        key: "contract",
        names: Names::new(
            "Contrat externe",
            "External contract",
            "Contrato externo",
            "Externer Vertrag",
            "Contratto esterno",
        ),
    },
    Choice {
        key: "service",
        names: Names::new("Service", "Service", "Servicio", "Dienst", "Servizio"),
    },
    Choice {
        key: "workflow",
        names: Names::new("Workflow", "Workflow", "Workflow", "Workflow", "Workflow"),
    },
    Choice {
        key: "automation",
        names: Names::new(
            "Automatisme",
            "Automation",
            "Automatización",
            "Automatisierung",
            "Automazione",
        ),
    },
    Choice {
        key: "event",
        names: Names::new("Évènement", "Event", "Evento", "Ereignis", "Evento"),
    },
    Choice {
        key: "guard",
        names: Names::new("Guard", "Guard", "Guard", "Guard", "Guard"),
    },
    Choice {
        key: "preset",
        names: Names::new("Preset", "Preset", "Preset", "Preset", "Preset"),
    },
    Choice {
        key: "norm",
        names: Names::new("Norme", "Standard", "Norma", "Norm", "Norma"),
    },
    Choice {
        key: "service_category",
        names: Names::new(
            "Catégorie de services",
            "Service category",
            "Categoría de servicios",
            "Dienstkategorie",
            "Categoria di servizi",
        ),
    },
    Choice {
        key: "field",
        names: Names::new("Champ", "Field", "Campo", "Feld", "Campo"),
    },
    Choice {
        key: "value",
        names: Names::new("Valeur", "Value", "Valor", "Wert", "Valore"),
    },
    Choice {
        key: "reference",
        names: Names::new(
            "Donnée de référence",
            "Reference data",
            "Dato de referencia",
            "Referenzdatensatz",
            "Dato di riferimento",
        ),
    },
    Choice {
        key: "part",
        names: Names::new(
            "Élément d'une page",
            "Part of a page",
            "Elemento de una página",
            "Teil einer Seite",
            "Elemento di una pagina",
        ),
    },
    Choice {
        key: "start",
        names: Names::new("Départ", "Start", "Inicio", "Start", "Avvio"),
    },
    Choice {
        key: "step",
        names: Names::new("Étape", "Step", "Etapa", "Schritt", "Fase"),
    },
    Choice {
        key: "step_event",
        names: Names::new(
            "Ce qui peut arriver à une étape",
            "What can happen at a step",
            "Lo que puede ocurrir en una etapa",
            "Was bei einem Schritt passieren kann",
            "Ciò che può succedere in una fase",
        ),
    },
    Choice {
        key: "case",
        names: Names::new("Cas", "Case", "Caso", "Fall", "Caso"),
    },
    Choice {
        key: "action",
        names: Names::new("Action", "Action", "Acción", "Aktion", "Azione"),
    },
    Choice {
        key: "box",
        names: Names::new("Case", "Box", "Casilla", "Kästchen", "Casella"),
    },
    Choice {
        key: "arrow",
        names: Names::new("Flèche", "Arrow", "Flecha", "Pfeil", "Freccia"),
    },
    Choice {
        key: "date_rule",
        names: Names::new(
            "Date qui déclenche",
            "Date that triggers",
            "Fecha que activa",
            "Auslösendes Datum",
            "Data che attiva",
        ),
    },
];

impl Group {
    pub const ALL: [Self; 4] = [Self::Data, Self::Screens, Self::Automation, Self::Company];

    /// What people call it, and its key.
    pub fn told(self) -> &'static Choice {
        &GROUPS[self as usize]
    }
}

impl Kind {
    /// What a module lists.
    pub const ALL: [Self; 19] = [
        Self::Object,
        Self::LinkedTable,
        Self::RelationType,
        Self::RefusalRule,
        Self::List,
        Self::Page,
        Self::Widget,
        Self::Form,
        Self::PublicForm,
        Self::Transaction,
        Self::Contract,
        Self::Service,
        Self::Workflow,
        Self::Automation,
        Self::Event,
        Self::Guard,
        Self::Preset,
        Self::Norm,
        Self::ServiceCategory,
    ];

    /// What people call it, and its key.
    pub const fn told(self) -> &'static Choice {
        &KINDS[self as usize]
    }

    pub const fn names(self) -> Names {
        self.told().names
    }

    /// Above a list of them.
    pub const fn plural(self) -> Names {
        match self {
            Self::Object => Names::new("Objets", "Objects", "Objetos", "Objekte", "Oggetti"),
            Self::LinkedTable => Names::new(
                "Tables liées",
                "Linked tables",
                "Tablas vinculadas",
                "Verknüpfte Tabellen",
                "Tabelle collegate",
            ),
            Self::RelationType => Names::new(
                "Types de liaison",
                "Types of relation",
                "Tipos de relación",
                "Beziehungstypen",
                "Tipi di relazione",
            ),
            Self::RefusalRule => REFUSAL_RULES,
            Self::List => Names::new(
                "Listes de valeurs",
                "Lists of values",
                "Listas de valores",
                "Wertelisten",
                "Elenchi di valori",
            ),
            Self::Page => Names::new("Pages", "Pages", "Páginas", "Seiten", "Pagine"),
            Self::Widget => Names::new("Widgets", "Widgets", "Widgets", "Widgets", "Widget"),
            Self::Form => Names::new(
                "Formes avec du code",
                "Looks with code",
                "Formas con código",
                "Formen mit Code",
                "Forme con codice",
            ),
            Self::PublicForm => Names::new(
                "Formulaires publics",
                "Public forms",
                "Formularios públicos",
                "Öffentliche Formulare",
                "Moduli pubblici",
            ),
            Self::Transaction => Names::new(
                "Quand un évènement arrive",
                "When an event comes in",
                "Cuando llega un evento",
                "Wenn ein Ereignis eintrifft",
                "Quando arriva un evento",
            ),
            Self::Contract => Names::new(
                "Contrats externes",
                "External contracts",
                "Contratos externos",
                "Externe Verträge",
                "Contratti esterni",
            ),
            Self::Service => Names::new("Services", "Services", "Servicios", "Dienste", "Servizi"),
            Self::Workflow => Names::new(
                "Workflows",
                "Workflows",
                "Workflows",
                "Workflows",
                "Workflow",
            ),
            Self::Automation => Names::new(
                "Automatismes",
                "Automations",
                "Automatizaciones",
                "Automatisierungen",
                "Automazioni",
            ),
            Self::Event => Names::new("Évènements", "Events", "Eventos", "Ereignisse", "Eventi"),
            Self::Guard => Names::new("Guards", "Guards", "Guards", "Guards", "Guard"),
            Self::Preset => Names::new("Presets", "Presets", "Presets", "Presets", "Preset"),
            Self::Norm => Names::new("Normes", "Standards", "Normas", "Normen", "Norme"),
            Self::ServiceCategory => Names::new(
                "Catégories de services",
                "Service categories",
                "Categorías de servicios",
                "Dienstkategorien",
                "Categorie di servizi",
            ),
            Self::Field => Names::new("Champs", "Fields", "Campos", "Felder", "Campi"),
            Self::Value => Names::new("Valeurs", "Values", "Valores", "Werte", "Valori"),
            Self::Reference => Names::new(
                "Données de référence",
                "Reference data",
                "Datos de referencia",
                "Referenzdaten",
                "Dati di riferimento",
            ),
            Self::Part => Names::new(
                "Éléments d'une page",
                "Parts of a page",
                "Elementos de una página",
                "Teile einer Seite",
                "Elementi di una pagina",
            ),
            Self::Start => Names::new("Départs", "Starts", "Inicios", "Starts", "Avvii"),
            Self::Step => Names::new("Étapes", "Steps", "Etapas", "Schritte", "Fasi"),
            Self::StepEvent => Names::new(
                "Ce qui peut arriver",
                "What can happen",
                "Lo que puede ocurrir",
                "Was passieren kann",
                "Che cosa può succedere",
            ),
            Self::Case => Names::new("Cas", "Cases", "Casos", "Fälle", "Casi"),
            Self::Action => Names::new("Actions", "Actions", "Acciones", "Aktionen", "Azioni"),
            Self::Box => Names::new("Cases", "Boxes", "Casillas", "Kästchen", "Caselle"),
            Self::Arrow => Names::new("Flèches", "Arrows", "Flechas", "Pfeile", "Frecce"),
            Self::DateRule => Names::new(
                "Dates qui déclenchent",
                "Dates that trigger",
                "Fechas que activan",
                "Auslösende Daten",
                "Date che attivano",
            ),
        }
    }

    pub fn group(self) -> Group {
        match self {
            Self::Object
            | Self::LinkedTable
            | Self::RelationType
            | Self::RefusalRule
            | Self::List
            | Self::Field
            | Self::Value
            | Self::Reference => Group::Data,
            Self::Page | Self::Widget | Self::Form | Self::PublicForm | Self::Part => {
                Group::Screens
            }
            Self::Transaction
            | Self::Contract
            | Self::Service
            | Self::Workflow
            | Self::Automation
            | Self::Event
            | Self::Start
            | Self::Step
            | Self::StepEvent
            | Self::Case
            | Self::Action
            | Self::Box
            | Self::Arrow
            | Self::DateRule => Group::Automation,
            Self::Guard | Self::Preset | Self::Norm | Self::ServiceCategory => Group::Company,
        }
    }
}

/// Something that a module is made of.
#[derive(Clone, Debug)]
pub struct Element {
    pub id: Uuid,
    /// Full name of the table that it is a row of. `None` for what the program brings.
    pub table: Option<&'static str>,
    pub kind: Kind,
    /// Its technical name. `None` for what has none.
    pub key: Option<String>,
    pub labels: Labels,
    /// Key of its module: one of the tenant, or a block of the program. `None` for what is
    /// common to the company.
    pub module: Option<String>,
    /// The program brought it.
    pub supplied: bool,
    /// When it was put aside, alone or with its module.
    pub archived_at: Option<DateTime<Utc>>,
}

/// What opening one of them tells.
#[derive(Debug, Default)]
pub struct Detail {
    /// Its properties, with their values by the key of the column.
    pub columns: Vec<Column>,
    pub values: Map<String, Value>,
    pub sections: Vec<Section>,
    /// The rows that it is made of, besides its own, each with its table: a change in one
    /// changes it.
    pub rows: Vec<(&'static str, Uuid)>,
}

/// Lines of an [`Element`], such as the fields of an object. The id of a line opens it when
/// `opens` says so.
#[derive(Debug)]
pub struct Section {
    pub key: String,
    pub names: Labels,
    pub table: Table,
    /// The lines are elements too.
    pub opens: bool,
    /// Its lines are only told to whoever asks for it, such as what is archived. How many
    /// there are is always told.
    pub on_request: bool,
}

impl Section {
    #[must_use]
    pub fn opening(self) -> Self {
        Self {
            opens: true,
            ..self
        }
    }

    #[must_use]
    pub fn on_request(self) -> Self {
        Self {
            on_request: true,
            ..self
        }
    }
}

/// An id that is always the same, for what the program brings: it has no row.
pub fn fixed_id(kind: &str, key: &str) -> Uuid {
    let hash = Sha256::digest(format!("{kind}:{key}"));
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&hash[..16]);
    uuid::Builder::from_custom_bytes(bytes).into_uuid()
}

/// What tells each part of an [`Element`], in SQL, from its row.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub key: &'static str,
    pub labels: &'static str,
    /// `NULL` for what is common to the company.
    pub module: &'static str,
    /// When it was put aside, `NULL` if it was not.
    pub archived_at: &'static str,
}

/// For a table whose rows say their module.
pub const IN_A_MODULE: Row = Row {
    key: "key",
    labels: "labels",
    module: "module",
    archived_at: "schemas.archived_at('m_' || module || '.')",
};

/// Those that are the rows of a table.
pub async fn rows(
    tx: &mut TenantTx,
    kind: Kind,
    table: &'static str,
    row: Row,
) -> Result<Vec<Element>> {
    #[derive(sqlx::FromRow)]
    struct Found {
        id: Uuid,
        key: Option<String>,
        #[sqlx(json)]
        labels: Labels,
        module: Option<String>,
        archived_at: Option<DateTime<Utc>>,
    }
    let Row {
        key,
        labels,
        module,
        archived_at,
    } = row;
    let found: Vec<Found> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id, {key} AS key, {labels} AS labels, {module} AS module,
                {archived_at} AS archived_at
         FROM {table}"
    )))
    .fetch_all(tx.conn())
    .await?;
    let found = found.into_iter().map(|one| Element {
        id: one.id,
        table: Some(table),
        kind,
        key: one.key,
        labels: one.labels,
        module: one.module,
        supplied: false,
        archived_at: one.archived_at,
    });
    Ok(found.collect())
}

/// Those of every module, archived ones included, in no order.
pub async fn all(tx: &mut TenantTx) -> Result<Vec<Element>> {
    let mut all = Vec::new();
    for module in tx.settings().modules() {
        all.extend(module.elements(tx).await?);
    }
    Ok(all)
}

/// One that is inside another, such as a field of an object or a value of a list: [`all`] does not have it.
pub async fn inner(tx: &mut TenantTx, id: Uuid) -> Result<Option<Element>> {
    for module in tx.settings().modules() {
        if let Some(element) = module.inner_element(tx, id).await? {
            return Ok(Some(element));
        }
    }
    Ok(None)
}

/// What one of them has. Empty for a kind that nobody tells more of.
pub async fn detail(tx: &mut TenantTx, element: &Element) -> Result<Detail> {
    for module in tx.settings().modules() {
        if let Some(detail) = module.element(tx, element).await? {
            return Ok(detail);
        }
    }
    Ok(Detail::default())
}

/// When something was made and changed, from its history.
#[derive(Clone, Copy, Debug, sqlx::FromRow)]
pub struct Dates {
    /// It changes with each change.
    pub version: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Those of some rows together, each with its table. What the program brings is as old as
/// the database.
pub async fn dates(tx: &mut TenantTx, rows: &[(&str, Uuid)]) -> Result<Dates> {
    let (tables, ids): (Vec<&str>, Vec<Uuid>) = rows.iter().copied().unzip();
    let dates: Option<Dates> = sqlx::query_as(
        "SELECT (coalesce(max(t.id), 0) % 2147483647)::int AS version,
                coalesce(min(t.occurred_at), start.at) AS created_at,
                coalesce(max(t.occurred_at), start.at) AS updated_at
         FROM (SELECT occurred_at AS at FROM kernel.tracking ORDER BY id LIMIT 1) start
         LEFT JOIN (SELECT t.id, t.occurred_at
                    FROM unnest($1::text[], $2::uuid[]) r (table_name, row_id)
                    JOIN kernel.tracking t USING (table_name, row_id)) t ON true
         GROUP BY start.at",
    )
    .bind(tables)
    .bind(ids)
    .fetch_optional(tx.conn())
    .await?;
    dates.ok_or_else(|| Error::Internal("nothing was ever tracked".to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_has_its_names() {
        for kind in Kind::ALL {
            let debug = format!("{kind:?}").to_lowercase();
            assert_eq!(kind.told().key.replace('_', ""), debug);
        }
        for group in Group::ALL {
            let debug = format!("{group:?}").to_lowercase();
            assert_eq!(group.told().key, debug);
        }
    }

    #[test]
    fn a_fixed_id_never_changes() {
        let id = fixed_id("object", "accounts.accounts");
        assert_eq!(id, fixed_id("object", "accounts.accounts"));
        assert_ne!(id, fixed_id("page", "accounts.accounts"));
    }
}
