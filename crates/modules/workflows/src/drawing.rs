//! Where the steps of a workflow and the boxes of an automation are drawn. It is drawing,
//! not behaviour: moving one makes no new version.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Furthest that something can be drawn: nobody goes there by hand.
const FURTHEST: i32 = 100_000;

/// From the first corner of the drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "DrawnPlace")]
pub struct Place {
    x: i32,
    y: i32,
}

/// By key of what is drawn. The screen places the others.
pub type Places = BTreeMap<String, Place>;

/// Those of what is there, no further than anyone goes.
pub fn drawn(places: Places, is_there: impl Fn(&str) -> bool) -> Places {
    let near = |at: i32| at.clamp(-FURTHEST, FURTHEST);
    let places = places.into_iter();
    let known = places.filter(|(key, _)| is_there(key));
    let near = known.map(|(key, at)| {
        let (x, y) = (near(at.x), near(at.y));
        (key, Place { x, y })
    });
    near.collect()
}
