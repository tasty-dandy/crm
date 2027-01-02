//! Sets of zones: what a company knows of its territory. Each one comes from a file of contours
//! that its administrators bring, as the postal codes of a country or its own districts. Its
//! contours become cells, and its properties are then those of any address that is there.
//!
//! - [`contours`]: a file as it is read and kept, and the cells of a contour.
//! - [`model`]: what is chosen about it, and which of its zones are ready.
//! - [`computing`]: the cells of each file, behind.
//! - [`files`]: from when a file is sent to when its zones are saved.
//! - [`sets`]: what is saved.
//! - [`information`]: what lists, guards and reports read of the zones of a record.

mod computing;
mod contours;
mod files;
mod information;
mod maps;
mod model;
mod sets;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post};
use crm_kernel::Db;

pub use computing::work;
pub use information::measures;
pub use sets::{ZoneOfPlace, of_cell};

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/zone-sets", get(sets::list))
        .route(
            "/zone-sets/{id}",
            get(sets::show).put(sets::change).delete(sets::delete),
        )
        .route("/zone-sets/{id}/zones", get(sets::zones))
        .route(
            "/zone-files",
            post(files::receive).layer(DefaultBodyLimit::disable()),
        )
        .route(
            "/zone-files/{id}",
            get(files::show).put(files::change).delete(files::discard),
        )
        .route("/zone-files/{id}/save", post(files::save))
        .route("/zone-files/{id}/cells", get(files::cells))
        .route("/zone-files/{id}/contours", get(files::drawn))
}
