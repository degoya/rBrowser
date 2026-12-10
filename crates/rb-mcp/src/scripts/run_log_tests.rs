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

#[test]
fn a_run_is_one_entry_of_the_activity_record_with_its_inner_calls_and_no_words() {
    let activity = Activity::new();
    let inner = InnerCalls::default();
    inner.note(
        "navigate",
        ms(120),
        &Ok(r#"{"secret":"page text"}"#.to_owned()),
    );
    inner.note(
        "evaluate",
        ms(3),
        &Err(r#"{"code":"evaluate.disabled","message":"a message"}"#.to_owned()),
    );
    let failed = super::super::answer::refused("script.timeout", "the script ran too long", None);
    record_in(
        &activity,
        "script_overflow_check",
        ms(1_500),
        &failed,
        &inner,
    );
    let runs = activity.runs();
    assert_eq!(runs.len(), 1);
    let run = &runs[0];
    assert_eq!(run.tool, "script_overflow_check");
    assert_eq!(run.duration, ms(1_500));
    assert_eq!(run.outcome, "script.timeout");
    assert_eq!(run.more, 0);
    assert_eq!(
        run.calls,
        [
            InnerCall {
                tool: "navigate".to_owned(),
                duration: ms(120),
                code: None,
            },
            InnerCall {
                tool: "evaluate".to_owned(),
                duration: ms(3),
                code: Some("evaluate.disabled".to_owned()),
            },
        ]
    );
    let text = format!("{run:?}");
    assert!(
        !text.contains("page text") && !text.contains("a message"),
        "{text}"
    );
}

#[test]
fn a_run_refused_before_the_engine_is_one_entry_with_its_code_and_no_calls() {
    let activity = Activity::new();
    let refusal = super::super::answer::refused(
        "args.invalid",
        "args is longer than 65536 bytes as JSON: a secret",
        None,
    );
    let answered = refused_run_in(&activity, "script_run", refusal.clone());
    assert_eq!(answered, refusal, "the refusal is answered as it was");
    let runs = activity.runs();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].tool, "script_run");
    assert_eq!(runs[0].outcome, "args.invalid");
    assert_eq!(runs[0].duration, Duration::ZERO);
    assert!(runs[0].calls.is_empty() && runs[0].more == 0);
    assert!(!format!("{:?}", runs[0]).contains("secret"));
}
