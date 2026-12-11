use std::fs;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn every_path_is_owned_only_by_the_repository_owner() {
    let path = repo_root().join(".github/CODEOWNERS");
    let contents = fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    let entries: Vec<&str> = contents
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();

    assert_eq!(
        entries,
        vec!["* @Aariso0"],
        "CODEOWNERS must name @Aariso0 as the only owner of every path"
    );
}
