//! What can be done with the chosen team: move it, roll it back or back it up.

use super::{ui, use_toasts};
use crate::api;
use dioxus::prelude::*;
use std::collections::BTreeMap;
use stoelendans_core::{Action, State, Station, Team, backup_label, team_at};

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Move,
    Rollback,
    Now,
}

/// Keyed by team, so every choice starts afresh for the next one. `mode` and
/// `target` live above: the map sets the target.
#[component]
pub fn ActionPanel(
    team: Team,
    state: State,
    mode: Signal<Mode>,
    target: Signal<Option<String>>,
    /// A job for this team or its seat is running.
    busy: bool,
    /// The machines running jobs work on, with the job's title.
    busy_seats: BTreeMap<String, String>,
    on_close: EventHandler,
) -> Element {
    // Empty is the latest backup, whichever that is when the job starts.
    let picked = use_signal(String::new);
    let mut fresh = use_signal(|| false);
    let mut backup_first = use_signal(|| None::<bool>);
    let mut login = use_signal(|| false);
    // What is being asked about; any other choice withdraws the question.
    let mut confirming = use_signal(|| None::<Action>);
    let toasts = use_toasts();

    let (team_id, latest) = (team.id.clone(), team.latest.clone());
    let list = use_resource(use_reactive!(|(team_id, latest)| async move {
        let _new_backups_reload = latest;
        api::team_backups(team_id).await
    }));
    let (backups, problem) = match list() {
        None => (None, None),
        Some(Ok(backups)) => (Some(backups), None),
        Some(Err(e)) => (Some(Vec::new()), Some(api::error_message(&e))),
    };
    let backups_loaded = backups.is_some();
    let backups = backups.unwrap_or_default();
    let chosen = backups
        .iter()
        .find(|b| **b == picked())
        .or_else(|| backups.first())
        .cloned();
    let explicit = chosen.clone().filter(|b| *b == picked());

    let free: Vec<_> = state
        .stations
        .iter()
        .filter(|s| team_at(&state.teams, &s.ip).is_none())
        .cloned()
        .collect();
    let usable = |s: &Station| s.connected && !busy_seats.contains_key(&s.ip);
    // The chosen seat may have been taken or gone offline since.
    let new_seat = free
        .iter()
        .find(|s| usable(s) && Some(&s.ip) == target().as_ref());
    let leftover = new_seat.and_then(|s| s.leftover.clone());
    let new_seat = new_seat.map(|s| s.ip.clone());
    let old_connected = state
        .stations
        .iter()
        .any(|s| s.connected && Some(&s.ip) == team.ip.as_ref());
    // Without any backup, a new one is the only thing there is to move.
    let no_backup = team.latest.is_none();
    let take_fresh = (fresh() || no_backup) && old_connected;

    let action = match mode() {
        Mode::Move => new_seat
            .clone()
            .filter(|_| take_fresh || chosen.is_some())
            .map(|ip| Action::Move {
                team: team.id.clone(),
                ip,
                backup: explicit.clone(),
                fresh: take_fresh,
                login: login(),
            }),
        Mode::Rollback => {
            chosen
                .clone()
                .zip(backup_first())
                .map(|(backup, first)| Action::Rollback {
                    team: team.id.clone(),
                    backup,
                    backup_first: first,
                    login: login(),
                })
        }
        Mode::Now => team.ip.as_ref().map(|_| Action::Now {
            team: team.id.clone(),
        }),
    };
    let button = match mode() {
        Mode::Move => match &new_seat {
            Some(ip) => format!("Move {} to {ip}", team.name),
            None => format!("Move {}", team.name),
        },
        Mode::Rollback => match &chosen {
            Some(backup) => format!("Roll back {} to {}", team.name, backup_label(backup)),
            None => format!("Roll back {}", team.name),
        },
        Mode::Now => format!("Back up {} now", team.name),
    };
    let asking = !busy && action.is_some() && *confirming.read() == action;
    let name = &team.name;
    let backup = chosen.as_deref().map(backup_label).unwrap_or_default();
    // What a move or rollback overwrites, spelled out before it happens.
    let (consequences, yes) = match &action {
        Some(Action::Move {
            ip, fresh, login, ..
        }) => {
            let old = team.ip.as_deref();
            let mut lines = vec![if *fresh {
                format!(
                    "{} is logged out and backed up. That backup replaces the files on {ip}.",
                    old.unwrap_or_default()
                )
            } else {
                format!("The files on {ip} are replaced with the backup of {backup}.")
            }];
            if let Some(old) = old.filter(|_| *fresh) {
                lines.push(match backups.first() {
                    Some(latest) => format!(
                        "If {old} cannot be reached, the backup of {} is used instead.",
                        backup_label(latest)
                    ),
                    None => format!(
                        "If {old} cannot be reached, nothing is moved: there is no earlier backup."
                    ),
                });
            }
            if let Some(old) = old.filter(|_| !*fresh) {
                lines.push(format!(
                    "Work done on {old} after that backup is not taken along."
                ));
            }
            lines.push(format!("Anyone logged in on {ip} is logged out."));
            lines.push(format!("{name} is assigned to {ip}."));
            if *login {
                lines.push("The team is logged in afterwards.".to_string());
            }
            (lines, format!("Yes, replace the files on {ip}"))
        }
        Some(Action::Rollback {
            backup_first,
            login,
            ..
        }) => {
            let mut lines = vec![
                format!("{name} is logged out."),
                format!("Their files are replaced with the backup of {backup}."),
                if *backup_first {
                    "The current files are backed up first, so you can go back to them.".to_string()
                } else {
                    "Everything changed since the last backup is lost.".to_string()
                },
            ];
            if *login {
                lines.push("The team is logged in afterwards.".to_string());
            }
            (lines, format!("Yes, roll back {name}"))
        }
        _ => (Vec::new(), String::new()),
    };

    let start = move |action: Action| {
        spawn(async move {
            match api::run(action).await {
                Ok(()) => {
                    toasts.info("Started. Follow it under Jobs.");
                    // Done choosing: the machines show as busy from here on.
                    on_close.call(());
                }
                Err(e) => {
                    toasts.error(api::error_message(&e));
                }
            }
        });
    };

    rsx! {
        section { id: "panel", class: "flex flex-col gap-4 p-4 {ui::PANEL}",
            div { class: "flex items-start justify-between gap-4",
                div { class: "min-w-0",
                    h2 { class: "truncate text-lg font-bold", "{team.name}" }
                    p { class: "text-sm text-muted",
                        if let Some(ip) = &team.ip {
                            "Seat {ip}"
                            if !old_connected {
                                " (offline)"
                            }
                        } else {
                            "No seat"
                        }
                    }
                }
                button {
                    class: ui::BUTTON,
                    r#type: "button",
                    aria_label: "Close",
                    onclick: move |_| on_close.call(()),
                    "✕"
                }
            }
            if no_backup {
                p {
                    class: "rounded-lg border border-warn-line bg-warn-bg px-4 py-3 text-sm font-medium text-warn-fg",
                    role: "alert",
                    "There is no backup of {team.name} yet, so there is nothing to roll back to. "
                    if old_connected {
                        "Use “Back up now” to make one; a move takes a fresh backup of their seat."
                    } else {
                        "Their seat cannot be reached to make one."
                    }
                }
            }
            div {
                class: "flex w-fit gap-0.5 rounded-md border border-edge bg-panel/60 p-0.5",
                role: "group",
                aria_label: "What to do",
                for (value , label) in [(Mode::Move, "Move"), (Mode::Rollback, "Roll back"), (Mode::Now, "Back up now")] {
                    button {
                        key: "{label}",
                        class: "rounded px-3 py-1 text-sm text-subtle hover:text-fg disabled:cursor-default disabled:opacity-40 disabled:hover:text-subtle aria-pressed:bg-raised aria-pressed:text-fg",
                        r#type: "button",
                        disabled: value == Mode::Rollback && no_backup,
                        aria_pressed: mode() == value,
                        onclick: move |_| {
                            confirming.set(None);
                            mode.set(value);
                        },
                        "{label}"
                    }
                }
            }

            if mode() == Mode::Move {
                label { class: "flex flex-col gap-1 text-sm",
                    "New seat (or click a free seat on the map)"
                    select {
                        class: ui::INPUT,
                        onchange: move |e| target.set(Some(e.value()).filter(|v| !v.is_empty())),
                        option { value: "", selected: new_seat.is_none(), "Choose a seat…" }
                        for station in free.iter() {
                            option {
                                key: "{station.ip}",
                                value: "{station.ip}",
                                disabled: !usable(station),
                                selected: new_seat.as_ref() == Some(&station.ip),
                                "{station.ip}"
                                if !station.connected {
                                    " (offline)"
                                }
                                if busy_seats.contains_key(&station.ip) {
                                    " (busy)"
                                }
                                if let Some(other) = &station.leftover {
                                    " (still has the files of {other})"
                                }
                            }
                        }
                    }
                }
                if let Some(other) = &leftover {
                    p { class: "text-sm text-warn-fg", "That seat still holds the files of {other}. Moving replaces them." }
                }
                if old_connected {
                    fieldset { class: "flex flex-col gap-1 text-sm",
                        legend { class: "sr-only", "Which files to take along" }
                        Radio {
                            name: "source",
                            disabled: no_backup,
                            checked: !take_fresh,
                            onchange: move |_| fresh.set(false),
                            "Use the latest backup"
                        }
                        Radio {
                            name: "source",
                            checked: take_fresh,
                            onchange: move |_| fresh.set(true),
                            "Log out the old seat and take a fresh backup first"
                        }
                    }
                }
            }

            if mode() == Mode::Rollback || (mode() == Mode::Move && !take_fresh) {
                if !backups_loaded {
                    p { class: "text-sm text-subtle", "Reading the backups…" }
                } else if let Some(problem) = &problem {
                    p { class: "text-sm text-bad-fg", role: "alert", "{problem}" }
                } else if backups.is_empty() {
                    p { class: "text-sm text-bad-fg", "There is no backup of this team yet." }
                } else {
                    BackupPicker { backups: backups.clone(), picked }
                }
            }

            if mode() == Mode::Rollback {
                fieldset { class: "flex flex-col gap-1 text-sm",
                    legend { class: "sr-only", "Keep the current files?" }
                    Radio {
                        name: "before",
                        checked: backup_first() == Some(true),
                        onchange: move |_| backup_first.set(Some(true)),
                        "Take a backup first"
                    }
                    Radio {
                        name: "before",
                        checked: backup_first() == Some(false),
                        onchange: move |_| backup_first.set(Some(false)),
                        "Roll back immediately: changes since the last backup are lost to the team"
                    }
                }
            }

            if mode() != Mode::Now {
                label { class: "flex items-center gap-2 text-sm",
                    input {
                        r#type: "checkbox",
                        class: "size-4 accent-emerald-600",
                        checked: login(),
                        onchange: move |e| login.set(e.checked()),
                    }
                    "Log the team in afterwards"
                }
            }

            if busy {
                p { class: "text-sm text-muted", "A job for this team or its seat is running." }
            }
            if asking {
                div {
                    class: "flex flex-col gap-3 rounded-lg border border-warn-line bg-warn-bg p-4 text-sm text-warn-fg",
                    role: "group",
                    aria_label: "Confirm",
                    p { class: "font-semibold", "{button}?" }
                    ul { class: "list-disc pl-5",
                        for line in consequences {
                            li { key: "{line}", "{line}" }
                        }
                    }
                    div { class: "flex flex-wrap gap-2",
                        button {
                            class: "{ui::BUTTON} text-fg",
                            r#type: "button",
                            // Focused, so that Enter on the keyboard does the harmless thing.
                            onmounted: move |e| async move {
                                let _ = e.set_focus(true).await;
                            },
                            onclick: move |_| confirming.set(None),
                            "Cancel"
                        }
                        button {
                            class: "rounded-md bg-red-600 px-3 py-1.5 text-sm font-semibold text-white hover:bg-red-500",
                            r#type: "button",
                            onclick: move |_| {
                                if let Some(action) = confirming.take() {
                                    start(action);
                                }
                            },
                            "{yes}"
                        }
                    }
                }
            } else {
                button {
                    class: ui::BUTTON_SAVE,
                    r#type: "button",
                    disabled: busy || action.is_none(),
                    onclick: move |_| match action.clone() {
                        // A backup changes nothing on the machine.
                        Some(action @ Action::Now { .. }) => start(action),
                        action => confirming.set(action),
                    },
                    "{button}"
                }
            }
        }
    }
}

#[component]
fn BackupPicker(backups: Vec<String>, picked: Signal<String>) -> Element {
    rsx! {
        label { class: "flex flex-col gap-1 text-sm",
            "Backup"
            select { class: ui::INPUT, onchange: move |e| picked.set(e.value()),
                for (i , backup) in backups.iter().enumerate() {
                    option {
                        key: "{backup}",
                        value: "{backup}",
                        selected: *picked.read() == *backup,
                        if i == 0 {
                            "Latest: "
                        }
                        "{backup_label(backup)}"
                    }
                }
            }
        }
    }
}

#[component]
fn Radio(
    name: String,
    checked: bool,
    onchange: EventHandler,
    #[props(default)] disabled: bool,
    children: Element,
) -> Element {
    rsx! {
        label {
            class: "flex items-center gap-2",
            class: if disabled { "opacity-50" },
            input {
                disabled,
                r#type: "radio",
                class: "size-4 accent-emerald-600",
                name,
                checked,
                onchange: move |_| onchange.call(()),
            }
            {children}
        }
    }
}
