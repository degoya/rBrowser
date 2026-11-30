//! The steps of a recording as Playwright statements, shared by the spec and the flow: both
//! run against `page` with `expect` from `@playwright/test`.
//!
//! Every step starts with a stable comment (`// Step <id>: <kind>[ - <name>]`) - its id stays
//! when steps are reordered, so a diff between two exports shows what changed. An `onlyIn` step
//! runs inside a guard: in the spec on the project's name (`test.info().project.name`), in the
//! flow on the view's breakpoint (`view.breakpoint`). At the `recorded` pace ([`crate::pace`]) a
//! step's recorded pause is a `page.waitForTimeout` before any guard - in the spec below the
//! step's comment, in the flow first inside its `step(...)`, so the step a run reports is the one
//! waiting; a hover keeps a short dwell before the step after it ([`crate::pace::pauses`],
//! RB-090-84).
//!
//! RB-092-01: a pause set in the editor (`pauseMs`) replaces the measured one; the editor's
//! fixed `wait` is a `page.waitForTimeout` at every pace.
//!
//! RB-090-87: a step with the pointer's way moves the pointer along it before its action, in a
//! view of the recording's size ([`crate::path`]); the way's time is part of the step's pause.
//!
//! RB-090-76: in the flow each step runs inside the runner's `step('Step <id>: <kind>', ...)`,
//! so a run's result names the step that failed or ran out of time. A navigation that follows
//! clicks (or keys) of only some breakpoints takes the others there with `page.goto` before its
//! URL is expected - as the navigation sync took their views along while recording; every
//! breakpoint that clicked or pressed something since the navigation before went its own way.
//! A `fill` of a checkbox, radio or switch (by its role; a recording made before the recorder
//! knew better) is left out when a `check` or `uncheck` of the same control follows, which
//! carries the state, and is a `check` otherwise.

use crate::js::{Secrets, comment, number, relative_url, secret as secret_value, string};
use crate::locator::locator;
use crate::model::{
    Action, Assertion, Locator, LocatorPreference, RecordedBreakpoint, Selector, Step,
};
use crate::pace::{MAX_PAUSE_MS, Pace, pauses};

/// Where the steps go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guard {
    /// A Playwright test: `onlyIn` compares the project's name.
    Project,
    /// An rBrowser flow: `onlyIn` compares the view's breakpoint.
    Breakpoint,
}

/// What every step of one file shares, and the secrets it used.
#[derive(Clone, Debug)]
pub struct Context {
    guard: Guard,
    preference: LocatorPreference,
    base_url: Option<String>,
    pace: Pace,
    /// The least pause before a step at the `recorded` pace (`automation.recorder.minPauseMs`).
    min_pause_ms: u64,
    /// The recording's breakpoints: a step's way moves only in a view of its size (RB-090-87).
    sizes: Vec<RecordedBreakpoint>,
    /// The environment variables of the secrets used so far.
    pub secrets: Secrets,
}

impl Context {
    /// A context for `guard`; URLs on `base_url`'s origin are written relative to it.
    pub fn new(guard: Guard, preference: LocatorPreference, base_url: Option<String>) -> Self {
        Self {
            guard,
            preference,
            base_url,
            pace: Pace::Fast,
            min_pause_ms: 0,
            sizes: Vec::new(),
            secrets: Secrets::default(),
        }
    }

    /// The same context at `pace`.
    #[must_use]
    pub fn paced(mut self, pace: Pace) -> Self {
        self.pace = pace;
        self
    }

    /// The same context with the recording's breakpoints, whose sizes a step's way needs.
    #[must_use]
    pub fn sized(mut self, breakpoints: &[RecordedBreakpoint]) -> Self {
        self.sizes = breakpoints.to_vec();
        self
    }

    /// The same context with `min_ms` as the least pause before a step at the `recorded` pace.
    #[must_use]
    pub fn least_pause(mut self, min_ms: u64) -> Self {
        self.min_pause_ms = min_ms;
        self
    }
}

/// A step the exporter cannot write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepError {
    /// The step's id.
    pub step: u32,
    /// Why, as the name of its failure code `errors.step_<reason>` (RB-110-19):
    /// `no_selector` or `secret_placeholder`.
    pub reason: String,
}

/// The pause before each step that is written - a left-out legacy fill has none - as `(step id,
/// ms)` at the `recorded` pace with the least pause `min_ms` ([`crate::pace::pauses`]). The one
/// rule: the flow waits these, the host's run budget adds them up and the Recorder panel shows
/// them (the `pauses` format, RB-090-84).
#[must_use]
pub fn step_pauses(steps: &[Step], min_ms: u64) -> Vec<(u32, u64)> {
    let written: Vec<&Step> = steps
        .iter()
        .enumerate()
        .filter(|(index, _)| left_out(steps, *index).is_none())
        .map(|(_, step)| step)
        .collect();
    let timing: Vec<(u64, bool)> = written
        .iter()
        .map(|step| (step.at_ms, matches!(step.action, Action::Hover { .. })))
        .collect();
    // A pause set in the editor takes the measured one's place, capped alike (RB-092-01).
    written
        .iter()
        .zip(pauses(&timing, min_ms))
        .map(|(step, measured)| {
            let pause = step.pause_ms.map_or(measured, |ms| ms.min(MAX_PAUSE_MS));
            (step.id, pause)
        })
        .collect()
}

/// `steps` as statements, each line indented by `depth` levels of two spaces.
///
/// # Errors
///
/// A step has no selector Playwright can use.
pub fn render(steps: &[Step], context: &mut Context, depth: usize) -> Result<String, StepError> {
    let mut out = String::new();
    let mut waits = step_pauses(steps, context.min_pause_ms)
        .into_iter()
        .map(|(_, ms)| ms);
    // The breakpoints of the clicks and keys since the last navigation step; `all` when one
    // ran in every breakpoint.
    let mut clicked: Vec<&str> = Vec::new();
    let mut clicked_all = false;
    let subject = match context.guard {
        Guard::Project => "test.info().project.name",
        Guard::Breakpoint => "view.breakpoint",
    };
    for (index, step) in steps.iter().enumerate() {
        if let Some(next) = left_out(steps, index) {
            let mut title = format!("Step {}: fill", step.id);
            let only_in = ids(step);
            if !only_in.is_empty() {
                title.push_str(&format!(" (only in {})", comment(&only_in.join(", "))));
            }
            line(
                &mut out,
                depth,
                &format!("// {title} - left out: step {} sets the control", next.id),
            );
            continue;
        }
        let statement = statement(&step.action, context).map_err(|reason| StepError {
            step: step.id,
            reason,
        })?;
        let mut label = format!("Step {}: {}", step.id, kind(&step.action));
        if let Some(name) = step.name.as_deref().map(comment).filter(|n| !n.is_empty()) {
            label.push_str(&format!(" - {name}"));
        }
        let only_in = ids(step);
        let mut title = label.clone();
        if !only_in.is_empty() {
            title.push_str(&format!(" (only in {})", comment(&only_in.join(", "))));
        }
        line(&mut out, depth, &format!("// {title}"));
        let pause = waits.next().unwrap_or(0);
        let way = crate::path::way(step, &context.sizes, context.guard, context.pace, pause);
        let before = way.as_ref().map_or(pause, |way| way.before_ms);
        let wait = (context.pace == Pace::Recorded && before > 0)
            .then(|| format!("await page.waitForTimeout({before});"));
        // The body as (depth below the step, text). In the flow the pause waits inside the step,
        // so the step a run reports is the one waiting (RB-090-84).
        let mut body = Vec::new();
        match (&wait, context.guard) {
            (Some(wait), Guard::Breakpoint) => body.push((0, wait.clone())),
            (Some(wait), Guard::Project) => line(&mut out, depth, wait),
            (None, _) => {}
        }
        let inner = usize::from(!only_in.is_empty());
        if inner == 1 {
            body.push((
                0,
                format!("if ([{}].includes({subject})) {{", list(&only_in)),
            ));
        }
        match &step.action {
            Action::WaitForUrl { url } => {
                if !clicked_all && catch_up(&clicked, &only_in) {
                    let to = url_expr(url, context);
                    body.push((
                        inner,
                        format!("if (![{}].includes({subject})) {{", list(&clicked)),
                    ));
                    body.push((inner + 1, format!("await page.goto({to});")));
                    body.push((inner, "}".to_owned()));
                }
                clicked.clear();
                clicked_all = false;
            }
            Action::Navigate { .. } => {
                clicked.clear();
                clicked_all = false;
            }
            Action::Click { .. } | Action::Dblclick { .. } | Action::Press { .. } => {
                if only_in.is_empty() {
                    clicked_all = true;
                }
                for id in &only_in {
                    if !clicked.contains(id) {
                        clicked.push(*id);
                    }
                }
            }
            _ => {}
        }
        if let Some(way) = way {
            body.extend(
                way.lines
                    .into_iter()
                    .map(|(below, text)| (inner + below, text)),
            );
        }
        body.push((inner, statement));
        if inner == 1 {
            body.push((0, "}".to_owned()));
        }
        if context.guard == Guard::Breakpoint {
            line(
                &mut out,
                depth,
                &format!("await step({}, async () => {{", string(&label)),
            );
            for (below, text) in &body {
                line(&mut out, depth + 1 + below, text);
            }
            line(&mut out, depth, "});");
        } else {
            for (below, text) in &body {
                line(&mut out, depth + below, text);
            }
        }
    }
    Ok(out)
}

/// The step after the one at `index` when it sets the control the legacy fill at `index` filled:
/// that fill is left out ([`sets_toggle`]).
fn left_out(steps: &[Step], index: usize) -> Option<&Step> {
    let step = steps.get(index)?;
    steps.get(index + 1).filter(|next| sets_toggle(step, next))
}

/// The breakpoints `step` runs in; empty for all.
fn ids(step: &Step) -> Vec<&str> {
    step.only_in
        .iter()
        .map(String::as_str)
        .filter(|id| !id.is_empty())
        .collect()
}

/// The breakpoint ids as a JavaScript array's items.
fn list(ids: &[&str]) -> String {
    ids.iter()
        .map(|id| string(id))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Whether a navigation of the breakpoints `navigated` (empty: all) needs a `page.goto` where
/// none of the clicks before it, of the breakpoints `clicked`, happened.
fn catch_up(clicked: &[&str], navigated: &[&str]) -> bool {
    !clicked.is_empty()
        && (navigated.is_empty() || navigated.iter().any(|id| !clicked.contains(id)))
}

/// Whether `step` is a legacy `fill` of a checkbox whose state `next` - a `check` or `uncheck`
/// of the same control - sets.
fn sets_toggle(step: &Step, next: &Step) -> bool {
    let Action::Fill { target, .. } = &step.action else {
        return false;
    };
    let (Action::Check { target: other } | Action::Uncheck { target: other }) = &next.action else {
        return false;
    };
    is_toggle(target) && target.selectors == other.selectors && target.hosts == other.hosts
}

/// Whether `target` is a checkbox, radio or switch by its role: it takes `check`, never `fill`.
fn is_toggle(target: &Locator) -> bool {
    target.selectors.iter().any(|selector| {
        matches!(selector, Selector::Role { role, .. } if matches!(role.as_str(), "checkbox" | "radio" | "switch"))
    })
}

fn line(out: &mut String, depth: usize, text: &str) {
    out.push_str(&"  ".repeat(depth));
    out.push_str(text);
    out.push('\n');
}

/// The step's kind in its comment.
fn kind(action: &Action) -> &'static str {
    match action {
        Action::Navigate { .. } => "navigate",
        Action::Click { .. } => "click",
        Action::Dblclick { .. } => "dblclick",
        Action::Fill { target, .. } if is_toggle(target) => "check",
        Action::Fill { .. } => "fill",
        Action::Press { .. } => "press",
        Action::Select { .. } => "select",
        Action::Check { .. } => "check",
        Action::Uncheck { .. } => "uncheck",
        Action::Hover { .. } => "hover",
        Action::Scroll { .. } => "scroll",
        Action::WaitForUrl { .. } => "waitForUrl",
        Action::WaitFor { .. } => "waitFor",
        Action::Wait { .. } => "wait",
        Action::Assert { assertion } => match assertion {
            Assertion::Visible { .. } => "assert visible",
            Assertion::Text { .. } => "assert text",
            Assertion::Value { .. } => "assert value",
            Assertion::Url { .. } => "assert url",
        },
    }
}

/// The one statement of `action`.
fn statement(action: &Action, context: &mut Context) -> Result<String, String> {
    let preference = context.preference;
    let at = |target: &Locator| locator(target, preference);
    Ok(match action {
        Action::Navigate { url } => format!("await page.goto({});", url_expr(url, context)),
        Action::Click {
            target,
            button,
            modifiers,
        } => {
            let mut options = Vec::new();
            if let Some(button @ ("right" | "middle")) = button.as_deref() {
                options.push(format!("button: {}", string(button)));
            }
            let keys = modifier_names(*modifiers);
            if !keys.is_empty() {
                let keys: Vec<String> = keys.iter().map(|key| string(key)).collect();
                options.push(format!("modifiers: [{}]", keys.join(", ")));
            }
            if options.is_empty() {
                format!("await {}.click();", at(target)?)
            } else {
                format!("await {}.click({{ {} }});", at(target)?, options.join(", "))
            }
        }
        Action::Dblclick { target } => format!("await {}.dblclick();", at(target)?),
        Action::Fill { target, .. } if is_toggle(target) => {
            format!("await {}.check();", at(target)?)
        }
        Action::Fill {
            target,
            value: text,
            secret,
        } => {
            let target = at(target)?;
            let value = if *secret {
                secret_value(text, &mut context.secrets)
                    .ok_or_else(|| "secret_placeholder".to_owned())?
            } else {
                string(text)
            };
            format!("await {target}.fill({value});")
        }
        Action::Press {
            target,
            key,
            modifiers,
        } => {
            let mut chord: Vec<&str> = modifier_names(*modifiers);
            chord.push(key);
            let chord = string(&chord.join("+"));
            match target {
                Some(target) => format!("await {}.press({chord});", at(target)?),
                None => format!("await page.keyboard.press({chord});"),
            }
        }
        Action::Select {
            target,
            value: chosen,
            indexes,
        } => {
            let target = at(target)?;
            let argument = match (chosen, indexes.as_slice()) {
                (_, several) if several.len() > 1 => {
                    let list: Vec<String> = several
                        .iter()
                        .map(|index| format!("{{ index: {index} }}"))
                        .collect();
                    format!("[{}]", list.join(", "))
                }
                (Some(chosen), _) => string(chosen),
                (None, [index]) => format!("{{ index: {index} }}"),
                (None, _) => "[]".to_owned(),
            };
            format!("await {target}.selectOption({argument});")
        }
        Action::Check { target } => format!("await {}.check();", at(target)?),
        Action::Uncheck { target } => format!("await {}.uncheck();", at(target)?),
        Action::Hover { target } => format!("await {}.hover();", at(target)?),
        Action::Scroll { target, x, y } => {
            let (x, y) = (number(*x), number(*y));
            match target {
                Some(target) => format!(
                    "await {}.evaluate((element) => element.scrollTo({x}, {y}));",
                    at(target)?
                ),
                None => format!("await page.evaluate(() => window.scrollTo({x}, {y}));"),
            }
        }
        Action::WaitForUrl { url } => {
            format!("await expect(page).toHaveURL({});", url_expr(url, context))
        }
        Action::WaitFor { target } => format!("await {}.waitFor();", at(target)?),
        Action::Wait { ms } => format!("await page.waitForTimeout({});", ms.min(&MAX_PAUSE_MS)),
        Action::Assert { assertion } => match assertion {
            Assertion::Visible { target } => {
                format!("await expect({}).toBeVisible();", at(target)?)
            }
            Assertion::Text { target, text } => {
                let target = at(target)?;
                format!("await expect({target}).toHaveText({});", string(text))
            }
            Assertion::Value {
                target,
                value: expected,
            } => {
                let target = at(target)?;
                format!("await expect({target}).toHaveValue({});", string(expected))
            }
            Assertion::Url { url } => {
                format!("await expect(page).toHaveURL({});", url_expr(url, context))
            }
        },
    })
}

/// A URL as a literal: relative to the base URL in the spec. Never a secret.
fn url_expr(url: &str, context: &Context) -> String {
    string(&relative_url(url, context.base_url.as_deref()))
}

/// The CDP modifier bits (1 Alt, 2 Ctrl, 4 Meta, 8 Shift) as Playwright's names.
fn modifier_names(bits: u8) -> Vec<&'static str> {
    [(1, "Alt"), (2, "Control"), (4, "Meta"), (8, "Shift")]
        .into_iter()
        .filter(|(bit, _)| bits & bit != 0)
        .map(|(_, name)| name)
        .collect()
}

#[cfg(test)]
#[path = "steps_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "steps_flow_tests.rs"]
mod flow_tests;
