//! Running `backups` for a person. A job goes on when their browser leaves.

use crate::Backups;
use std::{
    process::Stdio,
    sync::{Arc, atomic::Ordering},
    time::Duration,
};
use stoelendans_core::{Action, Job, JobStatus};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};

const KEPT_JOBS: usize = 20;
/// How long a done job stays on the page.
const SHOW_DONE: Duration = Duration::from_secs(30);
const KEPT_LINES: usize = 500;
/// `backups` exits with this when the files moved but the seat is not assigned.
const UNASSIGNED: i32 = 3;

impl Backups {
    /// Starts `action` for `by`, unless a running job has the same team or one
    /// of the same machines. Returns the job's id.
    pub fn start(self: &Arc<Self>, action: Action, by: &str) -> Result<u64, String> {
        let mut started = Err(String::new());
        self.snapshot.send_if_modified(|snapshot| {
            let team = snapshot
                .state
                .as_ref()
                .and_then(|state| state.teams.iter().find(|t| t.id == action.team()));
            let name = team.map_or(action.team(), |t| &t.name);
            let from = team.and_then(|t| t.ip.clone());
            let target = action.new_seat().map(String::from).or_else(|| from.clone());

            let busy = snapshot.jobs.iter().find(|job| {
                job.status == JobStatus::Running
                    && (job.team_id == action.team()
                        || job
                            .seats()
                            .any(|ip| [&target, &from].iter().any(|s| s.as_deref() == Some(ip))))
            });
            if let Some(busy) = busy {
                started = Err(format!("Wait for “{}” to finish.", busy.title));
                return false;
            }

            // Never reused: a job can leave the list while others follow it.
            let id = self.last_job.fetch_add(1, Ordering::Relaxed) + 1;
            let job = Job {
                id,
                by: by.to_string(),
                title: action.title(name),
                team_id: action.team().to_string(),
                target,
                from,
                lines: Vec::new(),
                status: JobStatus::Running,
            };
            snapshot.jobs.push(job);
            while snapshot.jobs.len() > KEPT_JOBS {
                match snapshot
                    .jobs
                    .iter()
                    .position(|j| j.status != JobStatus::Running)
                {
                    Some(oldest) => snapshot.jobs.remove(oldest),
                    None => break,
                };
            }
            started = Ok(id);
            true
        });

        if let Ok(id) = started {
            let (backups, by) = (Arc::clone(self), by.to_string());
            tokio::spawn(async move { backups.run(id, action, &by).await });
        }
        started
    }

    async fn run(&self, id: u64, action: Action, by: &str) {
        let mut command = self.admin.process();
        command
            .args(action.args())
            .args(["--by", by])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let status = match command.spawn() {
            Ok(mut child) => {
                let (out, err) = (child.stdout.take(), child.stderr.take());
                tokio::join!(self.follow(id, out), self.follow(id, err));
                match child.wait().await {
                    Ok(status) if status.success() => JobStatus::Done,
                    Ok(status) if status.code() == Some(UNASSIGNED) => JobStatus::Unassigned,
                    Ok(_) => JobStatus::Failed,
                    Err(e) => {
                        self.change(id, |job| job.lines.push(format!("waiting for it: {e}")));
                        JobStatus::Failed
                    }
                }
            }
            Err(e) => {
                self.change(id, |job| job.lines.push(format!("starting backups: {e}")));
                JobStatus::Failed
            }
        };
        self.change(id, |job| job.status = status);
        self.refresh();
        if status == JobStatus::Done {
            tokio::time::sleep(SHOW_DONE).await;
            self.forget(id);
        }
    }

    /// Drops a done job, and the unassigned moves of its team that came before
    /// it: nothing is left to do, and the history has them all.
    fn forget(&self, id: u64) {
        self.snapshot.send_modify(|snapshot| {
            let Some(done) = snapshot.jobs.iter().find(|job| job.id == id) else {
                return;
            };
            let team = done.team_id.clone();
            snapshot.jobs.retain(|job| {
                let settled =
                    job.id < id && job.team_id == team && job.status == JobStatus::Unassigned;
                job.id != id && !settled
            });
        });
    }

    async fn follow(&self, id: u64, stream: Option<impl AsyncRead + Unpin>) {
        let Some(stream) = stream else {
            return;
        };
        let mut reader = BufReader::new(stream);
        let mut line = Vec::new();
        // Bytes, not `lines()`: a tool printing invalid UTF-8 must not stop the reading.
        while reader
            .read_until(b'\n', &mut line)
            .await
            .is_ok_and(|n| n > 0)
        {
            let text = String::from_utf8_lossy(&line).trim_end().to_string();
            line.clear();
            self.change(id, |job| {
                job.lines.push(text);
                if job.lines.len() > KEPT_LINES {
                    job.lines.remove(0);
                }
            });
        }
    }

    fn change(&self, id: u64, change: impl FnOnce(&mut Job)) {
        self.snapshot.send_modify(|snapshot| {
            if let Some(job) = snapshot.jobs.iter_mut().find(|job| job.id == id) {
                change(job);
            }
        });
    }
}
