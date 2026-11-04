//! Resolve GUI/launchd Node commands without sourcing shell profiles or changing PATH.
use std::ffi::OsStr;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub(super) fn resolve_command(command: Vec<String>) -> Result<Vec<String>, String> {
    let Some(prefix) = default_node_prefix(&command) else {
        return Ok(command);
    };
    let candidates = node_candidates(
        std::env::var_os("PATH").as_deref(),
        dirs::home_dir().as_deref(),
        std::env::var_os("FNM_DIR").as_deref().map(Path::new),
        std::env::var_os("VOLTA_HOME").as_deref().map(Path::new),
    );
    let node = first_executable(candidates).ok_or_else(|| {
        "未检测到可用的 Node.js，请安装后重新检测，或填写 Node.js 的绝对路径".to_string()
    })?;
    let mut resolved = vec![node.to_string_lossy().into_owned()];
    resolved.extend(command.into_iter().skip(prefix));
    Ok(resolved)
}

pub(super) fn default_node_prefix(command: &[String]) -> Option<usize> {
    match command.first().map(String::as_str) {
        Some("node" | "nodejs") => Some(1),
        Some("/usr/bin/env" | "env")
            if command
                .get(1)
                .is_some_and(|node| matches!(node.as_str(), "node" | "nodejs")) =>
        {
            Some(2)
        }
        _ => None,
    }
}

fn node_candidates(
    search_path: Option<&OsStr>,
    home: Option<&Path>,
    fnm_dir: Option<&Path>,
    volta_home: Option<&Path>,
) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = search_path
        .map(|value| {
            std::env::split_paths(value)
                .map(|dir| dir.join("node"))
                .collect()
        })
        .unwrap_or_default();
    if let Some(dir) = fnm_dir {
        paths.push(dir.join("aliases/default/bin/node"));
    }
    if let Some(dir) = volta_home {
        paths.push(dir.join("bin/node"));
    }
    paths.extend([
        PathBuf::from("/opt/homebrew/bin/node"),
        PathBuf::from("/usr/local/bin/node"),
        PathBuf::from("/opt/local/bin/node"),
    ]);
    if let Some(home) = home {
        for directory in [
            ".local/share/fnm",
            "Library/Application Support/fnm",
            ".fnm",
        ] {
            paths.push(home.join(directory).join("aliases/default/bin/node"));
        }
        paths.push(home.join(".volta/bin/node"));
    }
    let mut unique = Vec::new();
    for path in paths {
        // Never search a task's working directory through an empty/relative PATH entry.
        if path.is_absolute() && !unique.contains(&path) {
            unique.push(path);
        }
    }
    unique
}

fn first_executable(candidates: Vec<PathBuf>) -> Option<PathBuf> {
    candidates.into_iter().find_map(|path| {
        let metadata = std::fs::metadata(&path).ok()?;
        if !metadata.is_file() || metadata.permissions().mode() & 0o111 == 0 {
            return None;
        }
        // fnm's PATH may point into a temporary multishell directory. Pin the
        // installed binary so a saved LaunchAgent survives that shell's exit.
        let resolved = std::fs::canonicalize(&path).ok()?;
        // Multiplexing shims can select their tool by argv[0]; keep the node name.
        Some(if resolved.file_name() == path.file_name() {
            resolved
        } else {
            path
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidates_cover_gui_installations_without_searching_other_versions() {
        let home = Path::new("/Users/test user");
        let candidates = node_candidates(
            Some(OsStr::new("relative::/custom/bin:/custom/bin")),
            Some(home),
            Some(Path::new("/custom/fnm")),
            Some(Path::new("/custom/volta")),
        );
        assert_eq!(candidates[0], Path::new("/custom/bin/node"));
        assert_eq!(
            candidates[1],
            Path::new("/custom/fnm/aliases/default/bin/node")
        );
        assert_eq!(candidates[2], Path::new("/custom/volta/bin/node"));
        assert!(candidates.contains(&PathBuf::from("/opt/homebrew/bin/node")));
        assert!(candidates.contains(&PathBuf::from("/usr/local/bin/node")));
        for directory in [
            ".local/share/fnm",
            "Library/Application Support/fnm",
            ".fnm",
        ] {
            assert!(candidates.contains(&home.join(directory).join("aliases/default/bin/node")));
        }
        assert!(candidates.iter().all(|path| path.is_absolute()));
        assert_eq!(
            candidates
                .iter()
                .filter(|path| **path == Path::new("/custom/bin/node"))
                .count(),
            1
        );
    }

    #[test]
    fn explicit_interpreters_and_env_options_are_preserved() {
        for parts in [
            vec!["/custom/node", "--no-warnings"],
            vec!["/bin/sh", "-e"],
            vec!["/usr/bin/env", "-S", "node --no-warnings"],
        ] {
            let command = parts.into_iter().map(str::to_string).collect::<Vec<_>>();
            assert_eq!(resolve_command(command.clone()).unwrap(), command);
        }
        assert_eq!(
            default_node_prefix(&["node".into(), "--no-warnings".into()]),
            Some(1)
        );
        assert_eq!(
            default_node_prefix(&["/usr/bin/env".into(), "node".into(), "--no-warnings".into()]),
            Some(2)
        );
    }

    #[test]
    fn skips_missing_nonexecutable_and_directory_candidates() {
        let root =
            std::env::temp_dir().join(format!("tick-node-candidates-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("node");
        std::fs::write(&file, "fixture").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert!(first_executable(vec![root.join("missing"), root.clone(), file.clone()]).is_none());
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o700)).unwrap();
        let alias_dir = root.join("alias");
        std::fs::create_dir(&alias_dir).unwrap();
        let alias = alias_dir.join("node");
        std::os::unix::fs::symlink(&file, &alias).unwrap();
        assert_eq!(
            first_executable(vec![alias]),
            Some(file.canonicalize().unwrap())
        );
        let shim = root.join("tool-shim");
        std::fs::rename(&file, &shim).unwrap();
        std::os::unix::fs::symlink(&shim, &file).unwrap();
        assert_eq!(first_executable(vec![file.clone()]), Some(file));
        std::fs::remove_dir_all(root).unwrap();
    }
}
