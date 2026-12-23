//! The theme, kept in localStorage. The server renders dark; a stored choice
//! loads after.

use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub struct Prefs {
    pub light: Signal<bool>,
}

/// Applies the stored theme before the page first paints. Dark is the default.
pub const THEME_SCRIPT: &str = r#"try { if (localStorage.getItem("theme") === "light") document.documentElement.classList.add("light"); } catch (_) {}"#;

const LOAD: &str =
    r#"try { return localStorage.getItem("theme") === "light"; } catch (_) { return false; }"#;

/// Provides [`Prefs`] below; call once, in the root component.
pub fn use_prefs_provider() {
    let prefs = use_context_provider(|| Prefs {
        light: Signal::new(false),
    });
    use_effect(move || {
        let mut light = prefs.light;
        spawn(async move {
            if let Ok(is_light) = document::eval(LOAD).join().await {
                light.set(is_light);
            }
        });
    });
}

pub fn use_prefs() -> Prefs {
    use_context()
}

impl Prefs {
    pub fn toggle_theme(mut self) {
        let light = !(self.light)();
        self.light.set(light);
        document::eval(&format!(
            r#"document.documentElement.classList.toggle("light", {light});
            try {{ localStorage.setItem("theme", "{}"); }} catch (_) {{}}"#,
            if light { "light" } else { "dark" }
        ));
    }
}
