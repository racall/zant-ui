//! The `cargo:` lines of the app's build script: what reruns it, and the
//! build's warnings.

use std::path::Path;

use crate::BuildReport;

/// The Cargo directives the build script must emit for `report`: the rerun set
/// (the project directories so added/removed files are seen, then every file
/// the compiler read) and the fallback warnings.
pub fn cargo_directives(report: &BuildReport, app_root: &Path) -> Vec<String> {
    let mut out = vec!["cargo:rerun-if-changed=native/build.rs".to_owned()];
    for directory in ["src", "native", "assets", "locales"] {
        let path = app_root.join(directory);
        if path.exists() {
            out.push(format!("cargo:rerun-if-changed={}", path.display()));
        }
    }
    for path in report.config_path.iter().chain(report.theme_path.iter()) {
        out.push(format!("cargo:rerun-if-changed={}", path.display()));
    }
    let mut seen = std::collections::HashSet::new();
    for path in report
        .sources
        .iter()
        .chain(report.assets.iter())
        .chain(report.icons.iter().map(|icon| &icon.path))
        .chain(report.locales.iter())
    {
        if seen.insert(path.to_string_lossy().into_owned()) {
            out.push(format!("cargo:rerun-if-changed={}", path.display()));
        }
    }
    for warning in &report.warnings {
        out.push(format!("cargo:warning=zant-build: {warning}"));
    }
    if report.config.is_none() {
        out.push(format!(
            "cargo:warning=zant-build: {} has no app.config.json; the app uses the defaults",
            app_root.display()
        ));
    }
    if report.icons.is_empty() {
        out.push(format!(
            "cargo:warning=zant-build: {} has no assets/icons/*.png; the app has no icons",
            app_root.display()
        ));
    }
    out
}

/// [`cargo_directives`] on stdout, for the build script.
pub(crate) fn print_cargo_directives(report: &BuildReport, app_root: &Path) {
    for directive in cargo_directives(report, app_root) {
        println!("{directive}");
    }
}
