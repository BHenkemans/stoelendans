//! What the server and the browser share: the JSON `backups` prints, the jobs
//! the server runs, and the pure logic of the seating map.

mod job;
mod label;
mod seat;
mod state;

pub use job::{Action, Job, JobStatus, Snapshot};
pub use label::{age_text, backup_label, last_part, time_label};
pub use seat::{OUTDATED_AFTER, SeatStatus, seat_status, team_at};
pub use state::{Map, Outcome, Record, Seat, State, Station, Team, Wall};
