//! A git service on this machine: the real program, behind a key.

use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, Method, Response, StatusCode, Uri};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use uuid::Uuid;

pub const KEY: &str = "writes";
/// Only opens to read.
pub const READER: &str = "reads";

pub struct GitService {
    pub address: String,
    folder: std::path::PathBuf,
    /// The one that writes.
    pub key: Mutex<String>,
    pub trouble: Mutex<Trouble>,
}

/// What goes wrong when something is sent.
#[derive(Clone, Copy, PartialEq)]
pub enum Trouble {
    No,
    /// Nothing is taken.
    Down,
    /// All is taken, but nobody hears of it.
    LostAnswer,
}

impl GitService {
    pub async fn start() -> Arc<Self> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let folder = std::env::temp_dir().join(format!("crm-git-{}", Uuid::now_v7()));
        std::fs::create_dir(&folder).unwrap();
        let service = Arc::new(Self {
            address: format!("http://{}", listener.local_addr().unwrap()),
            folder,
            key: Mutex::new(KEY.to_owned()),
            trouble: Mutex::new(Trouble::No),
        });
        let router = Router::new().fallback(serve).with_state(service.clone());
        tokio::spawn(async move { axum::serve(listener, router).await });
        service
    }

    /// Makes an empty repository, and returns its address.
    pub async fn repository(&self, name: &str) -> String {
        let folder = self.folder.join(format!("{name}.git"));
        run(
            &self.folder,
            &["init", "--bare", "-q", folder.to_str().unwrap()],
        )
        .await;
        run(&folder, &["config", "http.receivepack", "true"]).await;
        format!("{}/{name}", self.address)
    }

    /// Runs git in a repository.
    pub async fn git(&self, name: &str, arguments: &[&str]) -> String {
        run(&self.folder.join(format!("{name}.git")), arguments).await
    }
}

impl Drop for GitService {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

async fn run(folder: &Path, arguments: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(folder)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
        .args(arguments)
        .output()
        .await
        .unwrap();
    assert!(output.status.success(), "git {arguments:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn answer(status: StatusCode) -> Response<axum::body::Body> {
    let mut answer = Response::new(axum::body::Body::empty());
    *answer.status_mut() = status;
    answer
}

async fn serve(
    State(service): State<Arc<GitService>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response<axum::body::Body> {
    let given = headers.get("authorization").and_then(|v| v.to_str().ok());
    let is = |key: &str| {
        given
            == Some(&format!(
                "Basic {}",
                BASE64_STANDARD.encode(format!("git:{key}"))
            ))
    };
    let query = uri.query().unwrap_or_default();
    if is(READER) && query.contains("receive-pack") {
        return answer(StatusCode::FORBIDDEN);
    }
    let key = service.key.lock().unwrap().clone();
    if !is(&key) && !is(READER) {
        return answer(StatusCode::UNAUTHORIZED);
    }
    // As many services do for a short address.
    if !uri.path().contains(".git/") {
        return answer(StatusCode::MOVED_PERMANENTLY);
    }
    let trouble = match method {
        Method::POST => *service.trouble.lock().unwrap(),
        _ => Trouble::No,
    };
    if trouble == Trouble::Down {
        return answer(StatusCode::BAD_GATEWAY);
    }
    let mut child = Command::new("git")
        .arg("http-backend")
        .env("GIT_PROJECT_ROOT", &service.folder)
        .env("GIT_HTTP_EXPORT_ALL", "1")
        .env("REQUEST_METHOD", method.as_str())
        .env("PATH_INFO", uri.path())
        .env("QUERY_STRING", query)
        .env("CONTENT_LENGTH", body.len().to_string())
        .env(
            "CONTENT_TYPE",
            headers
                .get("content-type")
                .map_or("", |v| v.to_str().unwrap()),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input.write_all(&body).await.unwrap();
    drop(input);
    let output = child.wait_with_output().await.unwrap().stdout;
    if trouble == Trouble::LostAnswer {
        return answer(StatusCode::BAD_GATEWAY);
    }
    let end = output.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let mut response = Response::builder();
    for line in std::str::from_utf8(&output[..end]).unwrap().lines() {
        let (name, value) = line.split_once(": ").unwrap();
        response = if name == "Status" {
            response.status(value[..3].parse::<u16>().unwrap())
        } else {
            response.header(name, value)
        };
    }
    response.body(output[end + 4..].to_vec().into()).unwrap()
}
