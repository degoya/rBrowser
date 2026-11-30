use rb_ipc::core_error_codes::NO_PROJECT;
use rb_ipc::{CODED_ARG_SUFFIX, coded_arg};

use super::*;

#[test]
fn a_flow_error_is_coded_with_the_names_it_tells() {
    assert_eq!(FlowError::NoProject.core_error().code, NO_PROJECT);
    let error = FlowError::Busy("login".into()).core_error();
    assert_eq!(error.code, "errors.flows.busy");
    assert_eq!(error.params.get("name").map(String::as_str), Some("login"));
    assert_eq!(error.message, FlowError::Busy("login".into()).to_string());
}

#[test]
fn a_missing_flow_lists_the_known_ones_or_says_there_are_none() {
    let error = FlowError::NotFound {
        name: "x".into(),
        known: vec!["a".into(), "b".into()],
    }
    .core_error();
    assert_eq!(error.code, "errors.flows.not_found");
    assert_eq!(error.params.get("known").map(String::as_str), Some("a, b"));
    let error = FlowError::NotFound {
        name: "x".into(),
        known: Vec::new(),
    }
    .core_error();
    assert_eq!(error.code, "errors.flows.not_found_none");
    assert_eq!(
        FlowError::NoName(Vec::new()).core_error().code,
        "errors.flows.no_name_none"
    );
}

#[test]
fn every_flow_error_has_a_key_of_its_own_family_or_a_shared_one() {
    let all = [
        FlowError::NoProject,
        FlowError::Untrusted,
        FlowError::BadDir(".git".into()),
        FlowError::BadName("../x".into()),
        FlowError::NoName(vec!["a".into()]),
        FlowError::NoViews("none visible".into()),
        FlowError::Busy("a".into()),
        FlowError::Recording("r".into()),
        FlowError::NothingYet,
        FlowError::Io("disk full".into()),
        FlowError::Sidecar("gone".into()),
        FlowError::Proxy("refused".into()),
    ];
    for error in all {
        let code = error.core_error().code;
        assert!(code.starts_with("errors."), "{error:?}: {code}");
    }
}

#[test]
fn the_notice_arguments_are_the_text_and_its_coded_form() {
    let [text, coded] = FlowError::NothingYet.notice_args();
    assert_eq!(text, ("error", "no flow ran yet".to_owned()));
    let args = [text, coded]
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect();
    let error = coded_arg(&args, "error").expect("coded");
    assert_eq!(error.code, "errors.flows.nothing_yet");
}

#[test]
fn the_coded_argument_is_named_by_the_protocols_suffix() {
    assert_eq!(ERROR_CODED_ARG, format!("error{CODED_ARG_SUFFIX}"));
}
