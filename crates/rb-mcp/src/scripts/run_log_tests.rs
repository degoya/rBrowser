use rmcp::model::ContentBlock;

use super::*;

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

#[test]
fn a_run_reads_as_one_line_with_each_inner_call_and_its_outcome() {
    let inner = InnerCalls::default();
    inner.note("navigate", ms(120), &Ok("{}".to_owned()));
    inner.note(
        "evaluate",
        ms(3),
        &Err(r#"{"code":"evaluate.disabled","message":"off"}"#.to_owned()),
    );
    inner.note("views_list", ms(1), &Err("not json".to_owned()));
    let (calls, more) = inner.taken();
    assert_eq!(more, 0);
    assert_eq!(
        inner_line(&calls, more),
        "navigate 120ms ok, evaluate 3ms evaluate.disabled, views_list 1ms tool.failed"
    );
    assert_eq!(inner_line(&[], 0), "none");
}

#[test]
fn past_fifty_calls_the_rest_are_counted() {
    let inner = InnerCalls::default();
    for _ in 0..(MAX_LOGGED + 4) {
        inner.note("reload", ms(2), &Ok("{}".to_owned()));
    }
    let (calls, more) = inner.taken();
    assert_eq!(calls.len(), MAX_LOGGED);
    assert_eq!(more, 4);
    assert!(inner_line(&calls, more).ends_with(", +4 more"));
}

#[test]
fn the_outcome_is_ok_or_the_answers_code_and_never_its_words() {
    let ok = CallToolResult::success(vec![ContentBlock::text(r#"{"result":1}"#)]);
    assert_eq!(outcome(&ok), "ok");
    let failed = super::super::answer::refused("script.timeout", "the script ran too long", None);
    assert_eq!(outcome(&failed), "script.timeout");
    let bare = CallToolResult::error(vec![ContentBlock::text("words with a secret")]);
    assert_eq!(outcome(&bare), "tool.failed");
}
