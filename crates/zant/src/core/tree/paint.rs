//! Painting the retained tree.
#![forbid(unsafe_code)]

use crate::core::geometry::Rect;
use crate::core::node::{NodeData, NodeId, NodeKind};
use crate::core::tree::Tree;
use crate::core::vector;
use crate::motion::motion;
use crate::renderer::canvas::Canvas;
use crate::renderer::text::TextLayout;
use crate::theme::tokens;
use zant_sys::skia as ffi;

const MAX_SELECTION_RECTS: usize = 64;

impl Tree {
    pub fn paint(&mut self, canvas: Canvas) {
        let root = self.root;
        self.paint_node(root, canvas);
    }

    fn paint_node(&mut self, id: NodeId, canvas: Canvas) {
        let index = id as usize;
        if !self.nodes[index].visible {
            return;
        }
        if self.nodes[index].visual.show_on_hover {
            let t = self.ancestor_hover_t(id);
            if t <= 0.003 {
                return;
            }
            if t < 0.997 {
                let b = self.nodes[index].bounds;
                canvas.save_layer_alpha(
                    Rect::init(b.x - 4.0, b.y - 4.0, b.width + 8.0, b.height + 8.0),
                    t,
                );
                self.paint_node_inner(id, canvas);
                canvas.restore();
                return;
            }
        }
        self.paint_node_inner(id, canvas);
    }

    /// Hover progress (0…1) of the nearest ancestor with a hover look.
    fn ancestor_hover_t(&self, id: NodeId) -> f32 {
        let mut parent = self.nodes[id as usize].parent;
        while let Some(parent_id) = parent {
            let p = &self.nodes[parent_id as usize];
            if let NodeData::Container(data) = &p.data
                && data.hover_visual.is_some()
            {
                return data.hover_t;
            }
            parent = p.parent;
        }
        1.0
    }

    fn paint_node_inner(&mut self, id: NodeId, canvas: Canvas) {
        let index = id as usize;
        let node = &self.nodes[index];
        let mut bounds = node.bounds;
        if let Some(thumb) = node.container().and_then(|d| d.segment.as_ref())
            && let Some(parent) = node.parent
        {
            if thumb.value() != f32::from(node.style.anchor.unwrap_or(0)) {
                bounds = crate::components::segments::interpolate(self, parent, thumb.value())
                    .unwrap_or(bounds);
            }
            // The indicator is a leaf painted before the labels. Sample the
            // track before any solid background or shadow obscures it.
            if crate::components::segments::paint_lens(
                canvas,
                bounds,
                node,
                thumb.lifted(),
                self.theme,
            ) {
                return;
            }
        }
        let Some(anim) = self.nodes[index].anim else {
            self.paint_node_content(id, canvas, bounds);
            return;
        };
        // FLIP offset applies to the node's own box (leaf containers)
        let mut rect = bounds;
        if anim.flip_active {
            rect.x += anim.flip_delta[0];
            rect.y += anim.flip_delta[1];
            rect.width = (rect.width + anim.flip_delta[2]).max(0.0);
            rect.height = (rect.height + anim.flip_delta[3]).max(0.0);
        }
        let fx = anim.fx;
        if fx.is_identity() {
            self.paint_node_content(id, canvas, rect);
            return;
        }
        if fx.opacity <= 0.003 {
            return;
        }
        let motion_style = self.nodes[index].motion;
        let origin = motion::origin_point(
            motion::presence_origin(motion_style.presence, motion_style.origin),
            bounds.x,
            bounds.y,
            bounds.width,
            bounds.height,
        );
        canvas.save();
        canvas.translate(origin[0] + fx.dx, origin[1] + fx.dy);
        canvas.scale(fx.scale_x, fx.scale_y);
        canvas.translate(-origin[0], -origin[1]);
        // an offscreen layer only while fading (opacity 1 draws directly)
        let layer = fx.opacity < 0.997;
        if layer {
            let visual = self.nodes[index].visual;
            let pad = (3.0 * visual.shadow_blur + visual.shadow_offset_y.abs()).max(8.0);
            canvas.save_layer_alpha(
                Rect::init(
                    bounds.x - pad,
                    bounds.y - pad,
                    bounds.width + pad * 2.0,
                    bounds.height + pad * 2.0,
                ),
                fx.opacity,
            );
        }
        self.paint_node_content(id, canvas, rect);
        if layer {
            canvas.restore();
        }
        canvas.restore();
    }

    fn paint_node_content(&mut self, id: NodeId, canvas: Canvas, rect: Rect) {
        let index = id as usize;
        let visual = self.nodes[index].visual;
        let kind = self.nodes[index].data.kind();
        let theme = self.theme;
        let selection_color = self.selection_color;
        let text_sel = self.nodes[index].text_sel;
        if let Some(shadow) = visual.shadow_color {
            let mut shadow_rect = rect;
            shadow_rect.y += visual.shadow_offset_y;
            canvas.shadow_round_rect(shadow_rect, visual.radius, shadow, visual.shadow_blur);
        }
        // buttons, inputs and selects paint their own (state-dependent)
        // background; filling it here too would double translucent fills
        let self_filled = matches!(kind, NodeKind::Button | NodeKind::Input | NodeKind::Select);
        let mut hover_fill: Option<u32> = None;
        let mut hover_border: Option<u32> = None;
        if let NodeData::Container(data) = &self.nodes[index].data
            && let Some(hover_visual) = data.hover_visual
            && data.hover_t > 0.001
        {
            if let Some(background) = hover_visual.background {
                hover_fill = Some(motion::mix_color(
                    visual.background.unwrap_or(background & 0x00ff_ffff),
                    background,
                    data.hover_t,
                ));
            }
            if let Some(border_color) = hover_visual.border_color {
                hover_border = Some(motion::mix_color(
                    visual.border_color.unwrap_or(border_color & 0x00ff_ffff),
                    border_color,
                    data.hover_t,
                ));
            }
        }
        if (visual.background.is_some() || hover_fill.is_some()) && !self_filled {
            let color = hover_fill.or(visual.background).unwrap_or(0);
            visual
                .brush
                .paint(canvas, rect, visual.radius, color, theme);
        }
        match kind {
            NodeKind::Root | NodeKind::Container => {}
            NodeKind::Text => {
                if let NodeData::Text(data) = &mut self.nodes[index].data {
                    let max_width = data.layout_width(rect.width);
                    if let Some(layout) = data.ensure_layout(max_width) {
                        if let Some(range) = text_sel {
                            paint_selection(canvas, layout, range, rect.x, rect.y, selection_color);
                        }
                        if visual.center_ink {
                            layout.paint_label(canvas, rect.x, rect.y);
                        } else {
                            layout.paint(canvas, rect.x, rect.y);
                        }
                    }
                }
            }
            NodeKind::Button => {
                crate::components::button::paint(&mut self.nodes[index], canvas, theme);
            }
            NodeKind::Input => {
                crate::components::input::paint(&mut self.nodes[index], canvas, theme);
            }
            NodeKind::Slider => crate::components::slider::paint(&self.nodes[index], canvas, theme),
            NodeKind::Toggle => {
                crate::components::toggle::paint(&mut self.nodes[index], canvas, theme);
            }
            NodeKind::Image => {
                crate::components::image::paint(&mut self.nodes[index], canvas, theme);
            }
            NodeKind::Select => {
                crate::components::select::paint(&mut self.nodes[index], canvas, theme);
            }
            NodeKind::RichText => {
                if let NodeData::RichText(data) = &mut self.nodes[index].data {
                    // selection highlight first, behind the paragraph
                    // (range rects come from the rich layout's paragraph)
                    if let Some(range) = text_sel
                        && let Some(layout) = data.ensure_layout(rect.width)
                    {
                        let mut rects = [Rect::default(); MAX_SELECTION_RECTS];
                        let count =
                            layout.range_rects(range[0] as usize, range[1] as usize, &mut rects);
                        for selection_rect in &rects[..count] {
                            if selection_rect.width <= 0.0 || selection_rect.height <= 0.0 {
                                continue;
                            }
                            canvas.fill_rect(
                                Rect::init(
                                    rect.x + selection_rect.x,
                                    rect.y + selection_rect.y,
                                    selection_rect.width,
                                    selection_rect.height,
                                ),
                                selection_color,
                            );
                        }
                    }
                    data.paint_at(canvas, rect.x, rect.y, rect.width);
                }
            }
            NodeKind::Vector => {
                if let NodeData::Vector(data) = &self.nodes[index].data {
                    if text_sel.is_some() {
                        canvas.fill_rect(rect, selection_color);
                    }
                    vector::paint(canvas, &data.drawing, rect.x, rect.y + data.drawing.ascent);
                }
            }
        }

        let should_clip = visual.clip || kind == NodeKind::Input;
        if should_clip {
            canvas.save();
            canvas.clip_rect(rect);
        }
        // Paint never edits the hierarchy. Copy one id at a time instead
        // of allocating a fresh vector for every container on every frame.
        let children = 0..self.nodes[index].children.len();
        if self.nodes[index].style.scroll {
            // scroll containers: skip children far outside the viewport
            let bounds = self.nodes[index].bounds;
            let top = bounds.y - 64.0;
            let bottom = bounds.y + bounds.height + 64.0;
            for i in children {
                let child = self.nodes[index].children[i];
                let child_bounds = self.nodes[child as usize].bounds;
                if child_bounds.y > bottom || child_bounds.y + child_bounds.height < top {
                    continue;
                }
                self.paint_node(child, canvas);
            }
        } else {
            for i in children {
                let child = self.nodes[index].children[i];
                self.paint_node(child, canvas);
            }
        }
        // borders frame the content: drawn after children so filled children
        // (headers, cells) never cover them
        if let Some(border) = hover_border.or(visual.border_color)
            && visual.border_width > 0.0
        {
            canvas.stroke_round_rect(
                Rect::init(
                    rect.x + 0.5,
                    rect.y + 0.5,
                    (rect.width - 1.0).max(0.0),
                    (rect.height - 1.0).max(0.0),
                ),
                visual.radius,
                border,
                visual.border_width,
            );
        }
        if self.nodes[index].style.scroll {
            paint_scroll_indicator(
                &self.nodes[index],
                canvas,
                tokens::with_alpha(theme.color_text, 0x40),
            );
        }
        if should_clip {
            canvas.restore();
        }
        if visual.focus_within
            && self.keyboard_modality
            && self.focused.is_some_and(|f| self.is_inside(f, id))
        {
            crate::components::surface::focus(canvas, rect, visual.radius, theme);
        }
    }
}

fn paint_selection(
    canvas: Canvas,
    layout: &TextLayout,
    range: [u32; 2],
    x: f32,
    y: f32,
    color: u32,
) {
    if range[0] >= range[1] {
        return;
    }
    let mut rects = [ffi::ZantRect {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    }; MAX_SELECTION_RECTS];
    let count = layout.range_rects(range[0] as usize, range[1] as usize, &mut rects);
    for rect in &rects[..count] {
        canvas.fill_rect(
            Rect::init(x + rect.x, y + rect.y, rect.width, rect.height),
            color,
        );
    }
}

fn paint_scroll_indicator(node: &crate::core::node::RetainedNode, canvas: Canvas, color: u32) {
    let NodeData::Container(data) = &node.data else {
        return;
    };
    let view = node.bounds.height;
    if view <= 0.0 || data.content_height <= view + 0.5 {
        return;
    }
    let track = view - 8.0;
    let thumb = (track * view / data.content_height).max(28.0);
    let progress = data.scroll_offset / data.max_scroll(view);
    let y = node.bounds.y + 4.0 + (track - thumb) * progress;
    let x = node.bounds.right() - 7.0;
    canvas.fill_round_rect(Rect::init(x, y, 3.5, thumb), 1.75, color);
}

#[cfg(test)]
mod tests {
    use crate::Str;
    use crate::core::geometry::Size;
    use crate::core::node::{FlexStyle, RichSpan};
    use crate::core::tree::Tree;
    use crate::renderer::renderer::Renderer;
    use crate::theme::tokens::ant_light;

    fn paint_tree(tree: &mut Tree, width: usize, height: usize) -> Renderer {
        let mut renderer =
            Renderer::create_raster(width as u32, height as u32).expect("raster renderer");
        {
            let canvas = renderer.begin(1.0).expect("canvas");
            canvas.clear(0xffff_ffff);
            tree.paint(canvas);
        }
        renderer.end();
        renderer
    }

    #[test]
    fn painting_a_container_fills_its_background() {
        let mut renderer = Renderer::create_raster(120, 60).expect("raster renderer");
        let canvas = renderer.begin(1.0).expect("canvas");
        canvas.clear(0xffff_ffff);
        let mut tree = Tree::init(ant_light());
        let root = tree.root;
        let id = tree.add_container(
            Some(root),
            FlexStyle {
                width: Some(50.0),
                height: Some(30.0),
                ..Default::default()
            },
        );
        tree.get_mut(id).visual.background = Some(0xffff_0000);
        tree.layout(Size {
            width: 120.0,
            height: 60.0,
        });
        tree.paint(canvas);
        renderer.end();
        assert_eq!(renderer.pixel_at(10, 10), Some(0xffff_0000));
        assert_eq!(renderer.pixel_at(100, 50), Some(0xffff_ffff), "outside");
    }

    #[test]
    fn painting_a_button_and_text_does_not_panic() {
        let mut renderer = Renderer::create_raster(200, 80).expect("raster renderer");
        let canvas = renderer.begin(1.0).expect("canvas");
        canvas.clear(0xffff_ffff);
        let mut tree = Tree::init(ant_light());
        let root = tree.root;
        tree.get_mut(root).style.direction = crate::flex::Direction::Row;
        tree.add_button(
            Some(root),
            "Save",
            Default::default(),
            Default::default(),
            None,
        );
        tree.add_text(Some(root), "Hello", Default::default());
        tree.layout(Size {
            width: 200.0,
            height: 80.0,
        });
        tree.paint(canvas);
        renderer.end();
        // the text button paints its background (a light container colour)
        assert!(renderer.pixel_at(5, 5).is_some());
    }

    #[test]
    fn a_scroll_container_paints_its_children_offset() {
        let mut renderer = Renderer::create_raster(100, 100).expect("raster renderer");
        let canvas = renderer.begin(1.0).expect("canvas");
        canvas.clear(0xffff_ffff);
        let mut tree = Tree::init(ant_light());
        let root = tree.root;
        let scroll = tree.add_container(
            Some(root),
            FlexStyle {
                width: Some(50.0),
                height: Some(50.0),
                scroll: true,
                direction: crate::flex::Direction::Column,
                ..Default::default()
            },
        );
        let child = tree.add_container(
            Some(scroll),
            FlexStyle {
                width: Some(50.0),
                height: Some(100.0),
                ..Default::default()
            },
        );
        tree.get_mut(child).visual.background = Some(0xff00_ff00);
        tree.layout(Size {
            width: 100.0,
            height: 100.0,
        });
        assert!(tree.scroll_by(scroll, 10.0));
        tree.paint(canvas);
        renderer.end();
        assert_eq!(renderer.pixel_at(5, 5), Some(0xff00_ff00));
    }

    #[test]
    fn rich_text_selection_highlights_the_selected_bytes() {
        let theme = ant_light();
        let mut tree = Tree::init(theme);
        let root = tree.root;
        tree.get_mut(root).style.direction = crate::flex::Direction::Row;
        let spans = [RichSpan {
            text: Str::from("Hello rich text"),
            font_size: 16.0,
            color: theme.color_text,
            ..Default::default()
        }];
        let id = tree.add_rich_text(Some(root), &spans);
        tree.layout(Size {
            width: 200.0,
            height: 60.0,
        });
        let plain = paint_tree(&mut tree, 200, 60);
        // select the first word (byte range into the joined span text)
        tree.get_mut(id).text_sel = Some([0, 5]);
        let selected = paint_tree(&mut tree, 200, 60);
        let mut differing = 0;
        for y in 0..60 {
            for x in 0..200 {
                if plain.pixel_at(x, y) != selected.pixel_at(x, y) {
                    differing += 1;
                }
            }
        }
        assert!(
            differing > 20,
            "the selection highlight is painted behind the paragraph ({differing} px)"
        );
    }
}
