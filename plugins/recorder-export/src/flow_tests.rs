use super::flow;
use crate::globals::{GLOBALS, used};
use crate::model::parse_request;

const RECORDING: &str = r##"{ "version": 1, "name": "login",
    "startUrl": "http://127.0.0.1:8000/recorder.html",
    "breakpoints": [{ "id": "mobile", "width": 390, "height": 844, "deviceScaleFactor": 3 }],
    "startedAtMs": 1, "appVersion": "0.5.0",
    "steps": [
      { "id": 1, "action": { "type": "navigate", "url": "http://127.0.0.1:8000/recorder.html" },
        "view": "mobile", "atMs": 0 },
      { "id": 2, "action": { "type": "fill", "value": "{{secret:password}}", "secret": true,
          "target": { "selectors": [{ "kind": "css", "path": "#password" }] } },
        "view": "mobile", "atMs": 1 },
      { "id": 3, "action": { "type": "click",
          "target": { "selectors": [{ "kind": "role", "role": "button", "name": "Menu" },
                                    { "kind": "css", "path": "#burger" }] } },
        "view": "mobile", "atMs": 2, "onlyIn": ["mobile"] }
    ] }"##;

#[test]
fn the_flow_is_a_module_whose_default_export_takes_the_globals() {
    // RB-100-02: the head comments above the export, the secret helper at the module's top
    // level, the steps one level in; only the globals the steps use are destructured.
    let text = flow(&parse_request(RECORDING).expect("a recording")).expect("a flow");
    assert_eq!(
        text,
        "// @description Exported by rBrowser (recorder-export) from the recording \"login\".\n\
         // Secrets are never written here: the steps read RB_SECRET_PASSWORD from the \
         environment and stop with an error when one is not set. rBrowser's flow runner passes \
         no environment variables to a flow yet.\n\
         function rbSecret(name: string): string {\n\
         \x20 const value = process.env[name];\n\
         \x20 if (value === undefined || value === '') {\n\
         \x20   throw new Error(`The secret ${name} is not set in the environment.`);\n\
         \x20 }\n\
         \x20 return value;\n\
         }\n\
         export default async ({ page, view, step }) => {\n\
         \x20 // Step 1: navigate\n\
         \x20 await step('Step 1: navigate', async () => {\n\
         \x20   await page.goto('http://127.0.0.1:8000/recorder.html');\n\
         \x20 });\n\
         \x20 // Step 2: fill\n\
         \x20 await step('Step 2: fill', async () => {\n\
         \x20   await page.locator('#password').fill(rbSecret('RB_SECRET_PASSWORD'));\n\
         \x20 });\n\
         \x20 // Step 3: click (only in mobile)\n\
         \x20 await step('Step 3: click', async () => {\n\
         \x20   if (['mobile'].includes(view.breakpoint)) {\n\
         \x20     await page.getByRole('button', { name: 'Menu', exact: true }).filter({ visible: true }).first().click();\n\
         \x20   }\n\
         \x20 });\n\
         };\n"
    );
    assert!(!text.contains("import "));
}

#[test]
fn nothing_awaits_or_uses_a_global_outside_the_default_export() {
    // RB-100-02: a linter sees no top-level `await` (`antfu/no-top-level-await`) and no
    // undeclared `page`, `view`, `expect`, `env` or `step`.
    let text = flow(&parse_request(RECORDING).expect("a recording")).expect("a flow");
    let lines: Vec<&str> = text.lines().collect();
    let export = lines
        .iter()
        .position(|line| line.starts_with("export default async ("))
        .expect("a default export");
    assert_eq!(lines.last(), Some(&"};"), "{text}");
    assert_eq!(
        lines
            .iter()
            .filter(|line| line.starts_with("export"))
            .count(),
        1,
        "{text}"
    );
    let outside = lines[..export].join("\n");
    assert!(!outside.contains("await"), "{outside}");
    assert_eq!(used(&outside, &GLOBALS), Vec::<&str>::new(), "{outside}");
    for line in &lines[export + 1..lines.len() - 1] {
        assert!(
            line.is_empty() || line.starts_with("  "),
            "not inside: {line}"
        );
    }
}

#[test]
fn a_recording_without_steps_exports_a_function_without_parameters() {
    let recording = r#"{ "version": 1, "name": "empty", "startUrl": "http://127.0.0.1:8000/",
        "breakpoints": [], "startedAtMs": 1, "appVersion": "0.5.0", "steps": [] }"#;
    let text = flow(&parse_request(recording).expect("a recording")).expect("a flow");
    assert!(
        text.ends_with("export default async () => {\n};\n"),
        "{text}"
    );
}
