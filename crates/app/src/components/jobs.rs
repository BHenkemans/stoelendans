use super::ui;
use dioxus::prelude::*;
use stoelendans_core::{Action, Job, JobStatus};

/// Running and recent jobs with their output, newest first. A done one leaves
/// after a while: the history keeps it.
#[component]
pub fn Jobs(jobs: Vec<Job>, on_assign: EventHandler<Action>) -> Element {
    rsx! {
        section { class: "flex flex-col gap-3",
            h2 { class: ui::HEADING, "JOBS" }
            for job in jobs.iter().rev() {
                JobCard {
                    key: "{job.id}",
                    // Only while nothing later has assigned or is assigning this team.
                    assign: assign_again(job, &jobs),
                    job: job.clone(),
                    on_assign,
                }
            }
        }
    }
}

fn assign_again(job: &Job, jobs: &[Job]) -> Option<Action> {
    let settled = jobs.iter().any(|later| {
        later.id > job.id
            && later.team_id == job.team_id
            && matches!(later.status, JobStatus::Running | JobStatus::Done)
    });
    if job.status != JobStatus::Unassigned || settled {
        return None;
    }
    job.target.clone().map(|ip| Action::Assign {
        team: job.team_id.clone(),
        ip,
    })
}

#[component]
fn JobCard(job: Job, assign: Option<Action>, on_assign: EventHandler<Action>) -> Element {
    let (colors, status) = match job.status {
        JobStatus::Running => ("border-info-line bg-info-bg text-info-fg", "running…"),
        JobStatus::Done => ("border-ok-line bg-ok-bg text-ok-fg", "done"),
        JobStatus::Unassigned => (
            "border-warn-line bg-warn-bg text-warn-fg",
            "seat not assigned",
        ),
        JobStatus::Failed => ("border-bad-line bg-bad-bg text-bad-fg", "failed"),
    };
    let last = job.lines.last().cloned().unwrap_or_default();
    let output = job.lines.join("\n");

    rsx! {
        div { class: "flex flex-col gap-2 px-4 py-3 {ui::PANEL}",
            div { class: "flex flex-wrap items-center gap-3",
                div { class: "w-full min-w-0 sm:w-auto sm:flex-1",
                    div { class: "font-semibold", "{job.title}" }
                    div { class: "text-sm text-muted", "by {job.by}" }
                }
                span { class: "rounded border px-2 py-0.5 text-xs font-semibold {colors}", role: "status", "{status}" }
                if let Some(assign) = assign {
                    button {
                        class: ui::BUTTON_OK,
                        r#type: "button",
                        onclick: move |_| on_assign.call(assign.clone()),
                        "Assign seat"
                    }
                }
            }
            if !job.lines.is_empty() {
                p { class: "break-words text-sm", "{last}" }
                details {
                    summary { class: "cursor-pointer text-sm text-muted", "All output" }
                    pre { class: "mt-2 max-h-64 overflow-auto rounded-md border border-line bg-page p-3 text-xs whitespace-pre-wrap",
                        "{output}"
                    }
                }
            }
        }
    }
}
