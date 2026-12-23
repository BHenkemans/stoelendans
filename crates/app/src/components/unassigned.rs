use super::{SeatNumber, ui};
use dioxus::prelude::*;
use std::collections::BTreeSet;
use stoelendans_core::{Action, State};

/// Teams whose files were moved while loom could not record the seat, for as
/// long as it has not, whoever moved them and however long ago.
#[component]
pub fn Unassigned(
    state: State,
    /// Teams a running job touches.
    busy: BTreeSet<String>,
    on_assign: EventHandler<Action>,
) -> Element {
    let teams = state.teams.into_iter().filter(|t| t.unassigned);
    rsx! {
        section { class: "flex flex-col gap-3",
            h2 { class: ui::HEADING, "SEAT NOT ASSIGNED" }
            for (team , ip) in teams.filter_map(|t| t.ip.clone().map(|ip| (t, ip))) {
                div {
                    key: "{team.id}",
                    class: "flex flex-wrap items-center gap-4 rounded-lg border border-warn-line bg-warn-bg px-4 py-3",
                    SeatNumber { ip: ip.clone() }
                    div { class: "min-w-0 flex-1",
                        div { class: "font-semibold", "{team.name}" }
                        div { class: "text-sm text-warn-fg",
                            "The files are on {ip}, but loom does not know the team sits there. "
                            if !state.loom {
                                "Assign the seat when loom is back."
                            }
                        }
                    }
                    button {
                        class: ui::BUTTON_OK,
                        r#type: "button",
                        disabled: !state.loom || busy.contains(&team.id),
                        onclick: move |_| {
                            on_assign
                                .call(Action::Assign {
                                    team: team.id.clone(),
                                    ip: ip.clone(),
                                })
                        },
                        "Assign seat"
                    }
                }
            }
        }
    }
}
