//! Class strings shared by many components.

/// A list card or form panel.
pub const PANEL: &str = "rounded-lg border border-line bg-panel/60";
/// A secondary action: Print, Undo, Cancel.
pub const BUTTON: &str = "shrink-0 rounded-md border border-edge bg-raised/60 px-3 py-1.5 text-sm font-medium hover:bg-raised disabled:cursor-default disabled:opacity-50";
/// The main action of a card: Deliver.
pub const BUTTON_OK: &str = "shrink-0 rounded-md border border-ok-line bg-ok-bg px-3 py-1.5 text-sm font-medium text-ok-fg hover:brightness-125 disabled:cursor-default disabled:opacity-50";
/// Saves a form.
pub const BUTTON_SAVE: &str = "self-start rounded-md bg-emerald-600 px-4 py-2 font-semibold text-white hover:bg-emerald-500 disabled:opacity-50";
pub const INPUT: &str = "rounded-md border border-edge bg-page px-3 py-2 text-fg placeholder:text-subtle focus:border-emerald-500 focus:ring-1 focus:ring-emerald-500 focus:outline-none";
/// A section heading, e.g. BALLOONS (3).
pub const HEADING: &str = "text-sm font-semibold tracking-wider text-muted";
