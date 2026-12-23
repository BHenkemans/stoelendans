//! Server functions: the page's only way to the backend.

use dioxus::fullstack::ServerEvents;
use dioxus::prelude::*;
use stoelendans_core::{Action, Snapshot};
#[cfg(feature = "server")]
use {
    crate::server::SESSION_USER,
    dioxus::server::axum::{BoxError, Extension},
    std::sync::Arc,
    stoelendans_backend::Backups,
    tokio_stream::{StreamExt, wrappers::WatchStream},
    tower_sessions::Session,
};

/// The logged-in name.
#[get("/api/me", session: Session)]
pub async fn me() -> Result<Option<String>, ServerFnError> {
    session
        .get::<String>(SESSION_USER)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))
}

#[get("/api/snapshot", backups: Extension<Arc<Backups>>)]
pub async fn snapshot() -> Result<Snapshot, ServerFnError> {
    Ok(backups.snapshot())
}

/// The current snapshot, then every change, until the browser leaves.
#[get("/api/snapshots", backups: Extension<Arc<Backups>>)]
pub async fn snapshots() -> Result<ServerEvents<Snapshot>, ServerFnError> {
    let updates = WatchStream::new(backups.subscribe());
    // Nobody may have been watching: the state can be old.
    backups.refresh();
    Ok(ServerEvents::from_stream(updates.map(Ok::<_, BoxError>)))
}

/// Newest first.
#[post("/api/team-backups", backups: Extension<Arc<Backups>>)]
pub async fn team_backups(team: String) -> Result<Vec<String>, ServerFnError> {
    backups
        .team_backups(&team)
        .await
        .map_err(|e| ServerFnError::new(format!("{e:#}")))
}

/// The saved output of a line in the history.
#[post("/api/log", backups: Extension<Arc<Backups>>)]
pub async fn job_log(name: String) -> Result<String, ServerFnError> {
    backups
        .log(&name)
        .await
        .map_err(|e| ServerFnError::new(format!("{e:#}")))
}

/// Starts a job in the name of whoever is logged in.
#[post("/api/run", session: Session, backups: Extension<Arc<Backups>>)]
pub async fn run(action: Action) -> Result<(), ServerFnError> {
    let user = session
        .get::<String>(SESSION_USER)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?
        .ok_or_else(|| ServerFnError::new("Log in again."))?;
    backups.start(action, &user).map_err(ServerFnError::new)?;
    Ok(())
}

/// What a person should read: the server's own message, without Dioxus's
/// "error running server function" wrapping around it.
pub fn error_message(error: &ServerFnError) -> String {
    match error {
        ServerFnError::ServerError { message, .. } => message.clone(),
        other => other.to_string(),
    }
}
