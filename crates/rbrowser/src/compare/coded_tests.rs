use super::*;

#[test]
fn a_planning_error_names_what_it_refused() {
    let error = PlanError::UnknownEnvironment("staging".to_owned()).core_error();
    assert_eq!(error.code, "envcompare.error.unknown_environment");
    assert_eq!(error.params.get("id").map(String::as_str), Some("staging"));
    assert_eq!(
        error.message,
        PlanError::UnknownEnvironment("staging".to_owned()).to_string(),
        "the English text stays the MCP one"
    );
}

#[test]
fn a_run_error_has_its_own_code_and_a_planning_one_the_plans() {
    assert_eq!(RunError::Busy.core_error().code, "envcompare.error.busy");
    assert_eq!(
        RunError::Plan(PlanError::TooFewEnvironments)
            .core_error()
            .code,
        "envcompare.error.too_few_environments"
    );
    let failed = RunError::Failed("the disk is gone".to_owned()).core_error();
    assert_eq!(
        failed.params.get("detail").map(String::as_str),
        Some("the disk is gone")
    );
}

#[test]
fn every_code_has_a_sentence() {
    let errors = [
        RunError::NoProject,
        RunError::Busy,
        RunError::NotFound("x".to_owned()),
        RunError::Failed("x".to_owned()),
        RunError::Plan(PlanError::TooFewEnvironments),
        RunError::Plan(PlanError::UnknownEnvironment("x".to_owned())),
        RunError::Plan(PlanError::EnvironmentUrl("x".to_owned())),
        RunError::Plan(PlanError::BadPath("x".to_owned())),
        RunError::Plan(PlanError::ForeignHost("x".to_owned())),
        RunError::Plan(PlanError::Breakpoints("x".to_owned())),
    ];
    for error in errors {
        let code = error.core_error().code;
        assert!(rb_i18n::core_catalogue().get(&code).is_some(), "{code}");
    }
}
