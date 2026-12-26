use super::{Error, reserve_results};

#[test]
fn failed_reservation_has_no_program_or_position() {
    let failure = reserve_results(usize::MAX).unwrap_err();
    assert_eq!(failure.program_index(), None);
    assert_eq!(
        failure.to_string(),
        "compiled batch failed before execution"
    );
    assert_eq!(
        failure.into_error(),
        Error::type_error("Cannot allocate compiled batch results")
    );
}
