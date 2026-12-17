#[test]
fn every_integration_file_is_registered_once() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut files = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".rs"))
        .collect::<Vec<_>>();
    let mut registered = [
        include_str!("arrays.rs"),
        include_str!("classes.rs"),
        include_str!("core.rs"),
        include_str!("revisions.rs"),
        include_str!("scalars.rs"),
    ]
    .iter()
    .flat_map(|suite| suite.lines())
    .filter_map(|line| {
        line.strip_prefix("#[path = \"../tests/")?
            .strip_suffix("\"]")
    })
    .collect::<Vec<_>>();
    files.sort();
    registered.sort();
    assert_eq!(
        files, registered,
        "run python3 tools/group_tests.py --write"
    );
}
