use super::ui;
use dioxus::prelude::*;
use stoelendans_core::{Outcome, Record, backup_label, time_label};

/// The last moves, rollbacks and assignments.
#[component]
pub fn History(records: Vec<Record>) -> Element {
    rsx! {
        section { class: "flex flex-col gap-3",
            h2 { class: ui::HEADING, "HISTORY" }
            if records.is_empty() {
                p { class: "text-sm text-subtle italic", "Nothing has been moved or rolled back yet." }
            } else {
                div { class: "overflow-x-auto {ui::PANEL}",
                    table { class: "w-full text-left text-sm whitespace-nowrap",
                        thead { class: "text-muted",
                            tr {
                                for heading in ["Time", "Who", "Action", "Team", "From", "To", "Backup", "Result"] {
                                    th { key: "{heading}", class: "px-3 py-2 font-semibold", "{heading}" }
                                }
                            }
                        }
                        tbody {
                            for (i , record) in records.iter().enumerate() {
                                Row { key: "{i}-{record.time}", record: record.clone() }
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
    let cells = [
        time_label(&record.time),
        dash(&record.by),
        record.action.clone(),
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
        }
    }
}
