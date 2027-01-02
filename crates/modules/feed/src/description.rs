//! What the programs read first: the tables, their columns and the ways between them.

use std::fmt::Write;

use crm_kernel::culture::{Labels, Language};
use serde_json::json;

use crate::links::ways;
use crate::tables::{Column, Table, Type};

const NAMESPACE: &str = "CRM";
const CONTAINER: &str = "Data";

fn kind(column: &Column) -> &'static str {
    match column.kind {
        Type::Text => "Type=\"Edm.String\"",
        Type::Number => "Type=\"Edm.Decimal\" Scale=\"variable\"",
        Type::Integer => "Type=\"Edm.Int32\"",
        Type::Boolean => "Type=\"Edm.Boolean\"",
        Type::Date => "Type=\"Edm.Date\"",
        Type::Moment => "Type=\"Edm.DateTimeOffset\" Precision=\"6\"",
        Type::Id => "Type=\"Edm.Guid\"",
    }
}

/// For an attribute. What XML cannot have at all is left out.
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for one in text.chars() {
        match one {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' | '\r' | '\t' => out.push(' '),
            one if one.is_control() || matches!(one, '\u{fffe}' | '\u{ffff}') => {}
            one => out.push(one),
        }
    }
    out
}

/// What people call it, in the language of the company.
fn told(labels: &Labels, language: Language) -> &str {
    let any = labels.iter().next().map_or("", |(_, name)| name);
    labels.get(language).unwrap_or(any)
}

fn description(text: &str) -> String {
    format!(
        "<Annotation Term=\"Core.Description\" String=\"{}\"/>",
        escaped(text)
    )
}

/// In CSDL, for the programs.
pub fn metadata(tables: &[Table], language: Language) -> String {
    let personal = crm_schemas::PERSONAL_NAMES.get(language);
    let mut types = String::new();
    let mut sets = String::new();
    for table in tables {
        let name = &table.name;
        let _ = write!(types, "<EntityType Name=\"{name}\"><Key>");
        for key in table.key() {
            let _ = write!(types, "<PropertyRef Name=\"{}\"/>", key.name);
        }
        types.push_str("</Key>");
        for (at, column) in table.columns.iter().enumerate() {
            let needed = match at < table.keys {
                true => " Nullable=\"false\"",
                false => "",
            };
            let label = told(&column.labels, language);
            let label = match column.personal {
                true => format!("{label} — {personal}"),
                false => label.to_owned(),
            };
            let _ = write!(
                types,
                "<Property Name=\"{}\" {}{needed}>{}</Property>",
                column.name,
                kind(column),
                description(&label)
            );
        }
        let _ = write!(
            sets,
            "<EntitySet Name=\"{name}\" EntityType=\"{NAMESPACE}.{name}\">"
        );
        for way in ways(tables, table) {
            let to = &way.to.name;
            // One that a field hides has no other side.
            let back = ways(tables, way.to).iter().any(|one| one.name == way.back);
            let partner = match back {
                true => format!(" Partner=\"{}\"", way.back),
                false => String::new(),
            };
            if way.many {
                let _ = write!(
                    types,
                    "<NavigationProperty Name=\"{}\" \
                     Type=\"Collection({NAMESPACE}.{to})\"{partner}/>",
                    way.name
                );
            } else {
                // A part of the key always has a value, so what it leads to is always there.
                let needed = match table.key().iter().any(|key| key.name == way.here.name) {
                    true => " Nullable=\"false\"",
                    false => "",
                };
                let _ = write!(
                    types,
                    "<NavigationProperty Name=\"{}\" Type=\"{NAMESPACE}.{to}\"{needed}{partner}>\
                     <ReferentialConstraint Property=\"{}\" ReferencedProperty=\"{}\"/>\
                     </NavigationProperty>",
                    way.name, way.here.name, way.there.name
                );
            }
            let _ = write!(
                sets,
                "<NavigationPropertyBinding Path=\"{}\" Target=\"{to}\"/>",
                way.name
            );
        }
        let label = description(told(&table.labels, language));
        let _ = write!(types, "{label}</EntityType>");
        let _ = write!(sets, "{label}</EntitySet>");
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
         <edmx:Edmx Version=\"4.0\" xmlns:edmx=\"http://docs.oasis-open.org/odata/ns/edmx\">\
         <edmx:Reference Uri=\"https://oasis-tcs.github.io/odata-vocabularies/vocabularies/\
         Org.OData.Core.V1.xml\">\
         <edmx:Include Namespace=\"Org.OData.Core.V1\" Alias=\"Core\"/></edmx:Reference>\
         <edmx:DataServices>\
         <Schema Namespace=\"{NAMESPACE}\" xmlns=\"http://docs.oasis-open.org/odata/ns/edm\">\
         {types}<EntityContainer Name=\"{CONTAINER}\">{sets}</EntityContainer>\
         </Schema></edmx:DataServices></edmx:Edmx>"
    )
}

/// The list of the tables, under this address.
pub fn service(tables: &[Table], base: &str, language: Language) -> String {
    let tables = tables.iter().map(|table| {
        json!({
            "name": table.name,
            "kind": "EntitySet",
            "url": table.name,
            "title": told(&table.labels, language),
        })
    });
    json!({
        "@odata.context": format!("{base}/$metadata"),
        "value": tables.collect::<Vec<_>>(),
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::sample;

    #[test]
    fn a_name_never_breaks_the_description() {
        let mut table = sample();
        table.columns[1].labels = Labels::in_every_language("A \"b\" <c> & d\u{1}\n");
        table.columns[1].personal = true;
        let told = metadata(&[table], Language::En);
        let expected = "String=\"A &quot;b&quot; &lt;c&gt; &amp; d  — Personal data (GDPR)\"";
        assert!(told.contains(expected), "{told}");
    }

    #[test]
    fn a_link_is_told_from_both_sides() {
        let told = metadata(&[sample()], Language::En);
        for expected in [
            "<NavigationProperty Name=\"group_id__link\" Type=\"CRM.account\" \
             Partner=\"account__group_id\"><ReferentialConstraint Property=\"group_id\" \
             ReferencedProperty=\"id\"/>",
            "<NavigationProperty Name=\"account__group_id\" Type=\"Collection(CRM.account)\" \
             Partner=\"group_id__link\"/>",
            "<NavigationPropertyBinding Path=\"group_id__link\" Target=\"account\"/>",
        ] {
            assert!(told.contains(expected), "{told}");
        }
    }
}
