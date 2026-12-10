use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn release_value_from(path: &Path, key: &str) -> String {
    let raw = fs::read_to_string(path).expect("read release.toml");
    let mut in_release = false;

    for line in raw.lines() {
        let line = line.trim();
        if line == "[release]" {
            in_release = true;
            continue;
        }
        if line.starts_with('[') {
            in_release = false;
            continue;
        }
        if !in_release {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        if name.trim() == key {
            return value.trim().trim_matches('"').to_string();
        }
    }

    panic!("release.toml is missing [release] {key}");
}

fn release_value(key: &str) -> String {
    release_value_from(&repo_root().join("release.toml"), key)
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
fn release_metadata_is_a_three_part_version() {
    let name = release_value("name");
    let version = release_value("version");
    let core = version
        .split_once(['-', '+'])
        .map(|(core, _)| core)
        .unwrap_or(version.as_str());
    let parts: Vec<&str> = core.split('.').collect();

    assert!(!name.trim().is_empty(), "release name is empty");
    assert_eq!(parts.len(), 3, "release version is not x.y.z: {version}");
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
    fs::copy(root.join("release.toml"), temp.join("release.toml")).expect("copy release.toml");
    for script in ["sync-version.sh", "release-metadata.sh"] {
        fs::copy(
            root.join("scripts").join(script),
            temp.join("scripts").join(script),
        )
        .expect("copy script");
    }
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

    let expected = release_value_from(&temp.join("release.toml"), "version");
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

fn workflow_job<'a>(workflow: &'a str, job_id: &str) -> &'a str {
    let marker = format!("\n  {job_id}:");
    let start = workflow
        .find(&marker)
        .unwrap_or_else(|| panic!("workflow has no `{job_id}` job"));
    let body = &workflow[start + 1..];
    let bytes = body.as_bytes();
    let mut offset = body.len();
    let mut cursor = 0;

    while let Some(position) = body[cursor..].find("\n  ") {
        let line_start = cursor + position;
        let after_indent = line_start + 3;
        if after_indent >= bytes.len() || bytes[after_indent] != b' ' {
            offset = line_start;
            break;
        }
        cursor = line_start + 1;
    }

    &body[..offset]
}

fn yaml_value<'a>(workflow: &'a str, key: &str) -> &'a str {
    workflow
        .lines()
        .find_map(|line| line.trim().strip_prefix(key).map(str::trim))
        .unwrap_or_else(|| panic!("workflow has no `{key}`"))
}

fn job_needs(job: &str) -> Vec<String> {
    let mut needs = Vec::new();
    let mut lines = job.lines();

    while let Some(line) = lines.next() {
        let Some(rest) = line.trim().strip_prefix("needs:") else {
            continue;
        };
        let rest = rest.trim();
        if let Some(items) = rest.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            needs.extend(items.split(',').map(|item| item.trim().to_string()));
        } else {
            for item in lines.by_ref() {
                let Some(item) = item.trim().strip_prefix("- ") else {
                    break;
                };
                needs.push(item.trim().to_string());
            }
        }
        break;
    }

    needs
}

#[test]
fn release_waits_for_every_ci_workflow() {
    let root = repo_root();
    let release = fs::read_to_string(root.join(".github/workflows/release.yml"))
        .expect("read release workflow");
    let rust_ci = fs::read_to_string(root.join(".github/workflows/rust.yml"))
        .expect("read rust workflow");
    let cmake_ci = fs::read_to_string(root.join(".github/workflows/cmake-single-platform.yml"))
        .expect("read cmake workflow");

    assert!(
        rust_ci.contains("  workflow_call:"),
        "Rust CI must be callable as a reusable workflow"
    );
    assert!(
        cmake_ci.contains("  workflow_call:"),
        "CMake CI must be callable as a reusable workflow"
    );

    let rust_job = workflow_job(&release, "rust-ci");
    let cmake_job = workflow_job(&release, "cmake-ci");
    assert!(
        rust_job.contains("uses: ./.github/workflows/rust.yml"),
        "release must call the Rust CI workflow: {rust_job}"
    );
    assert!(
        cmake_job.contains("uses: ./.github/workflows/cmake-single-platform.yml"),
        "release must call the CMake CI workflow: {cmake_job}"
    );

    let needs = job_needs(workflow_job(&release, "release"));
    assert!(
        needs.iter().any(|need| need == "rust-ci"),
        "release job must depend on the Rust CI: {needs:?}"
    );
    assert!(
        needs.iter().any(|need| need == "cmake-ci"),
        "release job must depend on the CMake CI: {needs:?}"
    );

    let rust_group = yaml_value(&rust_ci, "group:");
    let cmake_group = yaml_value(&cmake_ci, "group:");
    assert_ne!(
        rust_group, cmake_group,
        "called workflows must not share a concurrency group"
    );
    for (name, group) in [("rust", rust_group), ("cmake", cmake_group)] {
        assert!(
            group.contains("github.workflow"),
            "a called workflow sees the caller's name, so the group must include it to stay separate from the standalone CI run: {group}"
        );
        assert!(
            group.contains(&format!("-{name}-")),
            "each called workflow needs its own name inside the caller group: {group}"
        );
    }
}

#[test]
fn flatpak_exports_a_png_icon() {
    let manifest = fs::read_to_string(repo_root().join("packaging/flatpak.yaml"))
        .expect("read flatpak manifest");
    let workflow = fs::read_to_string(repo_root().join(".github/workflows/release.yml"))
        .expect("read release workflow");

    assert!(
        manifest.contains(
            "install -Dm644 io.github.Aariso0.Automatron.png ${FLATPAK_DEST}/share/icons/hicolor/256x256/apps/io.github.Aariso0.Automatron.png"
        ),
        "flatpak build-export validates every installed icon, so the Flatpak must install the PNG the AppDir renders"
    );
    assert!(
        !manifest.contains("${FLATPAK_DEST}/share/icons/hicolor/scalable/apps/io.github.Aariso0.Automatron.svg"),
        "an SVG under share/icons fails flatpak-validate-icon on a runner without the SVG loader"
    );
    assert!(
        workflow.contains("-o \"$APPDIR/io.github.Aariso0.Automatron.png\""),
        "the Flatpak copies the AppDir root PNG, so the AppDir stage must render it there"
    );
}

#[test]
fn flatpak_runs_the_apprun_under_the_copied_tree() {
    let manifest = fs::read_to_string(repo_root().join("packaging/flatpak.yaml"))
        .expect("read flatpak manifest");
    let command = yaml_value(&manifest, "command:");

    assert_eq!(
        command, "/app/automatron/AppRun",
        "flatpak resolves a relative command under /app/bin, but the AppDir is copied to /app/automatron"
    );
}

#[test]
fn flatpak_build_has_the_stripper_it_needs() {
    let workflow = fs::read_to_string(repo_root().join(".github/workflows/release.yml"))
        .expect("read release workflow");

    assert!(
        workflow
            .lines()
            .any(|line| line.trim().trim_end_matches('\\').trim() == "elfutils"),
        "flatpak-builder runs eu-strip on the staged binaries, so the release runner must install elfutils"
    );
}

#[test]
fn release_workflow_is_driven_by_the_release_metadata() {
    let root = repo_root();
    let workflow = fs::read_to_string(root.join(".github/workflows/release.yml"))
        .expect("read release workflow");
    let root_cmake = fs::read_to_string(root.join("CMakeLists.txt")).expect("read root cmake");
    let ui_cmake = fs::read_to_string(root.join("ui/CMakeLists.txt")).expect("read ui cmake");
    let cmake_module =
        fs::read_to_string(root.join("cmake/ReleaseMetadata.cmake")).expect("read cmake module");

    assert!(workflow.contains("paths: [\"release.toml\"]"));
    assert!(workflow.contains("scripts/release-metadata.sh"));
    assert!(workflow.contains("scripts/sync-version.sh"));
    assert!(workflow.contains("steps.version.outputs.name"));
    assert!(workflow.contains(".AppImage"));
    assert!(workflow.contains(".tar.gz"));
    assert!(workflow.contains(".zip"));
    assert!(workflow.contains(".deb"));
    assert!(workflow.contains(".rpm"));
    assert!(workflow.contains(".flatpak"));
    assert!(workflow.contains("--custom-apprun packaging/Voice-AI"));
    assert!(cmake_module.contains("release.toml"));
    assert!(cmake_module.contains("version"));
    assert!(root_cmake.contains("ReleaseMetadata"));
    assert!(ui_cmake.contains("ReleaseMetadata"));
}
