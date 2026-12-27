//! `theme.json` at the app root: the app's design tokens, kept apart from
//! `app.config.json` (identity, window, packaging).
//!
//! ```json
//! {
//!   "mode": "dark",
//!   "dark": { "colorPrimary": "#5ce1ff", "borderRadius": 4 },
//!   "light": { "colorPrimary": "#0a84ff" }
//! }
//! ```
//!
//! `mode` is `light` / `dark` (fixed) or `system` (default: follow the
//! system); `light` / `dark` override the selected Ant or Apple preset
//! by the names `useTheme()` has. The build turns it into a `zant_theme`
//! module the generated entry passes to `zant::tsx::app::Config`; a change
//! hot-reloads.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use zant_tsx::tags::Kind;

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTheme {
    mode: Option<String>,
    preset: Option<String>,
    light: Option<BTreeMap<String, serde_json::Value>>,
    dark: Option<BTreeMap<String, serde_json::Value>>,
    /// A note for people editing the file (ignored).
    #[serde(rename = "$comment")]
    _comment: Option<serde_json::Value>,
}

/// `theme.json`, checked: each override is a `Theme` field and its Rust value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThemeFile {
    /// Install the Apple pair before applying per-mode overrides.
    pub apple: bool,
    /// `Some(true)`: always dark; `Some(false)`: always light.
    pub dark: Option<bool>,
    pub light_tokens: Vec<(String, String)>,
    pub dark_tokens: Vec<(String, String)>,
}

/// Parses the text of a `theme.json`; the error says what is wrong.
pub fn parse(text: &str) -> Result<ThemeFile, String> {
    let raw: RawTheme = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let (apple, preset_mode) = match raw.preset.as_deref() {
        None | Some("ant") => (false, None),
        Some("apple") => (true, None),
        Some("antLight") => (false, Some(false)),
        Some("antDark") => (false, Some(true)),
        Some("appleLight") => (true, Some(false)),
        Some("appleDark") => (true, Some(true)),
        Some(other) => {
            return Err(format!(
                "unknown preset `{other}` (expected ant, apple, antLight, antDark, appleLight or appleDark)"
            ));
        }
    };
    let dark = match raw.mode.as_deref() {
        None => preset_mode,
        Some("system") => None,
        Some("dark") => Some(true),
        Some("light") => Some(false),
        Some(other) => {
            return Err(format!(
                "mode must be \"light\", \"dark\" or \"system\", not \"{other}\""
            ));
        }
    };
    Ok(ThemeFile {
        apple,
        dark,
        light_tokens: tokens(raw.light.as_ref())?,
        dark_tokens: tokens(raw.dark.as_ref())?,
    })
}

/// `{ "colorPrimary": "#5ce1ff", "borderRadius": 4 }` → `(field, value)`.
fn tokens(
    tokens: Option<&BTreeMap<String, serde_json::Value>>,
) -> Result<Vec<(String, String)>, String> {
    let Some(tokens) = tokens else {
        return Ok(Vec::new());
    };
    let props = zant_tsx::ui_tags::theme();
    let mut out = Vec::new();
    for (name, value) in tokens {
        let Some(prop) = props.iter().find(|prop| prop.name == name) else {
            return Err(format!(
                "unknown token `{name}` (use the names useTheme() has)"
            ));
        };
        let code = match prop.kind {
            Kind::Color => value
                .as_str()
                .and_then(css_color)
                .map(|argb| format!("0x{argb:08x}")),
            Kind::Integer => value
                .as_u64()
                .filter(|v| *v <= u64::from(u32::MAX))
                .map(|v| v.to_string()),
            _ => value
                .as_f64()
                .filter(|v| v.is_finite())
                .map(|v| float(v as f32)),
        };
        let Some(code) = code else {
            return Err(format!(
                "`{name}` must be {}",
                match prop.kind {
                    Kind::Color => "a \"#rgb\", \"#rrggbb\" or \"#rrggbbaa\" color",
                    Kind::Integer => "a whole number",
                    _ => "a number",
                }
            ));
        };
        out.push((prop.field.to_string(), code));
    }
    Ok(out)
}

/// A TSX-style color: `#rgb`, `#rrggbb` or `#rrggbbaa` (alpha last) → ARGB.
fn css_color(text: &str) -> Option<u32> {
    let hex = text.strip_prefix('#')?;
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        3 => {
            let (r, g, b) = ((value >> 8) & 0xf, (value >> 4) & 0xf, value & 0xf);
            Some(0xff00_0000 | ((r * 0x11) << 16) | ((g * 0x11) << 8) | (b * 0x11))
        }
        6 => Some(0xff00_0000 | value),
        8 => Some(value.rotate_right(8)),
        _ => None,
    }
}

/// Rust float literal (`2.0`, `1.5`).
fn float(value: f32) -> String {
    if value.fract() == 0.0 {
        format!("{value:.1}")
    } else {
        format!("{value}")
    }
}

/// The `zant_theme` module: `THEME` and a function per mode that sets its
/// overrides.
pub fn source(theme: &ThemeFile) -> String {
    let mut out = String::new();
    let mut slot = |name: &str, tokens: &[(String, String)]| {
        if !theme.apple && tokens.is_empty() {
            return "None".to_owned();
        }
        out.push_str(&format!("fn {name}(theme: &mut zant::theme::Theme) {{\n"));
        if theme.apple {
            out.push_str(&format!("    *theme = zant::theme::apple_{name}();\n"));
        }
        for (field, value) in tokens {
            out.push_str(&format!("    theme.{field} = {value};\n"));
        }
        out.push_str("}\n");
        format!("Some({name})")
    };
    let light = slot("light", &theme.light_tokens);
    let dark = slot("dark", &theme.dark_tokens);
    let mode = match theme.dark {
        None => "None",
        Some(true) => "Some(zant::tsx::app::ThemeMode::Dark)",
        Some(false) => "Some(zant::tsx::app::ThemeMode::Light)",
    };
    out.push_str(&format!(
        "pub const THEME: zant::tsx::app::AppTheme = zant::tsx::app::AppTheme {{ mode: {mode}, light: {light}, dark: {dark} }};\n"
    ));
    out
}

/// `<app_root>/theme.json`, parsed (`None` when the app has none).
pub fn load(app_root: &Path) -> Result<Option<ThemeFile>, crate::Error> {
    let path = app_root.join("theme.json");
    if !path.is_file() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path)?;
    parse(&text)
        .map(Some)
        .map_err(|why| crate::Error::Message(format!("{}: {why}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_become_field_assignments() {
        let theme = parse(
            r##"{ "mode": "dark", "dark": { "colorPrimary": "#5ce1ff", "colorFill": "#5ce1ff2e",
                "colorText": "#abc", "borderRadius": 2, "motionDurationMid": 150 } }"##,
        )
        .unwrap();
        assert_eq!(theme.dark, Some(true));
        assert_eq!(
            theme.dark_tokens,
            vec![
                ("border_radius".to_string(), "2.0".to_string()),
                ("color_fill".to_string(), "0x2e5ce1ff".to_string()),
                ("color_primary".to_string(), "0xff5ce1ff".to_string()),
                ("color_text".to_string(), "0xffaabbcc".to_string()),
                ("motion_duration_mid".to_string(), "150".to_string()),
            ]
        );
        let source = source(&theme);
        assert!(source.contains(
            "fn dark(theme: &mut zant::theme::Theme) {\n    theme.border_radius = 2.0;\n"
        ));
        assert!(source.contains(
            "AppTheme { mode: Some(zant::tsx::app::ThemeMode::Dark), light: None, dark: Some(dark) }"
        ));
    }

    #[test]
    fn presets_apply_before_overrides_for_both_modes() {
        let apple = parse(r#"{ "preset": "apple", "dark": { "borderRadius": 8 } }"#).unwrap();
        assert_eq!(apple.dark, None);
        let code = source(&apple);
        assert!(code.contains("*theme = zant::theme::apple_light();"));
        assert!(
            code.contains("*theme = zant::theme::apple_dark();\n    theme.border_radius = 8.0;")
        );
        for (name, dark) in [("appleLight", false), ("appleDark", true)] {
            let preset = parse(&format!(r#"{{"preset":"{name}"}}"#)).unwrap();
            assert!(preset.apple);
            assert_eq!(preset.dark, Some(dark));
            assert!(source(&preset).contains("light: Some(light), dark: Some(dark)"));
        }
        assert_eq!(
            parse(r#"{"preset":"appleDark","mode":"system"}"#)
                .unwrap()
                .dark,
            None
        );
        assert_eq!(
            parse(r#"{"preset":"antLight"}"#).unwrap(),
            parse(r#"{"mode":"light"}"#).unwrap()
        );
        assert_eq!(
            parse(r#"{"preset":"antDark"}"#).unwrap(),
            parse(r#"{"mode":"dark"}"#).unwrap()
        );
        assert!(
            parse(r#"{"preset":"appleDim"}"#)
                .unwrap_err()
                .contains("appleDim")
        );
    }

    #[test]
    fn mistakes_are_reported() {
        assert!(
            parse(r##"{ "dark": { "colourPrimary": "#000" } }"##)
                .unwrap_err()
                .contains("colourPrimary")
        );
        assert!(
            parse(r#"{ "light": { "colorPrimary": 3 } }"#)
                .unwrap_err()
                .contains("color")
        );
        assert!(parse(r#"{ "mode": "dim" }"#).unwrap_err().contains("dim"));
        assert!(parse(r#"{ "colors": {} }"#).is_err());
        assert_eq!(parse("{}").unwrap(), ThemeFile::default());
    }
}
