use std::path::{Path, PathBuf};

/// Resolved locations of the app's data files for one data root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataPaths {
    pub root: PathBuf,
    pub video_dir: PathBuf,
    pub tags_dir: PathBuf,
    pub settings_file: PathBuf,
}

impl DataPaths {
    pub fn from_root(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            video_dir: root.join("Al-Quran"),
            tags_dir: root.join("tags"),
            settings_file: root.join("settings.json"),
            root,
        }
    }
}

/// Read the value following `--data` from the CLI arguments, if present.
pub fn parse_data_arg(args: &[String]) -> Option<PathBuf> {
    let index = args.iter().position(|arg| arg == "--data")?;
    args.get(index + 1).map(PathBuf::from)
}

/// Pick the first candidate data root that contains an `Al-Quran` directory.
///
/// Candidates are tried in order: `cli`, `env`, `exe_dir`, `exe_dir/..`,
/// `exe_dir/../..`, then `manifest_dir`.
pub fn resolve(
    cli: Option<&Path>,
    env: Option<&Path>,
    exe_dir: &Path,
    manifest_dir: Option<&Path>,
) -> Option<DataPaths> {
    let parent = exe_dir.parent();
    let grandparent = parent.and_then(Path::parent);
    let candidates = [cli, env, Some(exe_dir), parent, grandparent, manifest_dir];
    candidates
        .into_iter()
        .flatten()
        .find(|candidate| candidate.join("Al-Quran").is_dir())
        .map(DataPaths::from_root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn root_with_al_quran(base: &Path, name: &str) -> PathBuf {
        let dir = base.join(name);
        fs::create_dir_all(dir.join("Al-Quran")).unwrap();
        dir
    }

    #[test]
    fn cli_wins_over_everything() {
        let tmp = tempdir().unwrap();
        let cli = root_with_al_quran(tmp.path(), "cli");
        let env = root_with_al_quran(tmp.path(), "env");
        let exe = root_with_al_quran(tmp.path(), "exe");
        let manifest = root_with_al_quran(tmp.path(), "manifest");

        let paths = resolve(Some(&cli), Some(&env), &exe, Some(&manifest)).unwrap();

        assert_eq!(paths.root, cli);
    }

    #[test]
    fn env_used_when_no_cli() {
        let tmp = tempdir().unwrap();
        let env = root_with_al_quran(tmp.path(), "env");
        let exe = root_with_al_quran(tmp.path(), "exe");
        let manifest = root_with_al_quran(tmp.path(), "manifest");

        let paths = resolve(None, Some(&env), &exe, Some(&manifest)).unwrap();

        assert_eq!(paths.root, env);
    }

    #[test]
    fn exe_dir_with_al_quran_found() {
        let tmp = tempdir().unwrap();
        let exe = root_with_al_quran(tmp.path(), "app");

        let paths = resolve(None, None, &exe, None).unwrap();

        assert_eq!(paths.root, exe);
    }

    #[test]
    fn exe_parent_dir_found() {
        let tmp = tempdir().unwrap();
        let root = tmp.path().to_path_buf();
        fs::create_dir_all(root.join("Al-Quran")).unwrap();
        let exe = root.join("dist");
        fs::create_dir_all(&exe).unwrap();

        let paths = resolve(None, None, &exe, None).unwrap();

        assert_eq!(paths.root, root);
    }

    #[test]
    fn exe_grandparent_dir_found() {
        let tmp = tempdir().unwrap();
        let root = tmp.path().to_path_buf();
        fs::create_dir_all(root.join("Al-Quran")).unwrap();
        let exe = root.join("target").join("debug");
        fs::create_dir_all(&exe).unwrap();

        let paths = resolve(None, None, &exe, None).unwrap();

        assert_eq!(paths.root, root);
    }

    #[test]
    fn manifest_dir_found() {
        let tmp = tempdir().unwrap();
        let manifest = root_with_al_quran(tmp.path(), "manifest");
        let exe = tmp.path().join("somewhere").join("bin");
        fs::create_dir_all(&exe).unwrap();

        let paths = resolve(None, None, &exe, Some(&manifest)).unwrap();

        assert_eq!(paths.root, manifest);
    }

    #[test]
    fn none_when_nothing_exists() {
        let tmp = tempdir().unwrap();
        let exe = tmp.path().join("a").join("b");
        fs::create_dir_all(&exe).unwrap();
        let manifest = tmp.path().join("m");
        fs::create_dir_all(&manifest).unwrap();

        assert_eq!(resolve(None, None, &exe, Some(&manifest)), None);
    }

    #[test]
    fn candidate_without_al_quran_rejected() {
        let tmp = tempdir().unwrap();
        let cli = tmp.path().join("not-a-data-root");
        fs::create_dir_all(&cli).unwrap();
        let exe = tmp.path().join("exe").join("bin");
        fs::create_dir_all(&exe).unwrap();

        assert_eq!(resolve(Some(&cli), None, &exe, None), None);
    }

    #[test]
    fn parse_data_arg_reads_value() {
        let args = vec!["--data".to_string(), r"D:\x".to_string()];
        assert_eq!(parse_data_arg(&args), Some(PathBuf::from(r"D:\x")));

        let args = vec!["x".to_string()];
        assert_eq!(parse_data_arg(&args), None);

        let args = vec!["--data".to_string()];
        assert_eq!(parse_data_arg(&args), None);
    }

    #[test]
    fn from_root_builds_children() {
        let root = PathBuf::from(r"D:\data");
        let paths = DataPaths::from_root(&root);

        assert_eq!(paths.root, root);
        assert_eq!(paths.video_dir, root.join("Al-Quran"));
        assert_eq!(paths.tags_dir, root.join("tags"));
        assert_eq!(paths.settings_file, root.join("settings.json"));
    }
}
