use super::*;

#[test]
fn the_core_runtime_grows_with_the_cores_between_its_floor_and_its_cap() {
    let counts: Vec<usize> = [1, 2, 4, 6, 8, 12, 64].into_iter().map(workers).collect();
    assert_eq!(counts, [2, 2, 2, 3, 4, 4, 4]);
}
