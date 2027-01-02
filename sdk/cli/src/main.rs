//! Builds, checks and tries a file of CRM services, in the very box where the CRM runs them.

mod told;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Instant;

use anyhow::{Context as _, bail};
use clap::{Args, Parser, Subcommand};
use crm_sandbox::{Kind, RustFile, Service};
use serde_json::{Map, Value};

const TARGET: &str = "wasm32v1-none";

#[derive(Parser)]
#[command(
    name = "crm-service",
    about = "Construit, vérifie et essaie un fichier de services du CRM, sans le CRM"
)]
struct Cli {
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Construit le fichier, le vérifie comme le fera le CRM, et montre ce qu'il contient
    Check {
        #[command(flatten)]
        from: From,
        /// Copie le fichier vérifié à cet endroit, pour le publier
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Essaie un service avec des valeurs, par exemple :
    /// crm-service try calculate_price quantity=4 unit_price=120.00
    Try {
        #[command(flatten)]
        from: From,
        /// La clé du service
        service: String,
        /// Les valeurs, chacune sous la forme clé=valeur
        values: Vec<String>,
    },
}

#[derive(Args)]
struct From {
    /// Un fichier .wasm déjà construit, au lieu de construire le projet du dossier courant
    #[arg(long)]
    file: Option<PathBuf>,
}

fn main() -> ExitCode {
    let done = match Cli::parse().command {
        Action::Check { from, out } => check(from, out.as_deref()),
        Action::Try {
            from,
            service,
            values,
        } => attempt(from, &service, &values),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

fn check(from: From, out: Option<&Path>) -> anyhow::Result<()> {
    let (path, file) = open(from)?;
    for service in &file.description().services {
        println!("{}", told::service(service));
    }
    let size = std::fs::metadata(&path)?.len().div_ceil(1024);
    println!(
        "Fichier valable pour le CRM : {} ({size} Kio)",
        path.display()
    );
    if let Some(out) = out {
        std::fs::copy(&path, out).with_context(|| format!("écriture de {}", out.display()))?;
        println!("Copié dans {}", out.display());
    }
    Ok(())
}

fn attempt(from: From, key: &str, values: &[String]) -> anyhow::Result<()> {
    let (_, file) = open(from)?;
    let Some(service) = file.description().service(key) else {
        let services = file.description().services.iter();
        let known: Vec<_> = services.map(|service| service.key.as_str()).collect();
        bail!("pas de service « {key} » : il y a {}", known.join(", "));
    };
    let inputs = read(service, values)?;
    let start = Instant::now();
    let answer = file.call(key, &inputs);
    let time = start.elapsed().as_secs_f64() * 1000.0;
    match answer {
        Ok(outputs) => {
            println!("{}\n{time:.1} ms", told::outputs(service, &outputs));
            Ok(())
        }
        Err(failure) => bail!("{}", told::failure(&failure)),
    }
}

/// `quantity=4`: everything is a text, except yes or no.
fn read(service: &Service, values: &[String]) -> anyhow::Result<Map<String, Value>> {
    let mut inputs = Map::new();
    for one in values {
        let (key, text) =
            (one.split_once('=')).with_context(|| format!("« {one} » : écrivez clé=valeur"))?;
        let kind = service.inputs.iter().find(|field| field.key == key);
        let value = match (kind.map(|field| field.kind), text) {
            (Some(Kind::YesNo), "oui" | "yes" | "true") => true.into(),
            (Some(Kind::YesNo), "non" | "no" | "false") => false.into(),
            _ => text.into(),
        };
        inputs.insert(key.to_owned(), value);
    }
    Ok(inputs)
}

fn open(from: From) -> anyhow::Result<(PathBuf, RustFile)> {
    let path = from.file.map_or_else(build, Ok)?;
    let bytes = std::fs::read(&path).with_context(|| format!("lecture de {}", path.display()))?;
    let file = RustFile::open(&bytes)
        .map_err(|unusable| anyhow::anyhow!("{}", told::unusable(&unusable)))?;
    Ok((path, file))
}

/// Builds the project of the current folder, and finds the file that comes out.
fn build() -> anyhow::Result<PathBuf> {
    let built = Command::new("cargo")
        .args(["build", "--release", "--target", TARGET])
        .arg("--message-format=json-render-diagnostics")
        .stderr(Stdio::inherit())
        .output()
        .context("cargo est introuvable")?;
    if !built.status.success() {
        bail!(
            "Le fichier ne se construit pas.\n\
             Un service ne voit que les valeurs qu'on lui donne : ni réseau, ni fichiers, ni \
             heure, ni hasard. « std » n'existe donc pas ici ; utilisez « core », « alloc » et \
             « crm_service::prelude ».\n\
             S'il manque la cible : rustup target add {TARGET}"
        );
    }
    let mut files = (built.stdout.split(|byte| *byte == b'\n'))
        .filter_map(|line| serde_json::from_slice::<Value>(line).ok())
        .filter_map(|message| message["filenames"].as_array().cloned())
        .flatten()
        .filter_map(|name| name.as_str().map(PathBuf::from));
    (files.rfind(|path| path.extension().is_some_and(|end| end == "wasm")))
        .context("aucun .wasm : il faut crate-type = [\"cdylib\", \"rlib\"] dans Cargo.toml")
}
