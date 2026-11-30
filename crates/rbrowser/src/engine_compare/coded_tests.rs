use super::*;

#[test]
fn a_planning_error_names_what_it_refused() {
    let error = PlanError::UnknownBreakpoint("tablet".to_owned()).core_error();
    assert_eq!(error.code, "enginecompare.error.unknown_breakpoint");
    assert_eq!(error.params.get("id").map(String::as_str), Some("tablet"));
    assert_eq!(
        error.message,
        PlanError::UnknownBreakpoint("tablet".to_owned()).to_string()
    );
}

#[test]
fn every_code_has_a_sentence() {
    let errors = [
        EngineRunError::NoProject,
        EngineRunError::Busy,
        EngineRunError::Failed("x".to_owned()),
        EngineRunError::Plan(PlanError::UnknownEngine("x".to_owned())),
        EngineRunError::Plan(PlanError::NoBreakpoint),
        EngineRunError::Plan(PlanError::UnknownBreakpoint("x".to_owned())),
        EngineRunError::Plan(PlanError::BadUrl("x".to_owned())),
        EngineRunError::Plan(PlanError::Emulation("x".to_owned())),
        EngineRunError::Plan(PlanError::UrlRefused("x".to_owned())),
    ];
    for error in errors {
        let code = error.core_error().code;
        assert!(rb_i18n::core_catalogue().get(&code).is_some(), "{code}");
    }
}
