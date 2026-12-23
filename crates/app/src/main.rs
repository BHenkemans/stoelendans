mod api;
mod components;
mod live;
#[cfg(feature = "server")]
mod login;
mod prefs;
#[cfg(feature = "server")]
mod server;
mod views;

use components::ToastHost;
use dioxus::prelude::*;
use prefs::{THEME_SCRIPT, use_prefs_provider};
use views::Dashboard;

const FAVICON: Asset = asset!("/assets/favicon.svg");
const TAILWIND_CSS: Asset = asset!("/assets/tailwind.css");

#[cfg(not(feature = "server"))]
fn main() {
    dioxus::launch(App);
}

#[cfg(feature = "server")]
fn main() -> anyhow::Result<()> {
    server::run(App)
}

#[component]
fn App() -> Element {
    use_prefs_provider();
    rsx! {
        document::Script { {THEME_SCRIPT} }
        document::Title { "Stoelendans" }
        document::Link { rel: "icon", href: FAVICON }
        document::Link { rel: "stylesheet", href: TAILWIND_CSS }
        ToastHost { Dashboard {} }
    }
}
