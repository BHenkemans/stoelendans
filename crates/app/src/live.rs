//! Keeps the page's snapshot in sync with the server's.

use crate::api;
use dioxus::prelude::*;
use gloo_timers::future::sleep;
use std::time::Duration;
use stoelendans_core::Snapshot;

const RECONNECT_DELAY: Duration = Duration::from_secs(2);

#[derive(Clone, Copy)]
pub struct Live {
    /// Rendered on the server first, then live. `None` only when neither has
    /// arrived yet.
    pub snapshot: Memo<Option<Snapshot>>,
    /// `false` while the stream from the server is down: the snapshot may be
    /// out of date.
    pub connected: Signal<bool>,
}

pub fn use_live_snapshot() -> Result<Live, RenderError> {
    let live = use_signal(|| None);
    let connected = use_signal(|| true);
    use_future(move || follow(live, connected));
    let initial = use_server_future(api::snapshot)?;
    let snapshot = use_memo(move || live().or_else(|| initial().and_then(Result::ok)));
    Ok(Live {
        snapshot,
        connected,
    })
}

/// Never returns: reconnects whenever the stream drops.
async fn follow(mut live: Signal<Option<Snapshot>>, mut connected: Signal<bool>) {
    loop {
        if let Ok(mut events) = api::snapshots().await {
            while let Some(Ok(snapshot)) = events.recv().await {
                if !connected() {
                    connected.set(true);
                }
                live.set(Some(snapshot));
            }
        }
        connected.set(false);
        sleep(RECONNECT_DELAY).await;
    }
}
