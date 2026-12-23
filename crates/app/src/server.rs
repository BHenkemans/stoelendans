//! Server entry point: reads the accounts, starts the poller, then serves the
//! page behind the login.

use crate::login;
use anyhow::Context;
use dioxus::prelude::*;
use dioxus::server::axum::{
    Extension, Router,
    extract::Request,
    http::{HeaderMap, StatusCode, header},
    middleware::{Next, from_fn},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use std::sync::Arc;
use stoelendans_backend::{Backups, Command, accounts::Accounts};
use tower_sessions::{
    Expiry, MemoryStore, Session, SessionManagerLayer,
    cookie::{SameSite, time::Duration},
};

/// The session key holding the logged-in name.
pub const SESSION_USER: &str = "user";

fn env_command(name: &str, default: &str) -> anyhow::Result<Command> {
    let line = std::env::var(name).unwrap_or_else(|_| default.to_string());
    Command::parse(&line).with_context(|| format!("{name} is not a command"))
}

pub fn run(app: fn() -> Element) -> anyhow::Result<()> {
    let path = std::env::var("ACCOUNTS_FILE").context("ACCOUNTS_FILE is not set")?;
    let file = std::fs::read_to_string(&path).with_context(|| format!("reading {path}"))?;
    let accounts = Arc::new(Accounts::parse(&file)?);
    let read = std::env::var("BACKUPS_COMMAND").unwrap_or_else(|_| "backups".to_string());
    let backups = Arc::new(Backups::new(
        env_command("BACKUPS_COMMAND", "backups")?,
        env_command("BACKUPS_ADMIN_COMMAND", &read)?,
    ));

    let runtime = tokio::runtime::Runtime::new()?;
    // `serve` calls the closure below again on every hot reload, so it must
    // stay cheap: the poller is started once, here.
    let _guard = runtime.enter();
    let poller = Arc::clone(&backups);
    tokio::spawn(async move { poller.poll_forever().await });
    // Sessions live in memory: a restart logs everyone out.
    let store = MemoryStore::default();

    dioxus::serve(move || {
        let (backups, accounts) = (Arc::clone(&backups), Arc::clone(&accounts));
        let store = store.clone();
        async move {
            let site = dioxus::server::router(app)
                .route("/login", get(login::page).post(login::log_in))
                .route("/logout", post(login::log_out))
                .layer(Extension(backups))
                .layer(Extension(accounts));
            Ok(protect(site, store))
        }
    })
}

/// Puts the login and the refusal of other sites' writes in front of `site`.
fn protect(site: Router, store: MemoryStore) -> Router {
    let sessions = SessionManagerLayer::new(store)
        .with_name("stoelendans_session")
        // Served over HTTPS by the proxy; browsers also accept it on localhost.
        .with_secure(true)
        .with_same_site(SameSite::Lax)
        .with_expiry(Expiry::OnInactivity(Duration::hours(12)));
    site.layer(from_fn(require_login))
        // Wraps `require_login`: it provides the `Session`.
        .layer(sessions)
        .layer(from_fn(refuse_cross_site))
}

/// Sends visitors who aren't logged in to the login page, or answers 401 on
/// `/api/`.
async fn require_login(session: Session, request: Request, next: Next) -> Response {
    let path = request.uri().path();
    // `/assets` holds the css and favicon of the login page.
    if matches!(path, "/login" | "/logout") || path.starts_with("/assets/") {
        return next.run(request).await;
    }
    let api = path.starts_with("/api/");
    match session.get::<String>(SESSION_USER).await {
        Ok(Some(_)) => next.run(request).await,
        Ok(None) if api => StatusCode::UNAUTHORIZED.into_response(),
        Ok(None) => Redirect::to("/login").into_response(),
        Err(e) => {
            eprintln!("reading the session: {e}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// Keeps other sites from starting jobs through a logged-in browser. Browsers
/// send `Origin` with every write; what sends none is no browser.
async fn refuse_cross_site(request: Request, next: Next) -> Response {
    let headers: &HeaderMap = request.headers();
    // `dx serve` proxies with its own `Host`, so no origin would ever match.
    if cfg!(debug_assertions) && headers.contains_key("x-proxied-by-dioxus") {
        return next.run(request).await;
    }
    let text = |name| headers.get(name).and_then(|v| v.to_str().ok());
    let other_site = text(header::ORIGIN)
        .is_some_and(|o| o.split_once("://").map(|(_, host)| host) != text(header::HOST));
    if other_site && !request.method().is_safe() {
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(request).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use dioxus::server::axum::body::Body;
    use tower::ServiceExt;

    async fn answer(site: &Router, request: &str, headers: &[(&str, &str)]) -> Response {
        let (method, path) = request.split_once(' ').unwrap();
        let mut request = Request::builder().method(method).uri(path);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let request = request.body(Body::empty()).unwrap();
        site.clone().oneshot(request).await.unwrap()
    }

    #[tokio::test]
    async fn only_the_logged_in_get_past_the_login_page() {
        let log_in = |session: Session| async move {
            session.insert(SESSION_USER, "luuk").await.unwrap();
        };
        let site = protect(
            Router::new()
                .route("/", get(|| async {}))
                .route("/api/snapshot", get(|| async {}))
                .route("/api/run", post(|| async {}))
                .route("/login", get(|| async {}).post(log_in)),
            MemoryStore::default(),
        );

        let page = answer(&site, "GET /", &[]).await;
        assert_eq!(page.headers()[header::LOCATION], "/login");
        for request in ["GET /api/snapshot", "POST /api/run"] {
            let status = answer(&site, request, &[]).await.status();
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{request}");
        }
        assert_eq!(answer(&site, "GET /login", &[]).await.status(), 200);

        let login = answer(&site, "POST /login", &[]).await;
        let cookie = login.headers()[header::SET_COOKIE].to_str().unwrap();
        let cookie = cookie.split(';').next().unwrap();
        for request in ["GET /", "GET /api/snapshot", "POST /api/run"] {
            let status = answer(&site, request, &[("cookie", cookie)]).await.status();
            assert_eq!(status, 200, "{request}");
        }

        // Another site's page, in the browser of someone who is logged in.
        for (origin, status) in [("https://here", 200), ("https://evil", 403), ("null", 403)] {
            let headers = [
                ("cookie", cookie),
                ("host", "here"),
                ("origin", origin),
                ("content-type", "application/json"),
            ];
            let got = answer(&site, "POST /api/run", &headers).await.status();
            assert_eq!(got, status, "{origin}");
        }
    }
}
