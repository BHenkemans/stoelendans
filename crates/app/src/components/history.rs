use super::ui;
use crate::api;
use dioxus::prelude::*;
use stoelendans_core::{Outcome, Record, backup_label, time_label};

/// The last moves, rollbacks, assignments and backups, with their output.
#[component]
pub fn History(records: Vec<Record>) -> Element {
    rsx! {
        section { class: "flex flex-col gap-3",
            h2 { class: ui::HEADING, "HISTORY" }
            if records.is_empty() {
                p { class: "text-sm text-subtle italic", "Nothing has been done yet." }
            } else {
                div { class: "overflow-x-auto {ui::PANEL}",
                    table { class: "w-full text-left text-sm whitespace-nowrap",
                        thead { class: "text-muted",
                            tr {
                                for heading in ["Time", "Who", "Action", "Team", "From", "To", "Backup", "Result", "Output"] {
                                    th { key: "{heading}", class: "px-3 py-2 font-semibold", "{heading}" }
                                }
                            }
                        }
                        tbody {
                            // By log and not by position: an open output stays with
                            // its row when new ones are added above it.
                            for (i , record) in records.iter().enumerate() {
                                Row {
                                    key: "{record.log.clone().unwrap_or_else(|| i.to_string())}",
                                    record: record.clone(),
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Row(record: Record) -> Element {
    let (color, result) = match record.result {
        Outcome::Ok => ("text-ok-fg", "ok"),
        Outcome::Unassigned => ("text-warn-fg", "not assigned"),
        Outcome::Failed => ("text-bad-fg", "failed"),
    };
    let dash = |value: &Option<String>| value.clone().unwrap_or_else(|| "–".to_string());
    let team = record.team.clone().or_else(|| record.team_id.clone());
    let backup = record.backup.as_deref().map(backup_label);
    let action = match record.action.as_str() {
        "now" => "back up".to_string(),
        other => other.to_string(),
    };
    let mut open = use_signal(|| false);
    let cells = [
        time_label(&record.time),
        dash(&record.by),
        action,
        dash(&team),
        dash(&record.from),
        dash(&record.to),
        dash(&backup),
    ];
    rsx! {
        tr { class: "border-t border-line",
            for (i , cell) in cells.into_iter().enumerate() {
                td { key: "{i}", class: "px-3 py-2", "{cell}" }
            }
            td { class: "px-3 py-2 font-semibold {color}", "{result}" }
            td { class: "px-3 py-1",
                if record.log.is_some() {
                    button {
                        class: ui::BUTTON,
                        r#type: "button",
                        aria_expanded: open(),
                        onclick: move |_| open.toggle(),
                        if open() {
                            "Hide"
                        } else {
                            "Show"
                        }
                    }
                }
            }
        }
        if let Some(name) = record.log.clone().filter(|_| open()) {
            tr {
                td { class: "px-3 pb-3", colspan: "9", Output { name } }
            }
        }
    }
}

/// Read when opened: the history is sent to the page often, the output is not.
#[component]
fn Output(name: String) -> Element {
    let output = use_resource(use_reactive!(|name| api::job_log(name)));
    match output() {
        None => rsx! {
            p { class: "text-subtle", "Reading…" }
        },
        Some(Err(e)) => rsx! {
            p { class: "text-bad-fg whitespace-normal", role: "alert", "{api::error_message(&e)}" }
        },
        Some(Ok(text)) => rsx! {
            // `w-0 min-w-full`: long lines scroll here instead of widening the table.
            pre { class: "w-0 min-w-full max-h-64 overflow-auto rounded-md border border-line bg-page p-3 text-xs whitespace-pre-wrap",
                "{text}"
            }
        },
    }
}
