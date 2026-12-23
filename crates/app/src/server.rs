//! Server entry point: reads the accounts, starts the poller, then serves the
//! page behind the login.

use crate::login;
use anyhow::Context;
use dioxus::prelude::*;
use dioxus::server::axum::{
    Extension,
    extract::Request,
    http::{HeaderMap, StatusCode, header},
    middleware::{Next, from_fn},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use std::sync::Arc;
use stoelendans_backend::{Backups, Command, accounts::Accounts, csrf};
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
    let sessions = SessionManagerLayer::new(MemoryStore::default())
        .with_name("stoelendans_session")
        // Served over HTTPS by the proxy; browsers also accept it on localhost.
        .with_secure(true)
        .with_same_site(SameSite::Lax)
        .with_expiry(Expiry::OnInactivity(Duration::hours(12)));

    dioxus::serve(move || {
        let (backups, accounts) = (Arc::clone(&backups), Arc::clone(&accounts));
        let sessions = sessions.clone();
        async move {
            Ok(dioxus::server::router(app)
                .route("/login", get(login::page).post(login::log_in))
                .route("/logout", post(login::log_out))
                .layer(Extension(backups))
                .layer(Extension(accounts))
                .layer(from_fn(require_login))
                // Wraps `require_login`: it provides the `Session`.
                .layer(sessions)
                .layer(from_fn(refuse_cross_site)))
        }
    })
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

async fn refuse_cross_site(request: Request, next: Next) -> Response {
    // `dx serve` proxies with its own `Host`, so no origin would ever match.
    if cfg!(debug_assertions) && request.headers().contains_key("x-proxied-by-dioxus") {
        return next.run(request).await;
    }
    let headers: &HeaderMap = request.headers();
    let text = |name| headers.get(name).and_then(|v| v.to_str().ok());
    if csrf::is_cross_site_write(
        request.method().is_safe(),
        text(header::ORIGIN),
        text(header::HOST),
        text(header::CONTENT_TYPE),
    ) {
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(request).await
}
