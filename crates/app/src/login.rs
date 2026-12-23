//! `GET`/`POST /login` and `POST /logout`: a small server-rendered login page
//! and the session behind it.

use crate::components::ui::{BUTTON_SAVE, INPUT, PANEL};
use crate::prefs::THEME_SCRIPT;
use crate::server::SESSION_USER;
use crate::{FAVICON, TAILWIND_CSS};
use dioxus::server::axum::{
    Extension, Form,
    http::StatusCode,
    response::{Html, IntoResponse, Redirect, Response},
};
use std::{collections::HashMap, sync::Arc};
use stoelendans_backend::accounts::Accounts;
use tower_sessions::Session;

pub async fn page() -> Html<String> {
    render(None)
}

pub async fn log_in(
    session: Session,
    Extension(accounts): Extension<Arc<Accounts>>,
    Form(mut form): Form<HashMap<String, String>>,
) -> Response {
    let name = form.remove("name").unwrap_or_default();
    let password = form.remove("password").unwrap_or_default();
    // Hashing takes a while on purpose: off the async threads.
    let user = tokio::task::spawn_blocking(move || accounts.check(&name, &password)).await;
    let failed = |e: &dyn std::fmt::Display| {
        eprintln!("logging in: {e}");
        StatusCode::INTERNAL_SERVER_ERROR.into_response()
    };
    match user {
        Ok(Some(user)) => {
            // A new id at login: no session fixation.
            let saved = match session.cycle_id().await {
                Ok(()) => session.insert(SESSION_USER, user).await,
                Err(e) => Err(e),
            };
            match saved {
                Ok(()) => Redirect::to("/").into_response(),
                Err(e) => failed(&e),
            }
        }
        Ok(None) => (
            StatusCode::UNAUTHORIZED,
            render(Some("Wrong name or password.")),
        )
            .into_response(),
        Err(e) => failed(&e),
    }
}

pub async fn log_out(session: Session) -> Response {
    match session.flush().await {
        Ok(()) => Redirect::to("/login").into_response(),
        Err(e) => {
            eprintln!("logging out: {e}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// Only static strings are interpolated.
fn render(problem: Option<&'static str>) -> Html<String> {
    let problem = problem
        .map(|p| format!(r#"<p class="text-sm text-bad-fg" role="alert">{p}</p>"#))
        .unwrap_or_default();
    Html(format!(
        r#"<!DOCTYPE html>
<html lang="en"><head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Log in · Stoelendans</title>
<script>{THEME_SCRIPT}</script>
<link rel="icon" href="{FAVICON}"><link rel="stylesheet" href="{TAILWIND_CSS}">
</head><body>
<main class="mx-auto flex max-w-xl flex-col gap-4 px-6 py-8">
<h1 class="text-xl font-bold">🪑 Stoelendans</h1>
<form method="post" action="/login" class="flex flex-col gap-3 p-4 {PANEL}">
<label class="flex flex-col gap-1 text-sm">Name
<input class="{INPUT}" name="name" autocomplete="username" autocapitalize="none" autofocus required></label>
<label class="flex flex-col gap-1 text-sm">Password
<input class="{INPUT}" type="password" name="password" autocomplete="current-password" required></label>
{problem}
<button class="{BUTTON_SAVE}" type="submit">Log in</button>
</form></main></body></html>"#
    ))
}
