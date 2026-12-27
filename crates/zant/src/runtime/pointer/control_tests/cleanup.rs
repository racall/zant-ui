use super::*;

fn check(mut cancel: impl FnMut(&mut Runtime, crate::core::node::NodeId)) {
    for key in ["switch", "slider", "press"] {
        let mut scene = Scene::new();
        let id = scene.node(key).id;
        let p = scene.point(key);
        scene.0.dispatch(Event::PointerMove(p));
        scene.0.dispatch(Event::PointerDown(p));
        assert_eq!(scene.0.hovered, Some(id));
        assert!(scene.0.pointer_pressed);
        if key == "press" {
            assert_eq!(scene.0.pressed_button, Some(id));
        } else {
            scene
                .0
                .dispatch(Event::PointerMove(PointerEvent { x: p.x + 8.0, ..p }));
            assert_eq!(scene.0.pointer_capture, Some(id));
            assert!(scene.thumb(key).drag.is_some());
        }
        cancel(&mut scene.0, id);
        let r = &scene.0;
        assert!(!r.pointer_pressed && !r.sel_dragging);
        assert_eq!(r.pointer_capture, None);
        assert_eq!(r.hovered, None);
        assert_eq!(r.hover_box, None);
        assert_eq!(r.pointer_hover_area, None);
        assert_eq!(r.pressed_button, None);
        assert_eq!(r.pressed_toggle, None);
        assert_eq!(r.drag_input, None);
        assert_eq!(r.pressed_link, None);
        match &r.tree.get(id).data {
            NodeData::Button(d) => assert!(!d.pressed && !d.hovered),
            NodeData::Toggle(d) => {
                assert!(!d.pressed && !d.hovered && scene.thumb(key).drag.is_none())
            }
            NodeData::Slider(d) => assert!(!d.hovered && d.thumb.drag.is_none()),
            _ => panic!("unexpected control"),
        }
    }
}

#[test]
fn removal_cancels_before_exit_or_recycling() {
    check(|r, id| r.forget_subtree(id));
}

#[test]
fn blur_cancels_controls() {
    check(|r, _| {
        r.dispatch(Event::WindowBlur);
    });
}

#[test]
fn hot_restore_cancels_controls() {
    check(|r, _| r.restore_view_state(r.view_state()));
}

#[test]
fn removal_of_unrelated_nodes_keeps_the_drag_until_its_owner_is_freed() {
    let mut scene = Scene::new();
    let owner = scene.node("switch").id;
    let other = scene.node("press").id;
    let p = scene.point("switch");
    scene.0.dispatch(Event::PointerDown(p));
    scene.0.remove_subtree(other);
    assert_eq!(scene.0.pointer_capture, Some(owner));
    scene.0.remove_subtree(owner);
    assert!(!scene.0.tree.get(owner).alive);
    assert!(scene.0.pointer_capture.is_none());
    assert!(scene.0.hovered.is_none());
    assert!(!scene.0.pointer_pressed);
}
