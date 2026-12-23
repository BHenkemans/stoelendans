use super::ui;
use dioxus::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use stoelendans_core::{Station, Team, age_text, last_part};

/// Every team with its seat and how old its backup is, narrowed by a search.
#[component]
pub fn TeamList(
    teams: Vec<Team>,
    stations: Vec<Station>,
    selected: Option<String>,
    /// Teams a running job touches.
    busy: BTreeSet<String>,
    on_select: EventHandler<String>,
) -> Element {
    let mut search = use_signal(String::new);
    let query = search().trim().to_lowercase();
    let mut shown: Vec<Team> = teams
        .iter()
        .filter(|t| {
            query.is_empty()
                || t.name.to_lowercase().contains(&query)
                || t.id.to_lowercase().contains(&query)
                || t.ip.as_deref().is_some_and(|ip| ip.contains(&query))
        })
        .cloned()
        .collect();
    shown.sort_by_cached_key(|t| t.name.to_lowercase());

    rsx! {
        section { class: "flex flex-col gap-3",
            h2 { class: ui::HEADING,
                "TEAMS "
                span { class: "text-subtle", "({teams.len()})" }
            }
            input {
                class: "w-full text-sm {ui::INPUT}",
                r#type: "search",
                placeholder: "Search a team or seat",
                aria_label: "Search a team or seat",
                value: "{search}",
                oninput: move |e| search.set(e.value()),
            }
            if shown.is_empty() {
                p { class: "text-sm text-subtle italic", "No team matches." }
            }
            for team in shown {
                button {
                    key: "{team.id}",
                    class: "flex items-center gap-4 px-4 py-3 text-left hover:bg-raised disabled:cursor-default disabled:opacity-60 disabled:hover:bg-panel/60 {ui::PANEL}",
                    class: if selected.as_ref() == Some(&team.id) { "border-emerald-500!" },
                    r#type: "button",
                    disabled: !team.recoverable(&stations),
                    aria_pressed: selected.as_ref() == Some(&team.id),
                    onclick: {
                        let id = team.id.clone();
                        move |_| on_select.call(id.clone())
                    },
                    SeatNumber { ip: team.ip.clone() }
                    div { class: "min-w-0 flex-1",
                        div { class: "truncate font-semibold", "{team.name}" }
                        div { class: "text-sm text-muted",
                            if let Some(ip) = &team.ip {
                                "{ip}"
                            } else {
                                "no seat"
                            }
                            if team.latest.is_some() {
                                " · backup {age_text(team.age)}"
                            }
                            if !team.recoverable(&stations) {
                                " · nothing to restore"
                            }
                        }
                    }
                    if busy.contains(&team.id) {
                        span { class: "shrink-0 rounded border border-violet-400 bg-violet-500/30 px-2 py-0.5 text-xs font-semibold motion-safe:animate-pulse",
                            "Busy"
                        }
                    } else if team.latest.is_none() {
                        Mark { text: "No backup" }
                    } else if team.outdated() {
                        Mark { text: "Outdated backup" }
                    }
                }
            }
        }
    }
}

#[component]
fn Mark(text: String) -> Element {
    rsx! {
        span { class: "shrink-0 rounded border border-warn-line bg-warn-bg px-2 py-0.5 text-xs font-semibold text-warn-fg",
            "{text}"
        }
    }
}

/// The last part of the seat's address in a circle.
#[component]
pub fn SeatNumber(ip: Option<String>) -> Element {
    let number = ip.as_deref().map_or("–", last_part);
    rsx! {
        div { class: "flex size-10 shrink-0 items-center justify-center rounded-full bg-raised font-bold ring-1 ring-edge",
            "{number}"
        }
    }
}

/// The stations without a team.
#[component]
pub fn FreeSeats(stations: Vec<Station>) -> Element {
    rsx! {
        section { class: "flex flex-col gap-3",
            h2 { class: ui::HEADING,
                "FREE SEATS "
                span { class: "text-subtle", "({stations.len()})" }
            }
            if stations.is_empty() {
                p { class: "text-sm text-subtle italic", "Every seat has a team." }
            }
            for station in stations {
                div {
                    key: "{station.ip}",
                    class: "flex items-center gap-4 px-4 py-3 {ui::PANEL}",
                    class: if !station.connected { "opacity-60" },
                    SeatNumber { ip: station.ip.clone() }
                    div { class: "min-w-0 flex-1",
                        div { class: "font-semibold", "{station.ip}" }
                        div { class: "text-sm text-muted",
                            if station.connected {
                                "connected"
                            } else {
                                "offline"
                            }
                        }
                        if let Some(team) = &station.leftover {
                            div { class: "text-sm font-medium text-info-fg", "Still has the files of {team}" }
                        }
                    }
                }
            }
        }
    }
}

/// The machines running jobs work on, apart from the others: nothing else can
/// be done with them until the job ends.
#[component]
pub fn BusySeats(seats: BTreeMap<String, String>) -> Element {
    rsx! {
        section { class: "flex flex-col gap-3",
            h2 { class: ui::HEADING,
                "BUSY "
                span { class: "text-subtle", "({seats.len()})" }
            }
            for (ip , job) in seats {
                div {
                    key: "{ip}",
                    class: "flex items-center gap-4 rounded-lg border border-violet-400 bg-violet-500/20 px-4 py-3",
                    div { class: "rounded-full ring-2 ring-violet-400 motion-safe:animate-pulse",
                        SeatNumber { ip: ip.clone() }
                    }
                    div { class: "min-w-0 flex-1",
                        div { class: "font-semibold", "{ip}" }
                        div { class: "text-sm text-muted", "{job}" }
                    }
                }
            }
        }
    }
}
