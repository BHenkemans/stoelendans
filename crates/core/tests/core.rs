use stoelendans_core::{
    Action, Map, Outcome, Record, Seat, SeatStatus, State, Station, Team, Wall, backup_label,
    seat_status, time_label,
};

#[test]
fn parses_what_backups_prints() {
    let state: State = serde_json::from_str(
        r#"{"loom":false,"seen":"2026-12-23T15:31:00+01:00","disk_used":90,
            "teams":[{"id":"1","name":"Alpha","ip":"10.0.0.51","unassigned":true,"latest":"10.0.0.51/team.20261223T1530","age":42},
                     {"id":"2","name":"Beta","ip":null,"unassigned":false,"latest":null,"age":null}],
            "stations":[{"ip":"10.0.0.51","connected":true,"leftover":null}],
            "map":{"walls":[{"x1":0,"y1":0,"x2":800,"y2":0}],
                   "seats":[{"x":100,"y":100,"rotation":90,"ip":null}]}}"#,
    )
    .unwrap();
    assert_eq!(state.teams[1].ip, None);
    assert!(state.disk_almost_full());
    let roomy = State {
        disk_used: 89,
        ..state.clone()
    };
    assert!(!roomy.disk_almost_full());
    assert_eq!(state.map.unwrap().seats[0].rotation, 90);

    let history: Vec<Record> = serde_json::from_str(
        r#"[{"time":"2026-12-23T15:30:00+01:00","by":"root","action":"move","team_id":"1",
             "team":"Alpha","from":null,"to":"10.0.0.52","backup":null,"result":"unassigned"}]"#,
    )
    .unwrap();
    assert_eq!(history[0].result, Outcome::Unassigned);
    // A line from before output was kept.
    assert_eq!(history[0].log, None);
}

fn team(age: Option<i64>) -> Team {
    Team {
        id: "1".into(),
        name: "Alpha".into(),
        ip: Some("10.0.0.51".into()),
        unassigned: false,
        latest: None,
        age,
    }
}

fn station(ip: &str, connected: bool, leftover: Option<&str>) -> Station {
    Station {
        ip: ip.into(),
        connected,
        leftover: leftover.map(String::from),
    }
}

#[test]
fn a_backup_is_outdated_after_fifteen_minutes() {
    let seat = station("10.0.0.51", true, None);
    let status = |age| {
        let teams = [team(age)];
        matches!(seat_status(&seat, &teams), SeatStatus::Outdated(_))
    };
    assert!(!status(Some(15 * 60)));
    assert!(status(Some(16 * 60)));
    assert!(status(None));
}

#[test]
fn a_team_without_backup_needs_its_machine() {
    let mut team = team(None);
    assert!(team.recoverable(&[station("10.0.0.51", true, None)]));
    assert!(!team.recoverable(&[station("10.0.0.51", false, None)]));
    assert!(!team.recoverable(&[station("10.0.0.52", true, None)]));
    team.latest = Some("10.0.0.51/team.20261223T1530".into());
    assert!(team.recoverable(&[]));
}

#[test]
fn offline_wins_and_free_seats_say_whose_files_they_hold() {
    let teams = [team(Some(0))];
    assert_eq!(
        seat_status(&station("10.0.0.51", false, None), &teams),
        SeatStatus::Offline
    );
    assert_eq!(
        seat_status(&station("10.0.0.52", true, Some("Alpha")), &teams),
        SeatStatus::FreeLeftover("Alpha")
    );
    assert_eq!(
        seat_status(&station("10.0.0.52", true, None), &teams),
        SeatStatus::Free
    );
}

#[test]
fn the_map_holds_turned_seats() {
    let seat = Seat {
        x: 0.0,
        y: 0.0,
        rotation: 90,
        ip: None,
    };
    // Turned around (100, 50), the table's middle moves from below it to its left.
    assert_eq!(seat.middle(), (90.0, 50.0));
    let map = Map {
        walls: vec![Wall {
            x1: 0.0,
            y1: 0.0,
            x2: 100.0,
            y2: 0.0,
        }],
        seats: vec![seat],
    };
    // The table now spans x 50..130 and y -50..150.
    assert_eq!(map.view_box(), (-60.0, -110.0, 250.0, 320.0));
}

#[test]
fn actions_become_backups_arguments() {
    let action = Action::Move {
        team: "1".into(),
        ip: "10.0.0.52".into(),
        backup: Some("10.0.0.51/team.20261223T1530".into()),
        fresh: false,
        login: true,
    };
    assert_eq!(
        action.args(),
        [
            "move",
            "1",
            "10.0.0.52",
            "--backup",
            "10.0.0.51/team.20261223T1530",
            "--login"
        ]
    );
    assert_eq!(
        backup_label("10.0.0.51/team.20261223T1530_1"),
        "23 Dec 15:30 from 51"
    );
    assert_eq!(time_label("2026-12-03T09:05:00+01:00"), "3 Dec 09:05");
}
