//! Toasts: short notifications at the top right of the screen. Render a
//! [`ToastHost`] once around the app, then use [`use_toasts`] anywhere below it.

use dioxus::core::{Runtime, current_scope_id};
use dioxus::prelude::*;
use gloo_timers::future::sleep;
use std::time::Duration;

/// How long a toast stays.
const SHOW_FOR: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Info,
    Error,
}

#[derive(Clone, PartialEq)]
struct Toast {
    id: u64,
    kind: Kind,
    message: String,
}

/// Handle to show and dismiss toasts. Cheap to copy into closures.
#[derive(Clone, Copy, PartialEq)]
pub struct Toasts {
    list: Signal<Vec<Toast>>,
    next_id: Signal<u64>,
    /// The [`ToastHost`]: timers run there, so they live as long as the signals.
    host: ScopeId,
}

pub fn use_toasts() -> Toasts {
    use_context()
}

impl Toasts {
    pub fn info(self, message: impl Into<String>) -> u64 {
        self.show_briefly(Kind::Info, message.into())
    }

    pub fn error(self, message: impl Into<String>) -> u64 {
        self.show_briefly(Kind::Error, message.into())
    }

    /// Returns whether the toast was still showing.
    pub fn dismiss(self, id: u64) -> bool {
        let mut list = self.list;
        let before = list.peek().len();
        list.retain(|toast| toast.id != id);
        list.peek().len() != before
    }

    fn show_briefly(self, kind: Kind, message: String) -> u64 {
        let id = self.push(kind, message);
        self.spawn(async move {
            sleep(SHOW_FOR).await;
            self.dismiss(id);
        });
        id
    }

    fn spawn(self, task: impl Future<Output = ()> + 'static) {
        Runtime::current().in_scope(self.host, || spawn(task));
    }

    fn push(self, kind: Kind, message: String) -> u64 {
        let (mut list, mut next_id) = (self.list, self.next_id);
        let id = *next_id.peek();
        next_id += 1;
        list.push(Toast { id, kind, message });
        id
    }
}

#[component]
pub fn ToastHost(children: Element) -> Element {
    let toasts = use_context_provider(|| Toasts {
        list: Signal::new(Vec::new()),
        next_id: Signal::new(0),
        host: current_scope_id(),
    });

    rsx! {
        {children}
        div { class: "pointer-events-none fixed inset-x-0 top-0 z-50 flex flex-col items-end gap-2 p-4",
            for toast in toasts.list.read().iter().cloned() {
                ToastView { key: "{toast.id}", toast, toasts }
            }
        }
    }
}

#[component]
fn ToastView(toast: Toast, toasts: Toasts) -> Element {
    let colors = match toast.kind {
        Kind::Error => "border-red-800 bg-red-700 text-white",
        Kind::Info => "border-edge bg-raised text-fg",
    };
    let id = toast.id;

    rsx! {
        div {
            class: "pointer-events-auto flex w-full max-w-sm items-center gap-3 rounded-lg border px-4 py-3 text-sm shadow-lg {colors}",
            role: if toast.kind == Kind::Error { "alert" } else { "status" },
            span { class: "flex-1", "{toast.message}" }
            button {
                class: "rounded px-2 py-1 font-semibold underline-offset-2 hover:underline",
                aria_label: "Dismiss",
                onclick: move |_| {
                    toasts.dismiss(id);
                },
                "✕"
            }
        }
    }
}
