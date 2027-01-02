//! What the workflows of a record tell on its page: see [`crm_kernel::views`].

use crm_kernel::culture::Names;
use crm_kernel::views::{Column, Kind, Line, Lines, Page, Part, Table};
use crm_kernel::{Result, TenantTx};
use serde_json::json;
use uuid::Uuid;

use crate::following::{self, InstanceView};

pub async fn part(tx: &mut TenantTx, object: &str, id: Uuid, page: Page) -> Result<Part> {
    let names = Names::new;
    let columns = vec![
        Column::new(
            "workflow",
            names("Workflow", "Workflow", "Workflow", "Workflow", "Workflow"),
            Kind::Labels,
        ),
        Column::new(
            "version",
            names("Version", "Version", "Versión", "Version", "Versione"),
            Kind::Number,
        ),
        Column::new(
            "step",
            names("Étape", "Step", "Etapa", "Schritt", "Fase"),
            Kind::Named,
        ),
        Column::new(
            "started_at",
            names(
                "Commencé le",
                "Started on",
                "Iniciado el",
                "Begonnen am",
                "Iniziato il",
            ),
            Kind::Moment,
        ),
        Column::new(
            "entered_at",
            names(
                "À cette étape depuis",
                "At this step since",
                "En esta etapa desde",
                "In diesem Schritt seit",
                "In questa fase dal",
            ),
            Kind::Moment,
        ),
        Column::new(
            "late",
            names(
                "Trop longtemps à cette étape",
                "Too long at this step",
                "Demasiado tiempo en esta etapa",
                "Zu lange in diesem Schritt",
                "Troppo tempo in questa fase",
            ),
            Kind::Boolean,
        ),
        Column::new(
            "ended_at",
            names(
                "Terminé le",
                "Ended on",
                "Terminado el",
                "Beendet am",
                "Terminato il",
            ),
            Kind::Moment,
        ),
    ];
    let followed = following::followed(tx, object, id).await?.workflows;
    let total = i64::try_from(followed.len()).unwrap_or(i64::MAX);
    let lines = page.of(followed).into_iter().map(line);
    Ok(Part::Lines(Table {
        object: None,
        columns,
        lines: Lines {
            lines: lines.collect(),
            total,
        },
    }))
}

fn line(one: InstanceView) -> Line {
    let step = one.steps.iter().find(|step| step.key == one.step);
    let step = step.map(|step| json!({ "key": step.key, "labels": step.labels }));
    let values = [
        ("workflow", json!(one.labels)),
        ("version", json!(one.version)),
        ("step", json!(step)),
        ("started_at", json!(one.started_at)),
        ("entered_at", json!(one.arrived_at)),
        ("late", json!(one.limit.is_some_and(|limit| limit.is_late))),
        ("ended_at", json!(one.ended_at)),
    ];
    let values = values.into_iter();
    Line {
        id: Some(one.id),
        values: values.map(|(key, value)| (key.to_owned(), value)).collect(),
    }
}
