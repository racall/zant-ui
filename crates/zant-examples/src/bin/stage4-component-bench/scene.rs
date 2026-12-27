use Kind::*;
use std::rc::Rc;
use zant::{flex, image::Image, theme, ui};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Button,
    Switch,
    Slider,
    Segmented,
    Tabs,
    Dropdown,
    Modal,
}
pub const ALL: [Kind; 7] = [Button, Switch, Slider, Segmented, Tabs, Dropdown, Modal];

#[derive(Default, Clone, Copy, Debug)]
pub struct Values {
    pub clicks: usize,
    pub checked: bool,
    pub level: f32,
    pub segment: usize,
    pub tab: usize,
    pub choice: usize,
    pub open: bool,
}

pub struct Scene {
    pub kind: Kind,
    pub multi: bool,
    pub dark: bool,
    pub dense: bool,
    pub photo: Option<Rc<Image>>,
    pub disabled: bool,
    pub values: Values,
}

pub fn gradient(dark: bool) -> Rc<Image> {
    let mut pixels = Vec::new();
    for y in 0..512 {
        for x in 0..512 {
            let t = x as f32 / 64. + (y as f32 / 90.).sin() * 2.;
            let channel = |offset: f32| {
                ((0.55 + 0.45 * (t + offset).cos()) * if dark { 155. } else { 255. }) as u8
            };
            pixels.extend([channel(0.), channel(2.), channel(4.), 255]);
        }
    }
    Rc::new(Image::from_pixels(&pixels, 512, 512, 2048).unwrap())
}

impl Scene {
    fn control(&self, k: Kind) -> ui::Node {
        let disabled = self.disabled;
        let v = self.values;
        match k {
            Button => ui::button(ui::ButtonOptions {
                key: Some("button".into()),
                text: "Save changes".into(),
                disabled,
                on_click: Some(ui::action(|s: &mut Self| s.values.clicks += 1)),
                ..Default::default()
            }),
            Switch => ui::r#switch(ui::ToggleOptions {
                key: Some("switch".into()),
                checked: v.checked,
                disabled,
                on_change: Some(ui::bool_action(|s: &mut Self, b| s.values.checked = b)),
                ..Default::default()
            }),
            Slider => ui::slider(ui::SliderOptions {
                key: Some("slider".into()),
                width: Some(240.),
                value: v.level,
                disabled,
                on_change: Some(ui::number_action(|s: &mut Self, b| {
                    s.values.level = b as f32
                })),
                ..Default::default()
            }),
            Segmented => ui::segmented(ui::SegmentedOptions {
                disabled,
                selected: v.segment,
                options: ["Day", "Week", "Month"]
                    .map(|label| ui::SegmentedOption {
                        label: label.into(),
                        ..Default::default()
                    })
                    .into(),
                on_change: Some(ui::index_action(|s: &mut Self, i| s.values.segment = i)),
                ..Default::default()
            }),
            Tabs => ui::tabs(ui::TabsOptions {
                disabled,
                active: v.tab,
                items: ["Library", "Favorites"]
                    .map(|label| ui::TabItem {
                        label: label.into(),
                        content: ui::text(
                            if label == "Library" {
                                "All photos"
                            } else {
                                "Starred photos"
                            },
                            Default::default(),
                        ),
                    })
                    .into(),
                on_change: Some(ui::index_action(|s: &mut Self, i| s.values.tab = i)),
                ..Default::default()
            }),
            Dropdown => ui::select(ui::SelectOptions {
                key: Some("select".into()),
                disabled,
                width: Some(180.),
                selected: v.choice,
                options: vec!["Newest first".into(), "Oldest first".into()],
                on_change: Some(ui::index_action(|s: &mut Self, i| s.values.choice = i)),
                ..Default::default()
            }),
            Modal => ui::button(ui::ButtonOptions {
                key: Some("open".into()),
                disabled,
                text: "View details".into(),
                on_click: Some(ui::action(|s: &mut Self| s.values.open = true)),
                ..Default::default()
            }),
        }
    }
}
impl ui::App for Scene {
    fn theme(&self) -> Option<theme::Theme> {
        Some(if self.dark {
            theme::apple_dark()
        } else {
            theme::apple_light()
        })
    }
    fn render(&mut self) -> ui::Node {
        let mut children = Vec::new();
        if self.dense || self.photo.is_some() {
            let backdrop = if let Some(img) = &self.photo {
                vec![ui::image(ui::ImageOptions {
                    image: Some(img.clone()),
                    width: Some(512.),
                    height: Some(512.),
                    radius: 0.,
                    ..Default::default()
                })]
            } else {
                (0..38).map(|n|ui::text(format!("{n:02}   Exposure  +1.25    ISO 400    1/250 s    Aperture  f/4    35 mm    2026"),Default::default())).collect()
            };
            children.push(ui::column(ui::BoxOptions {
                absolute: true,
                left: Some(0.),
                top: Some(0.),
                width: Some(512.),
                height: Some(512.),
                clip: true,
                children: backdrop,
                ..Default::default()
            }));
        }
        children.extend(
            ALL.into_iter()
                .filter(|k| self.multi || *k == self.kind)
                .map(|k| self.control(k)),
        );
        if self.values.open {
            children.push(ui::modal(ui::ModalOptions {
                width: Some(300.),
                title: "Photo details".into(),
                footer: Some(ui::button(ui::ButtonOptions {
                    key: Some("done".into()),
                    text: "Done".into(),
                    on_click: Some(ui::action(|s: &mut Self| s.values.open = false)),
                    ..Default::default()
                })),
                content: ui::text("35 mm   ·   ISO 400   ·   f/4", Default::default()),
                on_close: Some(ui::action(|s: &mut Self| s.values.open = false)),
                disabled: self.disabled,
                ..Default::default()
            }));
        }
        ui::column(ui::BoxOptions {
            width_percent: Some(100.),
            height_percent: Some(100.),
            align_items: flex::Align::Center,
            justify: flex::Justify::Center,
            gap: 16.,
            background: Some(self.theme().unwrap().color_bg_base),
            children,
            ..Default::default()
        })
    }
}
