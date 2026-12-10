use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn unique_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "automatron-release-{}-{nanos}",
        std::process::id()
    ))
}

#[test]
fn version_file_is_a_three_part_version() {
    let raw = fs::read_to_string(repo_root().join("VERSION")).expect("read VERSION");
    let version = raw.trim();
    let core = version
        .split_once(['-', '+'])
        .map(|(core, _)| core)
        .unwrap_or(version);
    let parts: Vec<&str> = core.split('.').collect();

    assert_eq!(parts.len(), 3, "VERSION is not x.y.z: {version}");
    for part in parts {
        assert!(!part.is_empty(), "empty version component: {version}");
        assert!(
            part.chars().all(|c| c.is_ascii_digit()),
            "non-numeric version component: {version}"
        );
    }
}

#[test]
fn sync_script_stamps_every_cargo_manifest() {
    let root = repo_root();
    let temp = unique_dir();
    fs::create_dir_all(temp.join("scripts")).expect("scripts dir");
    fs::create_dir_all(temp.join("crates/mcp")).expect("crate dir");
    fs::copy(root.join("VERSION"), temp.join("VERSION")).expect("copy VERSION");
    fs::copy(
        root.join("scripts/sync-version.sh"),
        temp.join("scripts/sync-version.sh"),
    )
    .expect("copy script");
    fs::write(
        temp.join("Cargo.toml"),
        "[package]\nname = \"root\"\nversion = \"9.9.9\"\n\n[workspace.package]\nversion = \"9.9.9\"\n",
    )
    .expect("write root manifest");
    fs::write(
        temp.join("crates/mcp/Cargo.toml"),
        "[package]\nname = \"mcp\"\nversion = \"9.9.9\"\n",
    )
    .expect("write crate manifest");

    let output = Command::new("sh")
        .arg(temp.join("scripts/sync-version.sh"))
        .output()
        .expect("run sync script");

    assert!(
        output.status.success(),
        "sync script failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let expected = fs::read_to_string(temp.join("VERSION")).expect("read VERSION");
    let expected = expected.trim();
    let root_manifest = fs::read_to_string(temp.join("Cargo.toml")).expect("read root manifest");
    let crate_manifest =
        fs::read_to_string(temp.join("crates/mcp/Cargo.toml")).expect("read crate manifest");

    assert_eq!(
        root_manifest
            .matches(&format!("version = \"{expected}\""))
            .count(),
        2,
        "root package and workspace package versions must both be stamped"
    );
    assert!(
        crate_manifest.contains(&format!("version = \"{expected}\"")),
        "crate version must be stamped"
    );

    fs::remove_dir_all(temp).expect("clean temp dir");
}

#[cfg(unix)]
#[test]
fn launcher_resolves_symlinks_and_seeds_policy() {
    use std::os::unix::fs::{symlink, PermissionsExt};

    let root = repo_root();
    let temp = unique_dir();
    let app = temp.join("app");
    let bin = app.join("usr/bin");
    let policy = app.join("usr/share/automatron/config");
    let host_data = temp.join("data");

    fs::create_dir_all(&bin).expect("bin dir");
    fs::create_dir_all(&policy).expect("policy dir");
    fs::create_dir_all(&host_data).expect("data dir");
    fs::copy(root.join("packaging/Voice-AI"), bin.join("Voice-AI")).expect("copy wrapper");
    fs::write(policy.join("permissions.json"), "{}\n").expect("write policy");

    let probe = bin.join("Voice-AI.bin");
    fs::write(
        &probe,
        "#!/bin/sh\nprintf 'pwd=%s\\n' \"$PWD\"\ntest -f config/permissions.json && printf 'policy=present\\n'\n",
    )
    .expect("write probe");
    for path in [&probe, &bin.join("Voice-AI")] {
        let mut perms = fs::metadata(path).expect("metadata").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path, perms).expect("chmod");
    }

    let run_launcher = |launcher: &std::path::Path, arg: &str| {
        Command::new("sh")
            .arg(launcher)
            .arg(arg)
            .env("XDG_DATA_HOME", &host_data)
            .env("HOME", temp.join("home"))
            .output()
            .expect("run launcher")
    };

    let assert_launched = |output: &std::process::Output| {
        assert!(
            output.status.success(),
            "launcher failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains(&format!("pwd={}", host_data.join("automatron").display())),
            "unexpected working directory: {stdout}"
        );
        assert!(
            stdout.contains("policy=present"),
            "policy was not seeded: {stdout}"
        );
    };

    symlink("usr/bin/Voice-AI", app.join("AppRun")).expect("apprun symlink");
    let output = run_launcher(&app.join("AppRun"), "--symlink");
    assert_launched(&output);

    fs::remove_file(app.join("AppRun")).expect("remove apprun symlink");
    fs::copy(root.join("packaging/Voice-AI"), app.join("AppRun")).expect("copy apprun");
    let mut perms = fs::metadata(app.join("AppRun"))
        .expect("apprun metadata")
        .permissions();
    perms.set_mode(0o755);
    fs::set_permissions(app.join("AppRun"), perms).expect("chmod apprun");

    let output = run_launcher(&app.join("AppRun"), "--root");
    assert_launched(&output);

    assert!(host_data
        .join("automatron/config/permissions.json")
        .is_file());

    fs::remove_dir_all(temp).expect("clean temp dir");
}

#[test]
fn release_workflow_is_driven_by_the_version_file() {
    let workflow =
        fs::read_to_string(repo_root().join(".github/workflows/release.yml")).expect("read release");
    let cmake = fs::read_to_string(repo_root().join("ui/CMakeLists.txt")).expect("read cmake");

    assert!(workflow.contains("paths: [\"VERSION\"]"));
    assert!(workflow.contains("scripts/sync-version.sh"));
    assert!(workflow.contains(".AppImage"));
    assert!(workflow.contains(".tar.gz"));
    assert!(workflow.contains(".zip"));
    assert!(workflow.contains(".deb"));
    assert!(workflow.contains(".rpm"));
    assert!(workflow.contains(".flatpak"));
    assert!(workflow.contains("--custom-apprun packaging/Voice-AI"));
    assert!(cmake.contains("AUTOMATRON_VERSION"));
    assert!(cmake.contains("VERSION"));
}
