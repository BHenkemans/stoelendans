use crate::prefs::use_prefs;
use dioxus::prelude::*;

/// The bar on every page. `children` go before the theme and log out buttons.
#[component]
pub fn Header(children: Element) -> Element {
    rsx! {
        header { class: "border-b border-line",
            div { class: "mx-auto flex h-16 max-w-6xl items-center justify-between gap-4 px-4 sm:px-6",
                a { class: "flex items-center gap-2 text-lg font-bold", href: "/",
                    span { "🪑" }
                    span { class: "hidden sm:inline", "Stoelendans" }
                }
                div { class: "flex items-center gap-4",
                    {children}
                    ThemeToggle {}
                    form { method: "post", action: "/logout",
                        button { class: "text-sm text-muted hover:text-fg", r#type: "submit", "Log out" }
                    }
                }
            }
        }
    }
}

#[component]
fn ThemeToggle() -> Element {
    let prefs = use_prefs();
    let (icon, title) = if (prefs.light)() {
        ("🌙", "Switch to dark mode")
    } else {
        ("☀️", "Switch to light mode")
    };
    rsx! {
        button {
            class: "rounded-md border border-edge bg-raised/60 px-2 py-1 text-sm hover:bg-raised",
            r#type: "button",
            title,
            aria_label: title,
            onclick: move |_| prefs.toggle_theme(),
            "{icon}"
        }
    }
}

/// How fresh the page is: live, or why not.
#[component]
pub fn StatusDot(connected: bool, loom: bool, failed: bool) -> Element {
    let (dot, text) = if !connected {
        ("bg-red-500 animate-pulse", "Reconnecting…")
    } else if failed {
        ("bg-red-500", "Error")
    } else if !loom {
        ("bg-amber-500", "Loom down")
    } else {
        ("bg-emerald-500", "Live")
    };
    rsx! {
        div { class: "flex items-center gap-2 text-sm text-muted",
            span { class: "size-2 rounded-full {dot}" }
            span { "{text}" }
        }
    }
}
