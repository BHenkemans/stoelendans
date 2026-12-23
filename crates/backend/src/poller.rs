//! Reads the state and history with `backups`.

use crate::Backups;
use anyhow::{Context, bail};
use jiff::{Timestamp, tz::TimeZone};
use serde::de::DeserializeOwned;
use std::time::Duration;
use stoelendans_core::{Record, State};
use tokio::time::{sleep, timeout};

const EVERY: Duration = Duration::from_secs(5);
/// Loom being down makes `state` wait for several timeouts.
const TOO_LONG: Duration = Duration::from_secs(60);

impl Backups {
    /// Never returns: polls every 5 seconds while a page is open, and at once
    /// when asked to.
    pub async fn poll_forever(&self) {
        loop {
            self.poll().await;
            loop {
                tokio::select! {
                    () = self.refresh.notified() => break,
                    () = sleep(EVERY) => if self.snapshot.receiver_count() > 0 { break },
                }
            }
        }
    }

    /// Reads the state and history once.
    pub async fn poll(&self) {
        let read = async {
            let state: State = self.read_json("state").await?;
            let history: Vec<Record> = self.read_json("history").await?;
            anyhow::Ok((state, history))
        }
        .await;
        self.snapshot.send_if_modified(|snapshot| {
            let before = (
                snapshot.state.clone(),
                snapshot.history.len(),
                snapshot.error.clone(),
            );
            match read {
                Ok((state, history)) => {
                    snapshot.seen_at = (!state.loom).then(|| local_time(state.seen)).flatten();
                    let newer = history != snapshot.history;
                    snapshot.state = Some(state);
                    snapshot.history = history;
                    snapshot.error = None;
                    newer || before.0 != snapshot.state || before.2.is_some()
                }
                Err(e) => {
                    snapshot.error = Some(format!("{e:#}"));
                    before.2 != snapshot.error
                }
            }
        });
    }

    /// The backups of a team as `<ip>/team.<time>`, newest first.
    pub async fn team_backups(&self, team: &str) -> anyhow::Result<Vec<String>> {
        let output = self.read(&["team", team]).await?;
        Ok(output.lines().rev().map(String::from).collect())
    }

    /// What a command in the history printed.
    pub async fn log(&self, name: &str) -> anyhow::Result<String> {
        self.read(&["log", name]).await
    }

    async fn read_json<T: DeserializeOwned>(&self, what: &str) -> anyhow::Result<T> {
        let output = self.read(&[what]).await?;
        serde_json::from_str(&output).with_context(|| format!("reading what `{what}` printed"))
    }

    async fn read(&self, args: &[&str]) -> anyhow::Result<String> {
        let what = args.join(" ");
        let mut command = self.read.process();
        command.args(args).kill_on_drop(true);
        let output = timeout(TOO_LONG, command.output())
            .await
            .with_context(|| format!("`backups {what}` takes too long"))?
            .with_context(|| format!("running `backups {what}`"))?;
        if !output.status.success() {
            let errors = String::from_utf8_lossy(&output.stderr);
            bail!(
                "`backups {what}` failed: {}",
                errors.trim().lines().last().unwrap_or("no message")
            );
        }
        String::from_utf8(output.stdout)
            .with_context(|| format!("`backups {what}` printed no text"))
    }
}

/// `23 Dec 15:30` in the server's time zone; `None` for never.
fn local_time(seconds: i64) -> Option<String> {
    let time = Timestamp::from_second(seconds)
        .ok()
        .filter(|_| seconds > 0)?;
    Some(
        time.to_zoned_datetime(TimeZone::system())
            .strftime("%-d %b %H:%M")
            .to_string(),
    )
}
