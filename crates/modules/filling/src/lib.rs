//! What the settings of several modules have in common, once people set how something is
//! filled in or asked: copies of what a record says, texts with holes, and buttons. It is
//! no module: it keeps nothing, and each module has its own settings.

mod buttons;
pub mod copies;
mod reason;
pub mod texts;
mod writing;

use crm_guards::{Catalogue, Information};

pub use buttons::{check_holes, check_press, check_question, may_press, written};
pub use reason::Reason;

/// The place of what is copied, and the key of the field there: `record` and
/// `extended.size` for `record.extended.size`, `made.delivery` and `name` for
/// `made.delivery.fields.name`. A place can have dots too.
pub fn copied(source: &str) -> Option<(&str, &str)> {
    let (rest, key) = source.rsplit_once('.')?;
    match rest.rsplit_once('.')? {
        (place, "fields") => Some((place, key)),
        (place, "extended") => Some((place, &source[place.len() + 1..])),
        _ => None,
    }
}

/// The information of a record whose change can be told. The rows linked to it have
/// events of their own.
pub fn changing<'a>(catalogue: &'a Catalogue, object: &str, key: &str) -> Option<&'a Information> {
    let field = crm_guards::find(catalogue.all_of(object), key).ok()?;
    (!field.of_link && field.told_in().is_some()).then_some(field)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_can_have_dots() {
        for (source, expected) in [
            ("record.fields.name", Some(("record", "name"))),
            ("record.extended.size", Some(("record", "extended.size"))),
            (
                "record.extended.site.extended.size",
                Some(("record.extended.site", "extended.size")),
            ),
            (
                "event.m_x:deal.fields.name",
                Some(("event.m_x:deal", "name")),
            ),
            ("record", None),
            ("record.group", None),
        ] {
            assert_eq!(copied(source), expected, "{source}");
        }
    }
}
