use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct EndpointOptions {
    pub explicit: Option<PathBuf>,
    pub env: Option<PathBuf>,
    pub runtime_dir: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpawnSpec {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
}

pub fn candidates(options: &EndpointOptions) -> Vec<PathBuf> {
    if let Some(explicit) = &options.explicit {
        return vec![explicit.clone()];
    }
    let mut paths = Vec::new();
    if let Some(env) = &options.env {
        paths.push(env.clone());
    }
    if let Some(runtime) = &options.runtime_dir {
        paths.push(runtime.join("automatron").join("ui.sock"));
    }
    paths.push(PathBuf::from("/tmp/automatron-harness.sock"));

    let mut seen = HashSet::new();
    paths.retain(|path| seen.insert(path.clone()));
    paths
}

pub fn resolve(options: &EndpointOptions, probe: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    candidates(options).into_iter().find(|path| probe(path))
}

pub fn data_dir(xdg_data_home: Option<PathBuf>, home: Option<PathBuf>) -> PathBuf {
    if let Some(data_home) = xdg_data_home {
        return data_home.join("automatron");
    }
    if let Some(home) = home {
        return home.join(".local").join("share").join("automatron");
    }
    PathBuf::from(".automatron")
}

pub fn seed(dir: &Path, packaged_config: &[u8]) -> io::Result<()> {
    fs::create_dir_all(dir.join("audit"))?;
    fs::create_dir_all(dir.join("memory"))?;
    fs::create_dir_all(dir.join("config"))?;
    let config = dir.join("config").join("permissions.json");
    if !config.exists() {
        fs::write(config, packaged_config)?;
    }
    Ok(())
}

pub fn spawn_spec(exe: &Path, socket: &Path, data_dir: &Path) -> SpawnSpec {
    SpawnSpec {
        program: exe.with_file_name("automatron-harness"),
        args: vec![
            "--pipe-name".to_string(),
            socket.to_string_lossy().to_string(),
        ],
        cwd: data_dir.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> EndpointOptions {
        EndpointOptions {
            explicit: None,
            env: Some(PathBuf::from("/env/harness.sock")),
            runtime_dir: Some(PathBuf::from("/run/user/1000")),
        }
    }

    #[test]
    fn test_ac5_endpoint_order_is_explicit_env_runtime_tmp() {
        let paths = candidates(&options());
        assert_eq!(
            paths,
            vec![
                PathBuf::from("/env/harness.sock"),
                PathBuf::from("/run/user/1000/automatron/ui.sock"),
                PathBuf::from("/tmp/automatron-harness.sock"),
            ]
        );
    }

    #[test]
    fn test_ac5_explicit_socket_has_no_fallback() {
        let explicit = EndpointOptions {
            explicit: Some(PathBuf::from("/custom/ui.sock")),
            ..options()
        };
        assert_eq!(
            candidates(&explicit),
            vec![PathBuf::from("/custom/ui.sock")]
        );
        assert_eq!(
            resolve(&explicit, |path| path != Path::new("/custom/ui.sock")),
            None
        );
    }

    #[test]
    fn test_ac5_resolve_picks_the_first_live_candidate() {
        let env_path = PathBuf::from("/env/harness.sock");
        let resolved = resolve(&options(), |path| path == env_path);
        assert_eq!(resolved, Some(env_path));
    }

    #[test]
    fn test_ac5_data_dir_prefers_xdg_then_home() {
        assert_eq!(
            data_dir(Some(PathBuf::from("/data")), Some(PathBuf::from("/home/u"))),
            PathBuf::from("/data/automatron")
        );
        assert_eq!(
            data_dir(None, Some(PathBuf::from("/home/u"))),
            PathBuf::from("/home/u/.local/share/automatron")
        );
    }

    #[test]
    fn test_ac6_seed_creates_layout_and_does_not_overwrite() {
        let root = std::env::temp_dir().join(format!("automatron-seed-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        seed(&root, b"first").expect("seed");
        assert!(root.join("audit").is_dir());
        assert!(root.join("memory").is_dir());
        assert_eq!(
            fs::read(root.join("config/permissions.json")).expect("read"),
            b"first"
        );
        seed(&root, b"second").expect("seed again");
        assert_eq!(
            fs::read(root.join("config/permissions.json")).expect("read"),
            b"first"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_ac6_spawn_spec_uses_sibling_harness_and_socket() {
        let spec = spawn_spec(
            Path::new("/opt/automatron/automatron-ui"),
            Path::new("/run/user/1000/automatron/ui.sock"),
            Path::new("/home/u/.local/share/automatron"),
        );
        assert_eq!(
            spec.program,
            Path::new("/opt/automatron/automatron-harness")
        );
        assert_eq!(
            spec.args,
            vec![
                "--pipe-name".to_string(),
                "/run/user/1000/automatron/ui.sock".to_string()
            ]
        );
        assert_eq!(spec.cwd, Path::new("/home/u/.local/share/automatron"));
    }
}
