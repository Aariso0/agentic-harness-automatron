use crate::endpoint::SpawnSpec;
use std::fs;
use std::io;
use std::path::Path;
use std::process::{Child, Command, Stdio};

pub fn spawn(spec: &SpawnSpec) -> io::Result<Child> {
    prepare(spec)?;
    Command::new(&spec.program)
        .args(&spec.args)
        .current_dir(&spec.cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}

fn prepare(spec: &SpawnSpec) -> io::Result<()> {
    fs::create_dir_all(&spec.cwd)?;
    if let Some(socket) = spec.args.get(1) {
        let path = Path::new(socket);
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() && !parent.exists() {
                fs::create_dir_all(parent)?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    fs::set_permissions(parent, fs::Permissions::from_mode(0o700))?;
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::endpoint::spawn_spec;
    use std::os::unix::fs::PermissionsExt;
    use std::thread;
    use std::time::{Duration, Instant};

    fn root(name: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!(
            "automatron-{name}-{}-{:?}",
            std::process::id(),
            thread::current().id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("root");
        root
    }

    #[test]
    fn test_ac6_spawns_the_harness_in_the_seeded_data_dir() {
        let root = root("spawn");
        let script = root.join("automatron-harness");
        fs::write(
            &script,
            "#!/bin/sh\nprintf '%s' \"$PWD\" > \"$0.cwd\"\nprintf '%s' \"$*\" > \"$0.args\"\nsleep 1\n",
        )
        .expect("script");
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("mode");

        let data = root.join("data").join("automatron");
        let socket = root.join("run").join("automatron").join("ui.sock");
        crate::endpoint::seed(&data, b"{\"allowed_paths\":[]}").expect("seed");
        let spec = spawn_spec(&root.join("automatron-ui"), &socket, &data);
        let mut child = spawn(&spec).expect("spawn");

        let cwd_file = root.join("automatron-harness.cwd");
        let args_file = root.join("automatron-harness.args");
        let deadline = Instant::now() + Duration::from_secs(3);
        while !cwd_file.exists() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }

        assert_eq!(
            fs::read_to_string(&cwd_file).expect("cwd"),
            data.to_string_lossy()
        );
        assert_eq!(
            fs::read_to_string(&args_file).expect("args"),
            format!("--pipe-name {}", socket.to_string_lossy())
        );
        assert!(data.join("audit").is_dir());
        assert!(data.join("memory").is_dir());
        assert_eq!(
            fs::read_to_string(data.join("config").join("permissions.json")).expect("config"),
            "{\"allowed_paths\":[]}"
        );
        assert_eq!(
            socket
                .parent()
                .expect("parent")
                .metadata()
                .expect("metadata")
                .permissions()
                .mode()
                & 0o777,
            0o700
        );

        let _ = child.kill();
        let _ = child.wait();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_ac6_missing_sibling_binary_is_an_error() {
        let root = root("missing");
        let spec = spawn_spec(
            &root.join("automatron-ui"),
            &root.join("ui.sock"),
            &root.join("data"),
        );
        assert!(spawn(&spec).is_err());
        let _ = fs::remove_dir_all(&root);
    }
}
