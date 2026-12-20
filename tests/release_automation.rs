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
    std::env::temp_dir().join(format!("automatron-release-{}-{nanos}", std::process::id()))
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
fn test_ac14_release_waits_for_every_ci_workflow() {
    let root = repo_root();
    let release = fs::read_to_string(root.join(".github/workflows/release.yml"))
        .expect("read release workflow");
    let rust_ci =
        fs::read_to_string(root.join(".github/workflows/rust.yml")).expect("read rust workflow");
    let ui_ci = fs::read_to_string(root.join(".github/workflows/desktop-ui.yml"))
        .expect("read desktop ui workflow");

    assert!(
        rust_ci.contains("  workflow_call:"),
        "Rust CI must be callable as a reusable workflow"
    );
    assert!(
        ui_ci.contains("  workflow_call:"),
        "Desktop UI CI must be callable as a reusable workflow"
    );

    let rust_job = workflow_job(&release, "rust-ci");
    let ui_job = workflow_job(&release, "desktop-ui-ci");
    assert!(
        rust_job.contains("uses: ./.github/workflows/rust.yml"),
        "release must call the Rust CI workflow: {rust_job}"
    );
    assert!(
        ui_job.contains("uses: ./.github/workflows/desktop-ui.yml"),
        "release must call the Desktop UI CI workflow: {ui_job}"
    );

    let needs = job_needs(workflow_job(&release, "release"));
    assert!(
        needs.iter().any(|need| need == "rust-ci"),
        "release job must depend on the Rust CI: {needs:?}"
    );
    assert!(
        needs.iter().any(|need| need == "desktop-ui-ci"),
        "release job must depend on the Desktop UI CI: {needs:?}"
    );

    let rust_group = yaml_value(&rust_ci, "group:");
    let ui_group = yaml_value(&ui_ci, "group:");
    assert_ne!(
        rust_group, ui_group,
        "called workflows must not share a concurrency group"
    );
    for (name, group) in [("rust", rust_group), ("desktop-ui", ui_group)] {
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
fn test_ac14_tauri_bundles_carry_the_ui_and_its_sibling_binaries() {
    let config = fs::read_to_string(repo_root().join("crates/desktop-ui/tauri.conf.json"))
        .expect("read tauri config");

    assert!(config.contains("\"mainBinaryName\": \"automatron-ui\""));
    assert!(config.contains("\"targets\": [\"deb\", \"rpm\", \"appimage\"]"));
    assert_eq!(
        config
            .matches("\"/usr/bin/automatron-harness\": \"../../target/release/automatron-harness\"")
            .count(),
        3,
        "deb, rpm, and appimage must each install the harness beside the UI"
    );
    assert_eq!(
        config
            .matches("\"/usr/bin/automatron-mcp\": \"../../target/release/automatron-mcp\"")
            .count(),
        3,
        "deb, rpm, and appimage must each install the MCP server"
    );
    assert_eq!(
        config
            .matches("\"/usr/share/automatron/config/permissions.json\"")
            .count(),
        3,
        "every bundle must carry the permission baseline"
    );
    assert!(config.contains("libwebkit2gtk-4.1-0"));
    assert!(config.contains("libayatana-appindicator3-1"));
}

#[test]
fn test_ac14_release_workflow_is_driven_by_the_release_metadata() {
    let root = repo_root();
    let workflow = fs::read_to_string(root.join(".github/workflows/release.yml"))
        .expect("read release workflow");
    let ui_ci = fs::read_to_string(root.join(".github/workflows/desktop-ui.yml"))
        .expect("read desktop ui workflow");
    let lower = workflow.to_lowercase();

    assert!(workflow.contains("paths: [\"release.toml\"]"));
    assert!(workflow.contains("scripts/release-metadata.sh"));
    assert!(workflow.contains("scripts/sync-version.sh"));
    assert!(workflow.contains("steps.version.outputs.name"));
    assert!(workflow.contains("crates/desktop-ui"));
    assert!(workflow.contains("cargo tauri build --bundles deb,rpm,appimage"));
    assert!(workflow.contains(".AppImage"));
    assert!(workflow.contains(".tar.gz"));
    assert!(workflow.contains(".zip"));
    assert!(workflow.contains(".deb"));
    assert!(workflow.contains(".rpm"));
    assert!(!lower.contains(concat!("flat", "pak")));
    assert!(!lower.contains("qt6"));
    assert!(!lower.contains("voice-ai"));

    let lower_ui = ui_ci.to_lowercase();
    assert!(lower_ui.contains("libwebkit2gtk-4.1-dev"));
    assert!(lower_ui.contains("libayatana-appindicator3-dev"));
    assert!(lower_ui.contains("node-version: \"26\""));
    assert!(lower_ui.contains("node --test web/render.test.mjs"));
    assert!(lower_ui.contains("-d warnings"));
    assert!(lower_ui.contains("scripts/check-tree.sh"));
}

#[test]
fn test_ac13_the_retired_desktop_tree_is_gone() {
    let root = repo_root();

    for path in [
        "ui",
        "CMakeLists.txt",
        "cmake",
        "packaging",
        ".github/workflows/cmake-single-platform.yml",
    ] {
        assert!(
            !root.join(path).exists(),
            "retired desktop path still present: {path}"
        );
    }
}

#[test]
fn test_ac15_docs_describe_the_new_ui() {
    let root = repo_root();
    let ui = fs::read_to_string(root.join("docs/features/desktop-ui.md")).expect("read docs/features/desktop-ui.md");
    for term in [
        "crates/desktop-ui",
        "Idle",
        "Working",
        "Stopped",
        "Harness offline",
        "$XDG_RUNTIME_DIR/automatron/ui.sock",
        "/tmp/automatron-harness.sock",
        "--no-spawn",
        "tray",
        "scripts/test.sh",
    ] {
        assert!(ui.contains(term), "docs/features/desktop-ui.md must describe {term}");
    }

    let readme = fs::read_to_string(root.join("README.md")).expect("read README");
    assert!(readme.contains("assets/logo.png"));
    assert!(readme.contains("automatron-ui"));
    assert!(readme.contains("docs/features/desktop-ui.md"));

    for doc in [
        "docs/architecture/technology-stack.md",
        "docs/status.md",
        "docs/operations/release.md",
        "docs/agent-docs/reference/code-map.md",
        "docs/development/testing.md",
        "docs/api/protocol.md",
    ] {
        let text = fs::read_to_string(root.join(doc)).expect("read doc");
        let lower = text.to_lowercase();
        assert!(
            lower.contains("automatron-ui") || lower.contains("desktop ui"),
            "{doc} must describe the desktop UI"
        );
    }

    let index =
        fs::read_to_string(root.join("docs/adr/README.md")).expect("read decision index");
    for number in ["0038", "0039", "0040"] {
        assert!(index.contains(number), "decision index must list {number}");
        let prefix = format!("{number}-");
        let found = fs::read_dir(root.join("docs/adr"))
            .expect("read decisions")
            .filter_map(Result::ok)
            .any(|entry| entry.file_name().to_string_lossy().starts_with(&prefix));
        assert!(found, "decision record {number} must exist");
    }
}
