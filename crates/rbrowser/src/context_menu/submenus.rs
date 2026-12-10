//! The submenus the main menu's groups take from the model ([`super::groups`]): Screenshot,
//! Video, Checks with the analyzer, and Panels.

use serde_json::{Value, json};

use super::{
    ANALYZE, Action, Builder, Item, KEY_CHECKS, KEY_PANELS, KEY_SCREENSHOT, KEY_VIDEO, Label, Mark,
};

impl Builder<'_> {
    pub(super) fn screenshot(&mut self) -> Item {
        let attached = self.state.attached;
        let this = self.this_view();
        let (element_enabled, element) = match self.state.point {
            Some((x, y)) => (
                attached,
                json!({ "target": self.state.view, "at": { "x": x, "y": y, "dip": true } }),
            ),
            None => (false, this.clone()),
        };
        let mut items = vec![
            self.run(
                "contextmenu.screenshot.this_viewport",
                attached,
                "capture.views",
                this.clone(),
            ),
            self.run(
                "contextmenu.screenshot.this_full_page",
                attached,
                "capture.full_page",
                this,
            ),
            self.run(
                "contextmenu.screenshot.element",
                element_enabled,
                "capture.element",
                element,
            ),
            self.run(
                "contextmenu.screenshot.all_viewport",
                true,
                "capture.all_viewport",
                json!({}),
            ),
            self.run(
                "contextmenu.screenshot.all_full_page",
                true,
                "capture.full_page",
                json!({}),
            ),
            self.run(
                "contextmenu.screenshot.overview",
                true,
                "capture.overview",
                json!({}),
            ),
        ];
        // RB-094-03: this view's page and breakpoint in Chromium, Firefox and WebKit.
        let engines = crate::engine_compare::defs::ENGINES_COMMAND;
        if self.state.knows(engines) {
            let view = json!({ "view": self.state.view.0 });
            items.push(self.run(
                "contextmenu.screenshot.compare_engines",
                true,
                engines,
                view,
            ));
        }
        self.submenu(Label::Key(KEY_SCREENSHOT), items)
    }

    pub(super) fn video(&mut self) -> Item {
        let view = self.state.view;
        let this = self.this_view();
        let (this_key, this_enabled) = match &self.state.recording {
            Some(views) if views.contains(&view) => ("contextmenu.video.stop", true),
            // One recording at a time: another view's blocks this one.
            Some(_) => ("contextmenu.video.record", false),
            None => ("contextmenu.video.record", self.state.attached),
        };
        let all_key = if self.state.recording.is_some() {
            "contextmenu.video.stop_all"
        } else {
            "contextmenu.video.record_all"
        };
        let items = vec![
            self.run(this_key, this_enabled, crate::video::defs::TOGGLE, this),
            self.run(all_key, true, crate::video::defs::TOGGLE_ALL, json!({})),
        ];
        self.submenu(Label::Key(KEY_VIDEO), items)
    }

    pub(super) fn checks(&mut self) -> Item {
        let state = self.state;
        let busy = state.checks_busy;
        let mut items = vec![self.run(
            "contextmenu.checks.run_all",
            !busy,
            crate::checks::RUN_ALL_COMMAND,
            json!({}),
        )];
        for check in &state.checks {
            let args = self.this_view();
            items.push(self.labelled(
                Label::Text(check.title.clone()),
                state.attached,
                Mark::None,
                Action::Run {
                    command: check.command.clone(),
                    args,
                },
            ));
        }
        self.submenu(Label::Key(KEY_CHECKS), items)
    }

    /// The analyzer's window, as the chord opens it: only `Null` does (a value is a detection
    /// request).
    pub(super) fn analyze(&mut self) -> Item {
        self.run("contextmenu.checks.analyze", true, ANALYZE, Value::Null)
    }

    pub(super) fn panels(&mut self) -> Item {
        let state = self.state;
        let mut items = vec![self.run(
            "contextmenu.panels.findings",
            true,
            "panels.findings",
            json!({}),
        )];
        if state.knows(crate::sitemap::defs::PANEL) {
            items.push(self.run(
                "contextmenu.panels.sitemap",
                true,
                crate::sitemap::defs::PANEL,
                json!({}),
            ));
        }
        // The Videos panel beside the other panels (RB-090-63, the menu audit).
        if state.knows(crate::video::defs::PANEL) {
            let videos = crate::video::defs::PANEL;
            items.push(self.run("contextmenu.panels.videos", true, videos, json!({})));
        }
        for panel in &state.panels {
            let args = json!({ "plugin": panel.plugin, "panel": panel.panel, "view": state.view });
            items.push(self.labelled(
                Label::Text(panel.title.clone()),
                true,
                Mark::None,
                Action::Run {
                    command: rb_plugin_host::PANELS_COMMAND.to_owned(),
                    args,
                },
            ));
        }
        self.submenu(Label::Key(KEY_PANELS), items)
    }
}
