use dioxus::prelude::*;
use std::collections::BTreeMap;
use stoelendans_core::{
    Map, Seat, SeatStatus, State, Station, age_text, last_part, seat_status, team_at,
};

/// The room as loom drew it. Clicking a seat hands its address to `on_seat`;
/// the chosen team's seat and the chosen target stand out.
#[component]
pub fn SeatMap(
    state: State,
    map: Map,
    selected: Option<String>,
    target: Option<String>,
    busy: BTreeMap<String, String>,
    on_seat: EventHandler<String>,
) -> Element {
    let (x, y, width, height) = map.view_box();
    rsx! {
        div { class: "flex flex-col gap-3",
            svg {
                class: "w-full max-h-[70vh] rounded-lg border border-line bg-panel/60",
                view_box: "{x} {y} {width} {height}",
                role: "group",
                "aria-label": "Seating map",
                for (i , wall) in map.walls.iter().enumerate() {
                    line {
                        key: "w{i}",
                        class: "stroke-edge",
                        x1: "{wall.x1}",
                        y1: "{wall.y1}",
                        x2: "{wall.x2}",
                        y2: "{wall.y2}",
                        stroke_width: "8",
                        stroke_linecap: "round",
                    }
                }
                for (i , seat) in map.seats.iter().cloned().enumerate() {
                    MapSeat {
                        key: "s{i}",
                        station: seat
                            .ip
                            .as_ref()
                            .map(|ip| {
                                state
                                    .stations
                                    .iter()
                                    .find(|s| &s.ip == ip)
                                    .cloned()
                                    // A seat loom knows, without a team station behind it.
                                    .unwrap_or_else(|| Station {
                                        ip: ip.clone(),
                                        connected: false,
                                        leftover: None,
                                    })
                            }),
                        seat: seat.clone(),
                        state: state.clone(),
                        selected: seat.ip.as_deref().is_some_and(|ip| {
                            team_at(&state.teams, ip).is_some_and(|t| Some(&t.id) == selected.as_ref())
                        }),
                        target: seat.ip.is_some() && seat.ip == target,
                        busy: seat.ip.as_ref().and_then(|ip| busy.get(ip).cloned()),
                        on_seat,
                    }
                }
            }
            Legend {}
        }
    }
}

#[component]
fn MapSeat(
    seat: Seat,
    station: Option<Station>,
    state: State,
    selected: bool,
    target: bool,
    /// The running job working on this machine.
    busy: Option<String>,
    on_seat: EventHandler<String>,
) -> Element {
    let (tx, ty) = seat.table();
    let (px, py) = seat.pivot();
    let (mx, my) = seat.middle();
    let turn = format!("rotate({} {px} {py})", seat.rotation);
    let Some(station) = station else {
        return rsx! {
            rect {
                class: "fill-transparent stroke-line",
                x: "{tx}",
                y: "{ty}",
                width: "{Seat::WIDTH}",
                height: "{Seat::HEIGHT}",
                rx: "12",
                transform: "{turn}",
                stroke_width: "4",
            }
        };
    };

    let (mut fill, label) = match seat_status(&station, &state.teams) {
        SeatStatus::Free => ("fill-transparent stroke-edge", "free".to_string()),
        SeatStatus::FreeLeftover(team) => (
            "fill-info-bg stroke-info-line",
            format!("free, still has the files of {team}"),
        ),
        SeatStatus::Offline => {
            let team = team_at(&state.teams, &station.ip);
            (
                "fill-bad-bg stroke-bad-line",
                match team {
                    Some(team) => format!("{}, offline", team.name),
                    None => "free, offline".to_string(),
                },
            )
        }
        SeatStatus::Taken(team) => ("fill-raised stroke-edge", team.name.clone()),
        SeatStatus::Outdated(team) => (
            "fill-warn-bg stroke-warn-line",
            format!("{}, last backup {}", team.name, age_text(team.age)),
        ),
    };
    let label = match &busy {
        Some(job) => format!("busy: {job}"),
        None => label,
    };
    if busy.is_some() {
        fill = "fill-violet-500/40 stroke-violet-400";
    } else if target {
        fill = "fill-ok-bg stroke-emerald-500";
    } else if selected {
        fill = "fill-raised stroke-emerald-500";
    }
    let stroke = if target || selected || busy.is_some() {
        "12"
    } else {
        "5"
    };
    let dashed = if busy.is_none()
        && station.connected
        && team_at(&state.teams, &station.ip).is_none()
        && !target
    {
        "18 10"
    } else {
        "none"
    };
    let number = last_part(&station.ip).to_string();
    let aria = format!("Seat {number}: {label}");
    let ip = station.ip.clone();
    let key_ip = station.ip.clone();

    rsx! {
        g {
            class: "cursor-pointer outline-none [&:focus-visible>rect]:stroke-sky-400",
            class: if busy.is_some() { "motion-safe:animate-pulse" },
            role: "button",
            tabindex: "0",
            "aria-label": "{aria}",
            "aria-pressed": selected || target,
            onclick: move |_| on_seat.call(ip.clone()),
            onkeydown: move |e| {
                if e.key() == Key::Enter || e.key() == Key::Character(" ".to_string()) {
                    e.prevent_default();
                    on_seat.call(key_ip.clone());
                }
            },
            title { "{aria}" }
            rect {
                class: "{fill}",
                x: "{tx}",
                y: "{ty}",
                width: "{Seat::WIDTH}",
                height: "{Seat::HEIGHT}",
                rx: "12",
                transform: "{turn}",
                stroke_width: stroke,
                stroke_dasharray: dashed,
            }
            text {
                class: "fill-fg select-none font-semibold",
                x: "{mx}",
                y: "{my}",
                font_size: "44",
                text_anchor: "middle",
                dominant_baseline: "central",
                "{number}"
            }
        }
    }
}

#[component]
fn Legend() -> Element {
    let items = [
        ("bg-raised border-edge", "Team, recent backup"),
        ("bg-warn-bg border-warn-line", "Team, outdated backup"),
        ("bg-bad-bg border-bad-line", "Offline"),
        ("border-dashed border-edge", "Free"),
        ("bg-info-bg border-info-line", "Free, has old files"),
        ("bg-violet-500/40 border-violet-400", "Busy with a job"),
    ];
    rsx! {
        ul { class: "flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted",
            for (colors , text) in items {
                li { key: "{text}", class: "flex items-center gap-1.5",
                    span { class: "inline-block h-3 w-5 rounded-sm border {colors}" }
                    "{text}"
                }
            }
        }
    }
}
