//! What a seat's station is doing, and where the map draws it.

use crate::{Map, Seat, Station, Team};

/// Backups run every five minutes; after this long one has clearly failed.
pub const OUTDATED_AFTER: i64 = 15 * 60;

#[derive(Debug, PartialEq)]
pub enum SeatStatus<'a> {
    Free,
    /// Free, but still holds the files of the team that left.
    FreeLeftover(&'a str),
    Offline,
    Taken(&'a Team),
    /// Taken, without a recent backup.
    Outdated(&'a Team),
}

pub fn team_at<'a>(teams: &'a [Team], ip: &str) -> Option<&'a Team> {
    teams.iter().find(|team| team.ip.as_deref() == Some(ip))
}

pub fn seat_status<'a>(station: &'a Station, teams: &'a [Team]) -> SeatStatus<'a> {
    if !station.connected {
        return SeatStatus::Offline;
    }
    match (team_at(teams, &station.ip), &station.leftover) {
        (Some(team), _) if team.outdated() => SeatStatus::Outdated(team),
        (Some(team), _) => SeatStatus::Taken(team),
        (None, Some(team)) => SeatStatus::FreeLeftover(team),
        (None, None) => SeatStatus::Free,
    }
}

impl Team {
    pub fn outdated(&self) -> bool {
        self.age.is_none_or(|age| age > OUTDATED_AFTER)
    }

    /// Whether anything can be done for the team: there is a backup to
    /// restore, or a connected machine to make one from.
    pub fn recoverable(&self, stations: &[Station]) -> bool {
        self.latest.is_some()
            || stations
                .iter()
                .any(|s| s.connected && Some(&s.ip) == self.ip.as_ref())
    }
}

// Loom's seats: a 200 by 80 table with the chair side above it, turned around
// the middle of the 200 by 100 box they take together.
impl Seat {
    pub const WIDTH: f64 = 200.0;
    pub const HEIGHT: f64 = 80.0;

    /// The top left corner of the table before turning.
    pub fn table(&self) -> (f64, f64) {
        (self.x, self.y + 20.0)
    }

    /// The point the seat turns around.
    pub fn pivot(&self) -> (f64, f64) {
        (self.x + 100.0, self.y + 50.0)
    }

    fn turned(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let (px, py) = self.pivot();
        let (dx, dy) = (x - px, y - py);
        let (dx, dy) = match self.rotation {
            90 => (-dy, dx),
            180 => (-dx, -dy),
            270 => (dy, -dx),
            _ => (dx, dy),
        };
        (px + dx, py + dy)
    }

    /// The middle of the turned table, where its number goes.
    pub fn middle(&self) -> (f64, f64) {
        let (x, y) = self.table();
        self.turned((x + Self::WIDTH / 2.0, y + Self::HEIGHT / 2.0))
    }

    fn corners(&self) -> [(f64, f64); 2] {
        let (x, y) = self.table();
        [
            self.turned((x, y)),
            self.turned((x + Self::WIDTH, y + Self::HEIGHT)),
        ]
    }
}

impl Map {
    /// The SVG `viewBox` around everything, with a margin of 60.
    pub fn view_box(&self) -> (f64, f64, f64, f64) {
        let points = self
            .walls
            .iter()
            .flat_map(|w| [(w.x1, w.y1), (w.x2, w.y2)])
            .chain(self.seats.iter().flat_map(Seat::corners));
        let (mut left, mut top) = (f64::INFINITY, f64::INFINITY);
        let (mut right, mut bottom) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for (x, y) in points {
            (left, top) = (left.min(x), top.min(y));
            (right, bottom) = (right.max(x), bottom.max(y));
        }
        if left > right {
            return (0.0, 0.0, 0.0, 0.0);
        }
        (
            left - 60.0,
            top - 60.0,
            right - left + 120.0,
            bottom - top + 120.0,
        )
    }
}
