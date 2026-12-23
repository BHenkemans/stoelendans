use serde::{Deserialize, Serialize};

/// What `backups state` prints.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    /// `false`: loom did not answer; teams and seats are the last known ones.
    pub loom: bool,
    /// When loom last answered; `None` for never.
    pub seen: Option<String>,
    pub teams: Vec<Team>,
    pub stations: Vec<Station>,
    pub map: Option<Map>,
    /// How full the disk with the backups is, in percent.
    pub disk_used: u8,
}

impl State {
    /// Time to free some space: on a full disk no team gets a new backup.
    pub fn disk_almost_full(&self) -> bool {
        self.disk_used >= 90
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Team {
    pub id: String,
    pub name: String,
    /// The seat: a station's address.
    pub ip: Option<String>,
    /// The files were moved to `ip`, but loom does not have the seat yet.
    pub unassigned: bool,
    /// The newest backup, as `<ip>/team.<time>`.
    pub latest: Option<String>,
    /// Seconds since that backup.
    pub age: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Station {
    pub ip: String,
    pub connected: bool,
    /// The team that moved away and whose files are still here.
    pub leftover: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Map {
    pub walls: Vec<Wall>,
    pub seats: Vec<Seat>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wall {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seat {
    pub x: f64,
    pub y: f64,
    /// Degrees clockwise: 0, 90, 180 or 270.
    pub rotation: u16,
    pub ip: Option<String>,
}

/// One line of `backups history`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub time: String,
    pub by: Option<String>,
    pub action: String,
    pub team_id: Option<String>,
    pub team: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub backup: Option<String>,
    pub result: Outcome,
    /// The command's output, fetched with `backups log`.
    pub log: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Ok,
    /// The files moved, but loom did not record the new seat.
    Unassigned,
    Failed,
}
