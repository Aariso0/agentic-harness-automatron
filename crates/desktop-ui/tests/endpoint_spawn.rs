use automatron_ui::endpoint::{self, candidates, data_dir, seed, spawn_spec, EndpointOptions};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

fn root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "automatron-endpoint-{name}-{}-{:?}",
        std::process::id(),
        thread::current().id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("root");
    root
}

#[test]
fn test_ac5_endpoint_resolution_public_contract() {
    let options = EndpointOptions {
        explicit: None,
        env: Some(PathBuf::from("/env/automatron.sock")),
        runtime_dir: Some(PathBuf::from("/run/user/1000")),
    };
    assert_eq!(
        candidates(&options),
        vec![
            PathBuf::from("/env/automatron.sock"),
            PathBuf::from("/run/user/1000/automatron/ui.sock"),
            PathBuf::from("/tmp/automatron-harness.sock"),
        ]
    );
    assert_eq!(
        endpoint::resolve(&options, |path| path
            == Path::new("/run/user/1000/automatron/ui.sock")),
        Some(PathBuf::from("/run/user/1000/automatron/ui.sock"))
    );
}

#[test]
fn test_ac6_seed_and_spawn_spec_public_contract() {
    let root = root("seed");
    let data = data_dir(Some(root.join("data")), None);
    seed(&data, b"{\"allowed_paths\":[]}").expect("seed");
    assert!(data.join("audit").is_dir());
    assert!(data.join("memory").is_dir());
    assert_eq!(
        fs::read(data.join("config/permissions.json")).expect("config"),
        b"{\"allowed_paths\":[]}"
    );

    let spec = spawn_spec(
        &root.join("automatron-ui"),
        &root.join("run/ui.sock"),
        &data,
    );
    assert_eq!(spec.program, root.join("automatron-harness"));
    assert_eq!(
        spec.args,
        vec![
            "--pipe-name".to_string(),
            root.join("run/ui.sock").to_string_lossy().to_string(),
        ]
    );
    assert_eq!(spec.cwd, data);

    let _ = fs::remove_dir_all(&root);
}
