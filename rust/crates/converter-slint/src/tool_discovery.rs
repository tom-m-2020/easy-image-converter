use std::env;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

pub const MAGICK_BUNDLED_PATH: &str = "tools/imagemagick/magick.exe";
pub const AVIFENC_BUNDLED_PATH: &str = "tools/libavif/avifenc.exe";

pub fn resolve(
    application_directory: &Path,
    bundled_relative_path: &str,
    saved_path: &str,
    executable_name: &str,
) -> Option<PathBuf> {
    let bundled = application_directory.join(bundled_relative_path);
    if bundled.is_file() {
        return Some(bundled);
    }

    let saved = saved_path.trim();
    if !saved.is_empty() {
        let saved = PathBuf::from(saved);
        if saved.components().count() > 1 && saved.is_file() {
            return Some(saved);
        }
    }

    find_on_path(executable_name, env::var_os("PATH").as_deref())
}

fn find_on_path(executable_name: &str, path_value: Option<&OsStr>) -> Option<PathBuf> {
    let path_value = path_value?;
    env::split_paths(path_value)
        .map(|directory| directory.join(executable_name))
        .find(|candidate| candidate.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temporary_directory(name: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        env::temp_dir().join(format!("easy-image-converter-{name}-{unique}"))
    }

    #[test]
    fn bundled_tool_takes_priority_over_saved_path() {
        let root = temporary_directory("bundled-tool");
        let bundled = root.join(MAGICK_BUNDLED_PATH);
        fs::create_dir_all(bundled.parent().unwrap()).unwrap();
        fs::write(&bundled, b"bundled").unwrap();

        assert_eq!(
            resolve(&root, MAGICK_BUNDLED_PATH, "missing.exe", "missing.exe"),
            Some(bundled)
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn saved_absolute_path_is_used_when_no_bundle_exists() {
        let root = temporary_directory("saved-tool");
        fs::create_dir_all(&root).unwrap();
        let saved = root.join("magick.exe");
        fs::write(&saved, b"saved").unwrap();

        assert_eq!(
            resolve(
                Path::new("missing-application-directory"),
                MAGICK_BUNDLED_PATH,
                &saved.to_string_lossy(),
                "missing.exe",
            ),
            Some(saved)
        );
        fs::remove_dir_all(root).unwrap();
    }
}
