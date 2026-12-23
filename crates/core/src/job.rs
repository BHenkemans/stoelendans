use crate::{Record, State};
use serde::{Deserialize, Serialize};

/// Something `backups` can do to a team.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Action {
    Move {
        team: String,
        ip: String,
        /// `None` takes the latest backup.
        backup: Option<String>,
        /// Log out the old seat and back it up first.
        fresh: bool,
        login: bool,
    },
    Rollback {
        team: String,
        backup: String,
        backup_first: bool,
        login: bool,
    },
    Now {
        team: String,
    },
    Assign {
        team: String,
        ip: String,
    },
}

impl Action {
    pub fn team(&self) -> &str {
        match self {
            Action::Move { team, .. }
            | Action::Rollback { team, .. }
            | Action::Now { team }
            | Action::Assign { team, .. } => team,
        }
    }

    /// The seat the action names; rollback and "now" act on the team's own.
    pub fn new_seat(&self) -> Option<&str> {
        match self {
            Action::Move { ip, .. } | Action::Assign { ip, .. } => Some(ip),
            Action::Rollback { .. } | Action::Now { .. } => None,
        }
    }

    /// The arguments for `backups`, each passed as it is, never through a shell.
    pub fn args(&self) -> Vec<String> {
        let mut args: Vec<String> = Vec::new();
        let mut push = |arg: &str| args.push(arg.to_string());
        match self {
            Action::Move {
                team,
                ip,
                backup,
                fresh,
                login,
            } => {
                push("move");
                push(team);
                push(ip);
                if *fresh {
                    push("--fresh");
                } else if let Some(backup) = backup {
                    push("--backup");
                    push(backup);
                }
                if *login {
                    push("--login");
                }
            }
            Action::Rollback {
                team,
                backup,
                backup_first,
                login,
            } => {
                push("rollback");
                push(team);
                push(backup);
                if *backup_first {
                    push("--backup-first");
                }
                if *login {
                    push("--login");
                }
            }
            Action::Now { team } => {
                push("now");
                push(team);
            }
            Action::Assign { team, ip } => {
                push("assign");
                push(team);
                push(ip);
            }
        }
        args
    }

    /// What the action does to the team called `name`.
    pub fn title(&self, name: &str) -> String {
        match self {
            Action::Move { ip, .. } => format!("Move {name} to {ip}"),
            Action::Rollback { backup, .. } => {
                format!("Roll back {name} to {}", crate::backup_label(backup))
            }
            Action::Now { .. } => format!("Back up {name}"),
            Action::Assign { ip, .. } => format!("Assign {ip} to {name}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobStatus {
    Running,
    Done,
    Unassigned,
    Failed,
}

/// A running or finished `backups` command.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub id: u64,
    pub by: String,
    pub title: String,
    pub team_id: String,
    /// The seat the job writes to.
    pub target: Option<String>,
    /// Where the team sat when the job started.
    pub from: Option<String>,
    pub lines: Vec<String>,
    pub status: JobStatus,
}

impl Job {
    /// The machines the job works on; the same one may come twice.
    pub fn seats(&self) -> impl Iterator<Item = &str> {
        self.target.iter().chain(&self.from).map(String::as_str)
    }
}

/// Everything the page shows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    /// `None` until `backups state` has answered once.
    pub state: Option<State>,
    /// Newest first.
    pub history: Vec<Record>,
    /// Oldest first.
    pub jobs: Vec<Job>,
    /// Why the state could not be read; the old one stays.
    pub error: Option<String>,
    /// When loom last answered, in the server's time zone, while it does not.
    pub seen_at: Option<String>,
}
