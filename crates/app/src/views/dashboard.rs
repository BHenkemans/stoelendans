use crate::components::{
    ActionPanel, BusySeats, FreeSeats, Header, History, Jobs, Mode, SeatMap, StatusDot, TeamList,
    Unassigned, use_toasts,
};
use crate::{api, live::use_live_snapshot};
use dioxus::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use stoelendans_core::{Action, JobStatus, Snapshot, Station, team_at, time_label};

/// The one page: the chosen team's actions, running jobs, the room and the
/// history. Stays live.
#[component]
pub fn Dashboard() -> Element {
    let live = use_live_snapshot()?;
    let me = use_server_future(api::me)?;
    let mut selected = use_signal(|| None::<String>);
    let mut mode = use_signal(|| Mode::Move);
    let mut target = use_signal(|| None::<String>);
    let toasts = use_toasts();

    let Some(snapshot) = (live.snapshot)() else {
        return rsx! {};
    };
    let connected = (live.connected)();
    let user = me().and_then(Result::ok).flatten().unwrap_or_default();

    let mut select = move |id: String| {
        if selected.peek().as_ref() != Some(&id) {
            target.set(None);
            mode.set(Mode::Move);
            selected.set(Some(id));
        }
        // The panel is at the top; the list and map may be far below it.
        document::eval(
            r#"requestAnimationFrame(() => document.getElementById("panel")?.scrollIntoView({behavior: "smooth", block: "nearest"}));"#,
        );
    };

    let assign = move |action: Action| {
        spawn(async move {
            if let Err(e) = api::run(action).await {
                toasts.error(api::error_message(&e));
            }
        });
    };

    // What running jobs hold, by machine and by team.
    let running = || {
        snapshot
            .jobs
            .iter()
            .filter(|j| j.status == JobStatus::Running)
    };
    let busy_seats: BTreeMap<String, String> = running()
        .flat_map(|job| job.seats().map(|ip| (ip.to_string(), job.title.clone())))
        .collect();
    let busy_teams: BTreeSet<String> = running()
        .map(|job| job.team_id.clone())
        .chain(snapshot.state.iter().flat_map(|state| {
            state
                .teams
                .iter()
                .filter(|t| t.ip.as_ref().is_some_and(|ip| busy_seats.contains_key(ip)))
                .map(|t| t.id.clone())
        }))
        .collect();

    let loom = snapshot.state.as_ref().is_none_or(|state| state.loom);
    let failed = snapshot.error.is_some();

    rsx! {
        Header {
            StatusDot { connected, loom, failed }
            span { class: "text-sm text-muted", "{user}" }
        }
        main { class: "mx-auto flex max-w-6xl flex-col gap-6 px-4 py-6 sm:px-6",
            Banners { connected, snapshot: snapshot.clone() }
            if let Some(state) = snapshot.state.clone() {
                if let Some(team) = state.teams.iter().find(|t| Some(&t.id) == selected().as_ref()).cloned() {
                    ActionPanel {
                        key: "{team.id}",
                        busy: busy_teams.contains(&team.id),
                        busy_seats: busy_seats.clone(),
                        team,
                        state: state.clone(),
                        mode,
                        target,
                        on_close: move |_| {
                            selected.set(None);
                            target.set(None);
                        },
                    }
                }
                if state.teams.iter().any(|t| t.unassigned) {
                    Unassigned { state: state.clone(), busy: busy_teams.clone(), on_assign: assign }
                }
                if !snapshot.jobs.is_empty() {
                    Jobs { jobs: snapshot.jobs.clone() }
                }
                div {
                    class: "grid items-start gap-6",
                    class: if state.map.is_some() { "lg:grid-cols-[3fr_2fr]" },
                    div { class: "flex min-w-0 flex-col gap-6",
                        class: if state.map.is_some() { "lg:order-2" },
                        if !busy_seats.is_empty() {
                            BusySeats { seats: busy_seats.clone() }
                        }
                        TeamList {
                            teams: state.teams.clone(),
                            stations: state.stations.clone(),
                            selected: selected(),
                            busy: busy_teams.clone(),
                            on_select: select,
                        }
                        FreeSeats {
                            stations: free_seats(&state.stations, &state)
                                .into_iter()
                                .filter(|s| !busy_seats.contains_key(&s.ip))
                                .collect::<Vec<_>>(),
                        }
                    }
                    if let Some(map) = state.map.clone() {
                        div { class: "min-w-0 lg:order-1",
                            SeatMap {
                                map,
                                selected: selected(),
                                target: if mode() == Mode::Move && selected().is_some() { target() } else { None },
                                busy: busy_seats.clone(),
                                on_seat: {
                                    let state = state.clone();
                                    let busy_seats = busy_seats.clone();
                                    move |ip: String| {
                                        if let Some(team) = team_at(&state.teams, &ip) {
                                            if team.recoverable(&state.stations) {
                                                select(team.id.clone());
                                            } else {
                                                toasts.error(
                                                    format!(
                                                        "{} has no backup and {ip} cannot be reached: nothing to restore.",
                                                        team.name,
                                                    ),
                                                );
                                            }
                                        } else if let Some(job) = busy_seats.get(&ip) {
                                            toasts.info(format!("{ip} is busy: {job}"));
                                        } else if selected().is_none() || mode() != Mode::Move {
                                            toasts.info("Choose a team to move first, then its new seat.");
                                        } else if state.stations.iter().any(|s| s.ip == ip && s.connected) {
                                            target.set(Some(ip));
                                        } else {
                                            toasts.error(format!("{ip} is offline."));
                                        }
                                    }
                                },
                                state: state.clone(),
                            }
                        }
                    }
                }
                History { records: snapshot.history.clone() }
            } else if snapshot.error.is_none() {
                p { class: "text-sm text-subtle italic", "Reading the seats…" }
            }
        }
    }
}

fn free_seats(stations: &[Station], state: &stoelendans_core::State) -> Vec<Station> {
    stations
        .iter()
        .filter(|s| team_at(&state.teams, &s.ip).is_none())
        .cloned()
        .collect()
}

/// What's wrong, for as long as it lasts.
#[component]
fn Banners(connected: bool, snapshot: Snapshot) -> Element {
    let state = snapshot.state.as_ref();
    let loom_down = state.is_some_and(|s| !s.loom);
    let no_teams = state.is_some_and(|s| s.loom && s.teams.is_empty());
    rsx! {
        if !connected {
            Banner { colors: "border-bad-line bg-bad-bg text-bad-fg",
                "Lost the connection to Stoelendans, reconnecting… The page may be out of date."
            }
        }
        if let Some(error) = &snapshot.error {
            Banner { colors: "border-bad-line bg-bad-bg text-bad-fg", "{error}" }
        }
        if loom_down {
            Banner { colors: "border-warn-line bg-warn-bg text-warn-fg",
                if let Some(seen) = state.and_then(|s| s.seen.as_deref()) {
                    "Loom is not reachable. Showing teams and seats from {time_label(seen)}. Moving still restores the files; assign the seat afterwards."
                } else {
                    "Loom is not reachable and has not been seen yet, so there are no teams to show."
                }
            }
        }
        if let Some(state) = state.filter(|s| s.disk_almost_full()) {
            Banner { colors: "border-warn-line bg-warn-bg text-warn-fg",
                "The backup disk is {state.disk_used}% full. Once it is full, no team gets a new backup: free some space in /srv/backups on geproxy."
            }
        }
        if no_teams {
            Banner { colors: "border-info-line bg-info-bg text-info-fg",
                "Loom reports no teams: there is no current contest. Only seats are shown."
            }
        }
    }
}

#[component]
fn Banner(colors: String, children: Element) -> Element {
    rsx! {
        div { class: "rounded-lg border px-4 py-3 text-sm font-medium {colors}", role: "alert", {children} }
    }
}
