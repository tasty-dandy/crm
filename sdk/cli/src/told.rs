//! What the tool tells, in the words of whoever writes a service.

use std::fmt::Write as _;

use crm_sandbox::{Failure, Field, Kind, Mistake, Service, Texts, Unreadable, Unusable, Wrong};
use serde_json::{Map, Value};

fn text(texts: &Texts) -> &str {
    let any = || texts.values().next();
    texts.get("fr").or_else(any).map_or("", String::as_str)
}

fn kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Text => "texte",
        Kind::Number => "nombre",
        Kind::Amount => "montant",
        Kind::Percentage => "pourcentage",
        Kind::Date => "date",
        Kind::YesNo => "oui ou non",
        Kind::Choice => "liste",
    }
}

fn fields(told: &mut String, title: &str, fields: &[Field]) {
    if fields.is_empty() {
        return;
    }
    let _ = writeln!(told, "  {title}");
    for field in fields {
        let optional = if field.required { "" } else { ", facultatif" };
        let choices: Vec<_> = field.choices.iter().map(|one| one.key.as_str()).collect();
        let choices = match choices.is_empty() {
            true => String::new(),
            false => format!(" : {}", choices.join(", ")),
        };
        let (key, kind) = (&field.key, kind(field.kind));
        let label = text(&field.label);
        let _ = writeln!(told, "    {key} — {label} ({kind}{optional}){choices}");
    }
}

pub fn service(service: &Service) -> String {
    let mut told = format!("{} — {}\n", service.key, text(&service.label));
    if !service.description.is_empty() {
        let _ = writeln!(told, "  {}", text(&service.description));
    }
    fields(&mut told, "Il reçoit", &service.inputs);
    fields(&mut told, "Il rend", &service.outputs);
    if !service.refusals.is_empty() {
        let _ = writeln!(told, "  Il peut refuser");
        for refusal in &service.refusals {
            let _ = writeln!(told, "    {} — {}", refusal.key, text(&refusal.label));
        }
    }
    told
}

pub fn outputs(service: &Service, outputs: &Map<String, Value>) -> String {
    let value = |field: &Field| match outputs.get(&field.key) {
        None | Some(Value::Null) => "(vide)".to_owned(),
        Some(Value::Bool(yes)) => if *yes { "oui" } else { "non" }.to_owned(),
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
    };
    let lines =
        (service.outputs.iter()).map(|field| format!("{} : {}", text(&field.label), value(field)));
    lines.collect::<Vec<_>>().join("\n")
}

fn mistakes(all: &[Mistake]) -> String {
    let one = |mistake: &Mistake| {
        let why = match mistake.wrong {
            Wrong::Missing => "obligatoire, et absent",
            Wrong::Type => {
                "pas du bon type (un nombre s'écrit 12.50, une date 2027-01-31, \
                 oui ou non : oui)"
            }
            Wrong::Choice => "pas une valeur de la liste",
            Wrong::Unknown => "inconnu du service",
        };
        format!("\n  {} : {why}", mistake.field)
    };
    all.iter().map(one).collect()
}

pub fn failure(failure: &Failure) -> String {
    match failure {
        Failure::Unknown => "Ce service n'existe pas.".into(),
        Failure::Inputs(all) => format!("Ces valeurs ne vont pas :{}", mistakes(all)),
        Failure::TooBig => "Ces valeurs sont trop grosses : 1 Mio au plus.".into(),
        Failure::Refused { key, label } => {
            format!("Refusé par le service : {} ({key})", text(label))
        }
        Failure::Crashed => "Le service a planté. Un essai avec « cargo test » dit où : division \
             par zéro, nombre trop grand, unwrap…"
            .into(),
        Failure::TooLong => "Le service a dépassé 5 secondes.".into(),
        Failure::TooMuchMemory => "Le service a dépassé 64 Mio de mémoire.".into(),
        Failure::Answer(all) => format!(
            "Le service n'a pas rendu ce qu'il annonce.{}",
            mistakes(all)
        ),
    }
}

pub fn unusable(unusable: &Unusable) -> String {
    match unusable {
        Unusable::TooBig { .. } => "Le fichier est trop gros : 20 Mio au plus.".into(),
        Unusable::NotServices(why) => format!(
            "Ce n'est pas un fichier de services du CRM ({why}). Finit-il par \
             crm_service::services![…] ?"
        ),
        Unusable::Asks(all) => format!(
            "Le fichier demande quelque chose au dehors : {}. Un service n'a ni réseau, ni \
             fichiers, ni heure, ni hasard.",
            all.join(", ")
        ),
        Unusable::Unreadable(why) => unreadable(why),
        Unusable::Silent(why) => {
            format!("Le fichier ne dit pas ce qu'il contient. {}", failure(why))
        }
    }
}

fn unreadable(why: &Unreadable) -> String {
    match why {
        Unreadable::Json(why) => format!("Description illisible : {why}"),
        Unreadable::Newer(format) => {
            format!(
                "Le fichier est au format {format}, plus récent que cet outil : mettez-le à jour."
            )
        }
        Unreadable::Needs(all) => format!(
            "Le fichier demande au CRM ce qu'il ne sait pas donner : {}",
            all.join(", ")
        ),
        Unreadable::Empty => "Le fichier ne contient aucun service.".into(),
        Unreadable::TooMany(at) => format!("Trop d'éléments : {at}"),
        Unreadable::Key(key) => format!(
            "Le nom « {key} » ne va pas : des minuscules sans accent, des chiffres et _, \
             60 caractères au plus."
        ),
        Unreadable::Twice(key) => format!("Le nom « {key} » est pris deux fois."),
        Unreadable::Text(at) => format!("Texte vide ou trop long : {at}"),
        Unreadable::Choices(at) => format!("Liste sans valeur : {at}"),
    }
}
