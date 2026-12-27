//! A released program always contains its screens.

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // Development builds read them from the disk.
    if std::env::var("PROFILE").is_ok_and(|profile| profile == "release") {
        let dist = Path::new("../../web/dist");
        println!("cargo:rerun-if-changed={}", dist.display());
        assert!(
            dist.join("index.html").exists(),
            "écrans absents : lancer « npm ci » puis « npm run build » dans web/"
        );
    }
}
