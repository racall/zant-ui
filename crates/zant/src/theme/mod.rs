//! Semantic theme presets and shared ARGB tokens.

pub mod apple;

pub mod default;
pub mod tokens;

// The token struct is the public theme type: `useTheme()` in TSX generates
// `let theme: zant::theme::Theme = ui::current_theme();`. Re-export it at the
// module root.
pub use apple::{apple_dark, apple_light, concentric_radius};
pub use tokens::Theme;
