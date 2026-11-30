use super::{GLOBALS, used};

#[test]
fn names_the_globals_a_body_uses_in_their_order() {
    let body = "  await step('Step 1: navigate', async () => {\n    \
                if (['mobile'].includes(view.breakpoint)) {\n      \
                await page.goto('http://127.0.0.1:8000/');\n    }\n  });\n";
    assert_eq!(used(body, &GLOBALS), vec!["page", "view", "step"]);
    assert_eq!(
        used("await expect(page).toHaveURL('x');", &GLOBALS),
        vec!["page", "expect"]
    );
}

#[test]
fn a_name_in_a_string_a_comment_or_after_a_dot_is_no_use() {
    let body = "// Step 1: click the view\n\
                await page.getByRole('button', { name: 'view \\' env' }).click();\n\
                await page.locator(\"#expect\").fill(`step`);\n\
                rbSecret('RB_SECRET_PAGE').step.view;\n";
    assert_eq!(used(body, &GLOBALS), vec!["page"]);
}

#[test]
fn a_longer_identifier_is_no_use() {
    assert_eq!(
        used("pages.views; stepper(); environment;", &GLOBALS),
        Vec::<&str>::new()
    );
}

#[test]
fn a_regular_expression_is_skipped_quotes_and_all() {
    // `js::whole_text` writes a quote unescaped; division is no regular expression.
    let body = "await page.locator('span').filter({ hasText: /^\\s*Don't\\s+\\/view\\s*$/ }).click();\n\
                await step('x', () => view.width / 2 / expect);\n";
    assert_eq!(used(body, &GLOBALS), vec!["page", "view", "expect", "step"]);
    assert_eq!(used("x(/^\\s*it's\\s*$/); env;", &GLOBALS), vec!["env"]);
}

#[test]
fn a_name_in_a_template_substitution_is_a_use() {
    // `${...}` is code: the recorder writes `${env}` into a URL.
    let code = "await page.goto(`${env}/login?w=${view.width}&q=${`${step}`}`);\nconst t = `env and view as text`;";
    assert_eq!(used(code, &GLOBALS), vec!["page", "view", "env", "step"]);
}
