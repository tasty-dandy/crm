//! A record with what its page has, in the same order and with the same rights.

use crm_kernel::screens::{ScreenType, Supplied};
use crm_kernel::views::{self, Page, Part, Sheet, Shows, Table};
use crm_kernel::{Context, Error, IN_CHARGE, Result, TenantTx};
use crm_schemas::{columns, definition_of, named_values, values_of};
use crm_widgets::Component;
use crm_widgets::reading::{self, Block, Shown, What};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::contract::{FieldValue, Record, Section, SectionType};
use crate::menu::Listed;
use crate::teller::Teller;
use crate::{changes, listing, reason};

/// What is read of the sections.
#[derive(Debug, Default)]
pub struct Wanted {
    /// Only this one.
    pub section: Option<String>,
    /// Not the same lines as on the page.
    pub page: Option<Page>,
    /// With the history of the records that it comes from.
    pub sources: bool,
}

impl Wanted {
    pub fn page(&self) -> Result<Page> {
        self.page.map_or_else(|| listing::page(None, None), Ok)
    }
}

pub async fn open(
    tx: &mut TenantTx,
    ctx: &Context,
    teller: &mut Teller,
    components: &'static [Component],
    view: &Listed,
    id: Uuid,
    wanted: &Wanted,
) -> Result<Record> {
    let object = view.record.object.name;
    let sheet = views::sheet(tx, object, id).await?;
    let head = views::listing(tx, object).await?.head;
    let fields = teller.values(tx, &head, &sheet.values).await?;
    let screens = tx.screens().await?;
    let mut pages = screens.iter().filter(|one| one.page.is_none());
    let screen = pages.find(|one| one.screen.object == Some(object));
    let sections = match screen {
        Some(screen) => {
            let shown = reading::page_of(tx, ctx, components, screen, id).await?;
            let reader = Reader {
                ctx,
                components,
                view,
                screen,
                id,
                sheet: &sheet,
                wanted,
            };
            reader.sections(tx, teller, shown).await?
        }
        None => Vec::new(),
    };
    Ok(Record {
        view: view.summary.name.clone(),
        key: id,
        merged_key: None,
        name: sheet.name,
        version: sheet.version,
        created_at: sheet.created_at,
        updated_at: sheet.updated_at,
        archived_at: sheet.archived_at,
        fields,
        sections,
        actions: Vec::new(),
    })
}

struct Reader<'a> {
    ctx: &'a Context,
    components: &'static [Component],
    view: &'a Listed,
    screen: &'a ScreenType,
    id: Uuid,
    sheet: &'a Sheet,
    wanted: &'a Wanted,
}

fn name_of(what: &What) -> &str {
    match what {
        What::Supplied(block) => &block.key,
        What::Widget { key, .. } => key,
    }
}

impl Reader<'_> {
    async fn sections(
        &self,
        tx: &mut TenantTx,
        teller: &mut Teller,
        mut shown: Vec<Shown>,
    ) -> Result<Vec<Section>> {
        // It tells nothing: what it does is another call.
        shown.retain(|one| {
            !matches!(
                one.what,
                What::Widget {
                    is_button: true,
                    ..
                }
            )
        });
        if let Some(name) = &self.wanted.section {
            let known: Vec<_> = shown
                .iter()
                .map(|one| name_of(&one.what).to_owned())
                .collect();
            shown.retain(|one| name_of(&one.what) == name);
            if shown.is_empty() {
                return Err(reason::unknown_section(name, &known));
            }
        }
        let mut sections = Vec::new();
        for Shown { within, what } in shown {
            let mut section = match what {
                What::Supplied(block) => {
                    let mut supplied = self.screen.supplied.iter();
                    let Some(supplied) = supplied.find(|one| one.key == block.key) else {
                        continue;
                    };
                    self.supplied(tx, teller, supplied, block).await?
                }
                What::Widget {
                    key,
                    labels,
                    object,
                    ..
                } => {
                    let name = Named {
                        label: teller.words.text(&labels),
                        name: key,
                    };
                    self.widget(tx, teller, name, &object).await?
                }
            };
            section.within = within
                .iter()
                .map(|labels| teller.words.text(labels))
                .collect();
            sections.push(section);
        }
        Ok(sections)
    }

    async fn supplied(
        &self,
        tx: &mut TenantTx,
        teller: &mut Teller,
        supplied: &'static Supplied,
        block: Block,
    ) -> Result<Section> {
        let label = match &block.labels {
            Some(labels) => teller.words.text(labels),
            None => supplied.names.get(teller.words.language).to_owned(),
        };
        let named = Named {
            name: block.key,
            label,
        };
        let record = &self.view.record;
        Ok(match supplied.shows {
            Shows::Properties => {
                let own = record.own();
                let definition = definition_of(tx, record).await?;
                let mut shown = columns(tx, definition.as_ref(), &own).await?;
                if let Some(chosen) = &block.fields {
                    let chosen = chosen.iter().filter_map(|key| {
                        let mut shown = shown.iter();
                        shown.find(|column| column.property.as_ref() == Some(key))
                    });
                    shown = chosen.cloned().collect();
                }
                let values = named_values(&own, values_of(tx, record, self.id).await?);
                named.fields(teller.values(tx, &shown, &values).await?)
            }
            Shows::Owner => {
                let column = record.column(IN_CHARGE.key)?;
                let value = json!(self.sheet.in_charge);
                let values: Map<String, Value> =
                    [(column.key.clone(), value)].into_iter().collect();
                named.fields(teller.values(tx, &[column], &values).await?)
            }
            Shows::History => {
                let (columns, lines, total) =
                    changes::history(tx, teller, record, self.id, self.wanted).await?;
                Section {
                    columns,
                    lines,
                    total,
                    ..named.section(SectionType::Lines)
                }
            }
            Shows::Part => {
                let page = self.wanted.page()?;
                let object = record.object.name;
                match views::part(tx, &named.name, object, self.id, page).await? {
                    Part::Fields(columns, values) => {
                        named.fields(teller.values(tx, &columns, &values).await?)
                    }
                    Part::Lines(table) => {
                        let view = table.object.and_then(|object| teller.view_of(object));
                        named.lines(tx, teller, table, view).await?
                    }
                }
            }
        })
    }

    async fn widget(
        &self,
        tx: &mut TenantTx,
        teller: &mut Teller,
        named: Named,
        object: &str,
    ) -> Result<Section> {
        let (ctx, page) = (self.ctx, self.wanted.page);
        let (components, screen) = (self.components, self.screen);
        let table = reading::table(
            tx,
            ctx,
            components,
            screen,
            &named.name,
            Some(self.id),
            reading::Wanted {
                part: page,
                sort: None,
            },
        )
        .await;
        match table {
            Ok(table) => {
                let table = table.unwrap_or_default();
                let are_records = table.lines.lines.iter().any(|line| line.id.is_some());
                let view = teller.view_of(object).filter(|_| are_records);
                named.lines(tx, teller, table, view).await
            }
            // The page says so in its place, and shows the others.
            Err(Error::Invalid(_) | Error::Conflict(_)) => Ok(Section {
                broken: true,
                ..named.section(SectionType::Lines)
            }),
            Err(error) => Err(error),
        }
    }
}

/// What a section is called.
pub struct Named {
    pub name: String,
    pub label: String,
}

impl Named {
    fn section(self, kind: SectionType) -> Section {
        Section {
            name: self.name,
            label: self.label,
            within: Vec::new(),
            kind,
            fields: Vec::new(),
            columns: Vec::new(),
            lines: Vec::new(),
            total: 0,
            view: None,
            broken: false,
        }
    }

    fn fields(self, fields: Vec<FieldValue>) -> Section {
        Section {
            fields,
            ..self.section(SectionType::Fields)
        }
    }

    pub async fn lines(
        self,
        tx: &mut TenantTx,
        teller: &mut Teller,
        table: Table,
        view: Option<String>,
    ) -> Result<Section> {
        let total = table.lines.total;
        Ok(Section {
            lines: teller.lines(tx, &table.columns, table.lines).await?,
            columns: teller.fields(&table.columns),
            total,
            view,
            ..self.section(SectionType::Lines)
        })
    }
}
