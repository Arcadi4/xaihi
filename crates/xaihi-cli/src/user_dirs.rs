use std::path::{Path, PathBuf};

pub(crate) fn cache_dir() -> Option<PathBuf> {
    base_dir("XDG_CACHE_HOME", native_cache_home(), ".cache")
        .map(|path| path.join("xaihi").join("ake"))
}

pub(crate) fn owned_file() -> Option<PathBuf> {
    base_dir("XDG_CONFIG_HOME", native_config_home(), ".config")
        .map(|path| path.join("xaihi").join("owned.txt"))
}

fn base_dir(xdg_name: &str, native: Option<PathBuf>, home_suffix: &str) -> Option<PathBuf> {
    resolve_base(
        std::env::var_os(xdg_name).map(PathBuf::from),
        native,
        home_dir(),
        home_suffix,
    )
}

fn resolve_base(
    xdg: Option<PathBuf>,
    native: Option<PathBuf>,
    home: Option<PathBuf>,
    home_suffix: &str,
) -> Option<PathBuf> {
    xdg.filter(|path| path.is_absolute())
        .or_else(|| native.filter(|path| path.is_absolute()))
        .or_else(|| {
            home.filter(|path| path.is_absolute())
                .map(|path| path.join(home_suffix))
        })
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        })
}

#[cfg(windows)]
fn native_cache_home() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
}

#[cfg(not(windows))]
fn native_cache_home() -> Option<PathBuf> {
    None
}

#[cfg(windows)]
fn native_config_home() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from)
}

#[cfg(not(windows))]
fn native_config_home() -> Option<PathBuf> {
    None
}

pub(crate) fn legacy_cache() -> PathBuf {
    Path::new(".xaihi").join("ake")
}

pub(crate) fn legacy_owned_file() -> PathBuf {
    Path::new(".xaihi").join("owned.txt")
}

#[cfg(test)]
mod tests {
    use super::resolve_base;
    use std::path::PathBuf;

    #[test]
    fn absolute_xdg_home_takes_precedence() {
        let path = resolve_base(
            Some(PathBuf::from("/xdg")),
            Some(PathBuf::from("/native")),
            Some(PathBuf::from("/home/test")),
            ".config",
        );
        assert_eq!(path, Some(PathBuf::from("/xdg")));
    }

    #[test]
    fn relative_xdg_home_is_ignored() {
        let path = resolve_base(
            Some(PathBuf::from("relative")),
            Some(PathBuf::from("/native")),
            Some(PathBuf::from("/home/test")),
            ".config",
        );
        assert_eq!(path, Some(PathBuf::from("/native")));
    }

    #[test]
    fn home_is_used_when_no_override_exists() {
        let path = resolve_base(None, None, Some(PathBuf::from("/home/test")), ".config");
        assert_eq!(path, Some(PathBuf::from("/home/test/.config")));
    }

    #[test]
    fn absent_home_keeps_directory_unset() {
        assert_eq!(
            resolve_base(None, None, Some(PathBuf::from("relative")), ".config"),
            None
        );
    }
}
