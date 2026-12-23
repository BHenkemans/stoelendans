use std::{os::unix::fs::PermissionsExt, sync::Arc, time::Duration};
use stoelendans_backend::{Backups, Command};
use stoelendans_core::{Action, Job, JobStatus};

/// A `backups` that prints its arguments, one per line, and exits with the
/// team's id; `assign` succeeds. Team 9 stays busy and sits at 10.0.0.51.
fn fake(dir: &tempfile::TempDir) -> Arc<Backups> {
    let script = dir.path().join("backups");
    std::fs::write(
        &script,
        "#!/bin/sh\n[ \"$1\" = history ] && echo [] && exit 0\n[ \"$1\" = state ] && echo '{\"loom\":true,\"seen\":0,\"stations\":[],\"map\":null,\"teams\":[{\"id\":\"9\",\"name\":\"Nine\",\"ip\":\"10.0.0.51\",\"latest\":null,\"age\":null}]}' && exit 0\nfor a in \"$@\"; do echo \"$a\"; done\necho oops >&2\n[ \"$2\" = 9 ] && exec sleep 30\n[ \"$1\" = assign ] && exit 0\nexit \"$2\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let command = Command::parse(script.to_str().unwrap()).unwrap();
    Arc::new(Backups::new(command.clone(), command))
}

async fn finished(backups: &Backups, id: u64) -> Job {
    let mut changes = backups.subscribe();
    let snapshot = tokio::time::timeout(
        Duration::from_secs(10),
        changes.wait_for(|s| {
            s.jobs
                .iter()
                .any(|j| j.id == id && j.status != JobStatus::Running)
        }),
    )
    .await
    .unwrap()
    .unwrap();
    snapshot.jobs.iter().find(|j| j.id == id).unwrap().clone()
}

fn move_to(team: &str, ip: &str) -> Action {
    Action::Move {
        team: team.into(),
        ip: ip.into(),
        backup: None,
        fresh: false,
        login: false,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_exit_code_says_how_it_ended() {
    let dir = tempfile::tempdir().unwrap();
    let backups = fake(&dir);
    for (team, status) in [
        ("0", JobStatus::Done),
        ("1", JobStatus::Failed),
        ("3", JobStatus::Unassigned),
    ] {
        let id = backups.start(move_to(team, "10.0.0.52"), "luuk").unwrap();
        let job = finished(&backups, id).await;
        assert_eq!(job.status, status);
        assert!(job.lines.contains(&"oops".to_string()), "{job:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn arguments_arrive_as_they_are() {
    let dir = tempfile::tempdir().unwrap();
    let backups = fake(&dir);
    let id = backups
        .start(move_to("0", "1.2.3.4; touch x"), "luuk")
        .unwrap();
    let job = finished(&backups, id).await;
    let arguments: Vec<&str> = job
        .lines
        .iter()
        .map(String::as_str)
        .filter(|l| *l != "oops")
        .collect();
    assert_eq!(arguments, ["move", "0", "1.2.3.4; touch x", "--by", "luuk"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_team_or_seat_takes_one_job_at_a_time() {
    let dir = tempfile::tempdir().unwrap();
    let backups = fake(&dir);
    backups.poll().await;
    backups.start(move_to("9", "10.0.0.52"), "luuk").unwrap();
    // The seat the team is leaving is in use too.
    assert!(backups.start(move_to("0", "10.0.0.51"), "kevin").is_err());
    assert!(backups.start(move_to("9", "10.0.0.53"), "kevin").is_err());
    assert!(backups.start(move_to("0", "10.0.0.52"), "kevin").is_err());
    assert!(backups.start(move_to("0", "10.0.0.54"), "kevin").is_ok());
}

// Not multi-threaded: only then can the test skip the 30 seconds.
#[tokio::test]
async fn a_done_job_leaves_after_a_while_with_the_move_it_settled() {
    let dir = tempfile::tempdir().unwrap();
    let backups = fake(&dir);
    let unassigned = backups.start(move_to("3", "10.0.0.52"), "luuk").unwrap();
    finished(&backups, unassigned).await;
    let failed = backups.start(move_to("1", "10.0.0.53"), "luuk").unwrap();
    finished(&backups, failed).await;
    let assign = Action::Assign {
        team: "3".into(),
        ip: "10.0.0.52".into(),
    };
    let assigned = backups.start(assign, "luuk").unwrap();
    finished(&backups, assigned).await;

    let listed = || -> Vec<u64> { backups.snapshot().jobs.iter().map(|j| j.id).collect() };
    assert_eq!(listed(), [unassigned, failed, assigned]);
    tokio::time::pause();
    tokio::time::sleep(Duration::from_secs(31)).await;
    assert_eq!(listed(), [failed]);
}
