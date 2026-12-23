//! The server's side: who may log in, what `backups` says and the jobs it runs.

pub mod accounts;
pub mod csrf;
mod jobs;
mod poller;

use std::sync::atomic::AtomicU64;
use stoelendans_core::Snapshot;
use tokio::sync::{Notify, watch};

/// A program and the arguments it always gets, e.g. `sudo -n backups`.
#[derive(Clone, Debug)]
pub struct Command {
    program: String,
    args: Vec<String>,
}

impl Command {
    /// Splits on whitespace; nothing is ever run through a shell.
    pub fn parse(line: &str) -> anyhow::Result<Command> {
        let mut words = line.split_whitespace().map(String::from);
        let program = words
            .next()
            .ok_or_else(|| anyhow::anyhow!("an empty command"))?;
        Ok(Command {
            program,
            args: words.collect(),
        })
    }

    fn process(&self) -> tokio::process::Command {
        let mut command = tokio::process::Command::new(&self.program);
        command.args(&self.args).stdin(std::process::Stdio::null());
        command
    }
}

/// The page's data and the commands behind it.
pub struct Backups {
    /// For `state`, `history`, `team` and `log`.
    read: Command,
    /// For `move`, `rollback`, `now` and `assign`.
    admin: Command,
    snapshot: watch::Sender<Snapshot>,
    refresh: Notify,
    last_job: AtomicU64,
}

impl Backups {
    pub fn new(read: Command, admin: Command) -> Backups {
        Backups {
            read,
            admin,
            snapshot: watch::Sender::new(Snapshot::default()),
            refresh: Notify::new(),
            last_job: AtomicU64::new(0),
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        self.snapshot.borrow().clone()
    }

    /// The snapshot and every change to it. The state is kept fresh while
    /// someone holds one of these.
    pub fn subscribe(&self) -> watch::Receiver<Snapshot> {
        self.snapshot.subscribe()
    }

    /// Reads the state again now.
    pub fn refresh(&self) {
        self.refresh.notify_one();
    }
}
