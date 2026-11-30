//! `theme.json` and the build: see [`track`].

use std::path::Path;

/// A `theme.json` created after the last build is not in Cargo's rerun set
/// yet (Cargo cannot watch for a file that does not exist without rerunning
/// every time): when it is newer than the app's `app.config.json` (else
/// `src/App.tsx`), that file's modified time is moved to now (content kept)
/// so the build script runs again and picks the theme up.
pub fn track(root: &Path) {
    let modified = |path: &Path| {
        std::fs::metadata(path)
            .and_then(|meta| meta.modified())
            .ok()
    };
    let Some(theme) = modified(&root.join("theme.json")) else {
        return;
    };
    let tracked = [root.join("app.config.json"), root.join("src/App.tsx")]
        .into_iter()
        .find(|path| path.is_file());
    let Some(tracked) = tracked else {
        return;
    };
    if modified(&tracked).is_some_and(|time| time >= theme) {
        return;
    }
    if let Ok(file) = std::fs::File::options().append(true).open(&tracked) {
        let _ = file.set_modified(std::time::SystemTime::now());
    }
}

#[cfg(test)]
mod tests {
    use super::track;

    #[test]
    fn a_new_theme_makes_the_config_newer() {
        let root = std::env::temp_dir().join(format!("zant-theme-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let config = root.join("app.config.json");
        std::fs::write(&config, "{}").unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
        std::fs::File::options()
            .append(true)
            .open(&config)
            .unwrap()
            .set_modified(old)
            .unwrap();
        // no theme.json: untouched
        track(&root);
        assert_eq!(std::fs::metadata(&config).unwrap().modified().unwrap(), old);
        std::fs::write(root.join("theme.json"), "{}").unwrap();
        track(&root);
        let theme = std::fs::metadata(root.join("theme.json"))
            .unwrap()
            .modified()
            .unwrap();
        assert!(std::fs::metadata(&config).unwrap().modified().unwrap() >= theme);
        assert_eq!(std::fs::read_to_string(&config).unwrap(), "{}");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
