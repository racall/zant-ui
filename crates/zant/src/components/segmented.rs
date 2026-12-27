//! Segmented control. The absolute thumb anchors to the selected item for
//! layout. Its spring interpolates actual item boxes at paint time.
#![forbid(unsafe_code)]

use crate::Str;
use crate::core::geometry::Edges;
use crate::core::node::{ButtonType, Icon};
use crate::flex;
#[cfg(test)]
use crate::motion::motion;
use crate::renderer::material::{self, Background, opacity};
use crate::theme::tokens::is_dark;
use crate::ui::actions::IndexAction;
use crate::ui::builders::{button, column, icon, row, text, tooltip};
use crate::ui::context::current_theme;
use crate::ui::element::Node;
use crate::ui::options::{BoxOptions, ButtonOptions, IconOptions, TextOptions, TooltipOptions};
use crate::ui::styled::{Style, inset, styled};

/// One option of [`segmented`] (`SegmentedOption`).
#[derive(Clone, Default, zant_macros::TsxProps)]
pub struct SegmentedOption {
    pub label: Str,
    pub icon: Icon,
    /// Hover hint (useful for icon-only options).
    pub tooltip: Option<Str>,
}

/// Options of [`segmented`] (`SegmentedOptions`).
#[derive(Clone, zant_macros::TsxProps)]
pub struct SegmentedOptions {
    pub disabled: bool,
    pub key: Option<Str>,
    pub options: Vec<SegmentedOption>,
    pub selected: usize,
    /// Receives the chosen option index.
    pub on_change: Option<IndexAction>,
    /// Item height (antd: 28 small, 32 middle).
    pub height: f32,
    pub font_size: f32,
    pub item_width: Option<f32>,
    /// Fill the parent's width (antd `block`). Otherwise the control is as
    /// wide as its options, even in a column that stretches its children
    /// (antd's default `inline-block`).
    pub block: bool,
}

impl Default for SegmentedOptions {
    fn default() -> Self {
        SegmentedOptions {
            disabled: false,
            key: Some(Str::Static("segmented")),
            options: Vec::new(),
            selected: 0,
            on_change: None,
            height: 28.0,
            font_size: 13.0,
            item_width: None,
            block: false,
        }
    }
}

/// The antd Segmented control.
pub fn segmented(o: SegmentedOptions) -> Node {
    strip(o, false)
}

pub(crate) fn strip(o: SegmentedOptions, tabs: bool) -> Node {
    let theme = current_theme();
    let apple = theme.apple_controls;
    let enabled = !o.disabled;
    let radius = if apple { (o.height - 4.) * 0.5 } else { 4. };
    let selected = if apple {
        material::selection(theme)
    } else {
        theme.color_bg_elevated
    };
    let base = o.key.clone().unwrap_or(Str::Static("segmented"));
    let mut items: Vec<Node> = Vec::with_capacity(o.options.len() + 1);
    // the thumb is the first child (painted below the options) and follows
    // the selected option through `anchor`; its spring animates the slide
    if !o.options.is_empty() {
        let mut thumb = styled(
            column(BoxOptions {
                key: Some(if tabs {
                    format!("{base}-ink").into()
                } else {
                    format!("{base}-thumb").into()
                }),
                children: Vec::new(),
                ..Default::default()
            }),
            Style {
                absolute: Some(true),
                anchor: Some(u16::try_from(o.selected.min(o.options.len() - 1)).expect("int cast")),
                background: Some(opacity(selected, enabled)),
                radius: Some(radius),
                shadow_color: (!apple && enabled).then_some(0x1400_0000),
                shadow_blur: Some(4.0),
                shadow_offset_y: Some(1.0),
                ..Default::default()
            },
        );
        thumb.make_mut().segment_thumb = true;
        thumb.make_mut().enabled = enabled;
        if apple && enabled {
            thumb.make_mut().visual.brush = Background::Chrome;
        }
        items.push(thumb);
    }
    for (i, option) in o.options.iter().enumerate() {
        let active = i == o.selected;
        let color = if apple {
            if is_dark(theme) {
                0xffffffff
            } else {
                0xff000000
            }
        } else if active {
            theme.color_text
        } else {
            theme.color_text_secondary
        };
        let color = opacity(color, enabled);
        let mut content: Vec<Node> = Vec::new();
        let mut hit = styled(
            button(ButtonOptions {
                key: Some(if tabs {
                    format!("{base}-{i}").into()
                } else {
                    format!("{base}-{i}-hit").into()
                }),
                variant: if active && !apple {
                    ButtonType::Plain
                } else {
                    ButtonType::Text
                },
                focusable: apple,
                disabled: o.disabled,
                index_action: o.on_change.clone(),
                index: i,
                ..Default::default()
            }),
            Style {
                absolute: Some(true),
                left: Some(0.0),
                top: Some(0.0),
                width_percent: Some(100.0),
                height_percent: Some(100.0),
                radius: Some(radius),
                ..Default::default()
            },
        );
        if let Some(tip) = &option.tooltip {
            hit = tooltip(TooltipOptions {
                text: tip.clone(),
                child: hit,
            });
        }
        content.push(hit);
        if option.icon != Icon::None {
            content.push(icon(IconOptions {
                name: option.icon,
                size: o.font_size + 1.0,
                color: Some(color),
                ..Default::default()
            }));
        }
        if !option.label.is_empty() {
            let mut label = text(
                option.label.clone(),
                TextOptions {
                    size: o.font_size,
                    color: Some(color),
                    ..Default::default()
                },
            );
            label.make_mut().visual.center_ink = apple;
            content.push(label);
        }
        let item = row(BoxOptions {
            key: Some(if tabs {
                format!("{base}-{i}-item").into()
            } else {
                format!("{base}-{i}").into()
            }),
            height: Some(o.height - 4.0),
            width: o.item_width,
            padding: Edges {
                left: 11.0,
                right: 11.0,
                ..Edges::default()
            },
            gap: 6.0,
            justify: flex::Justify::Center,
            align_items: flex::Align::Center,
            children: content,
            ..Default::default()
        });
        items.push(item);
    }
    let mut track = row(BoxOptions {
        key: Some(if tabs {
            format!("{base}-strip").into()
        } else {
            base
        }),
        height: Some(o.height),
        padding: inset(2.0),
        gap: 2.0,
        radius: if apple { o.height * 0.5 } else { 6. },
        background: Some(opacity(
            if apple {
                material::chrome(theme)
            } else {
                theme.color_bg_layout
            },
            enabled,
        )),
        align_items: flex::Align::Center,
        children: items,
        ..Default::default()
    });
    if apple && enabled {
        track.make_mut().visual.brush = Background::Chrome;
        track.make_mut().visual.focus_within = true;
    }
    if o.block {
        return track;
    }
    // inline: a transparent row takes the stretch, the track keeps its width
    row(BoxOptions {
        children: vec![track],
        ..Default::default()
    })
}

#[cfg(test)]
mod tests;
