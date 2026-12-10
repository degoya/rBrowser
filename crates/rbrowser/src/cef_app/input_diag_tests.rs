use super::*;

fn window(number: isize) -> WindowFacts {
    WindowFacts {
        number,
        class: "NativeWidgetMacNSWindow".to_owned(),
        title: "rBrowser - site".to_owned(),
        frame: Frame {
            x: 10.0,
            y: 20.4,
            width: 1200.0,
            height: 800.6,
        },
        level: 0,
        order: 1,
        visible: true,
        key: false,
        main: true,
        can_key: true,
        ignores_mouse: false,
        alpha: 1.0,
        parent: None,
        children: vec![7, 9],
    }
}

#[test]
fn the_budget_logs_up_to_its_limit_then_says_so_once_then_counts_quietly() {
    let mut budget = Budget::new(2);
    assert_eq!(budget.next(), Turn::Log(1));
    assert_eq!(budget.next(), Turn::Log(2));
    assert_eq!(budget.next(), Turn::Exhausted);
    assert_eq!(budget.next(), Turn::Quiet);
    assert_eq!(budget.next(), Turn::Quiet);
    assert_eq!(budget.seen(), 5);
}

#[test]
fn a_budget_of_zero_never_logs() {
    let mut budget = Budget::new(0);
    assert_eq!(budget.next(), Turn::Exhausted);
    assert_eq!(budget.next(), Turn::Quiet);
}

#[test]
fn a_frame_reads_in_whole_points() {
    let frame = Frame {
        x: -3.2,
        y: 20.6,
        width: 1200.0,
        height: 39.7,
    };
    assert_eq!(frame.to_string(), "(-3,21 1200x40)");
}

#[test]
fn a_cef_rect_becomes_a_frame() {
    let frame = Frame::from(&cef::Rect {
        x: 4,
        y: 82,
        width: 390,
        height: 600,
    });
    assert_eq!(frame.to_string(), "(4,82 390x600)");
}

#[test]
fn a_title_is_one_short_line_without_quotes() {
    assert_eq!(one_line("a \"b\"\nc\td"), "a 'b' c d");
    let long = "x".repeat(200);
    assert!(one_line(&long).chars().count() <= MAX_TITLE);
}

#[test]
fn only_a_title_the_app_set_is_logged_any_other_is_foreign() {
    let mut own = OwnTitles::default();
    own.add("shop - rBrowser 0.9.23");
    own.add("Settings");
    assert_eq!(own.shown("Settings"), "Settings");
    assert_eq!(
        own.shown("shop - rBrowser 0.9.23"),
        "shop - rBrowser 0.9.23"
    );
    // A popup or the native DevTools window carries a page's title or address.
    assert_eq!(
        own.shown("DevTools - https://a.test/account?id=7"),
        FOREIGN_TITLE
    );
    assert_eq!(own.shown("Checkout - My Bank"), FOREIGN_TITLE);
    assert_eq!(own.shown(""), "", "an untitled window says nothing");
}

#[test]
fn the_own_titles_kept_are_bounded_and_the_oldest_go_first() {
    let mut own = OwnTitles::default();
    own.add("t0");
    own.add("t0");
    for index in 1..=MAX_OWN_TITLES {
        own.add(&format!("t{index}"));
    }
    assert_eq!(own.shown("t0"), FOREIGN_TITLE, "the oldest went");
    assert_eq!(own.shown("t1"), "t1", "a title added twice is kept once");
    let last = format!("t{MAX_OWN_TITLES}");
    assert_eq!(own.shown(&last), last);
}

#[test]
fn a_window_line_names_what_decides_where_input_goes() {
    assert_eq!(
        window(5).to_string(),
        "#5 NativeWidgetMacNSWindow \"rBrowser - site\" frame=(10,20 1200x801) level=0 order=1 \
         visible=1 key=0 main=1 can_key=1 ignores_mouse=0 alpha=1.00 parent=- children=[#7,#9]"
    );
    let mut child = window(7);
    child.parent = Some(5);
    child.children.clear();
    assert!(child.to_string().ends_with("parent=#5 children=[]"));
}

#[test]
fn a_view_line_is_indented_by_its_depth() {
    let view = ViewFacts {
        class: "RenderWidgetHostViewCocoa".to_owned(),
        frame: Frame {
            x: 0.0,
            y: 0.0,
            width: 1200.0,
            height: 40.0,
        },
        hidden: false,
        alpha: 1.0,
        layer_opacity: Some(0.5),
        subviews: 0,
    };
    assert_eq!(
        view_line(2, &view),
        "    RenderWidgetHostViewCocoa frame=(0,0 1200x40) hidden=0 alpha=1.00 layer=0.50 subviews=0"
    );
    let bare = ViewFacts {
        layer_opacity: None,
        hidden: true,
        ..view
    };
    assert!(view_line(0, &bare).starts_with("RenderWidgetHostViewCocoa"));
    assert!(view_line(0, &bare).contains("hidden=1 alpha=1.00 layer=- "));
}

#[test]
fn an_event_line_holds_target_hit_chain_and_responders() {
    let mut target = window(5);
    target.key = true;
    let event = EventFacts {
        index: 3,
        kind: EventKind::LeftMouse,
        location: (512.0, 700.4),
        window_number: 5,
        target: Some(target),
        key_window: Some(5),
        main_window: Some(5),
        app_active: true,
        hit: vec![
            HitStep {
                class: "RenderWidgetHostViewCocoa".to_owned(),
                frame: Frame {
                    x: 0.0,
                    y: 760.0,
                    width: 1200.0,
                    height: 40.0,
                },
            },
            HitStep {
                class: "BridgedContentView".to_owned(),
                frame: Frame {
                    x: 0.0,
                    y: 0.0,
                    width: 1200.0,
                    height: 800.0,
                },
            },
        ],
        responder_before: Some("BridgedContentView".to_owned()),
        responder_after: Some("RenderWidgetHostViewCocoa".to_owned()),
    };
    let line = event_line(&event);
    assert!(
        line.starts_with("input #3 left-down at (512,700) window=#5 key=#5 main=#5 active=1; "),
        "{line}"
    );
    assert!(
        line.contains("; target: #5 NativeWidgetMacNSWindow "),
        "{line}"
    );
    assert!(
        line.contains(
            "; hit: RenderWidgetHostViewCocoa (0,760 1200x40) < BridgedContentView (0,0 1200x800); "
        ),
        "{line}"
    );
    assert!(
        line.ends_with("responder: BridgedContentView -> RenderWidgetHostViewCocoa"),
        "{line}"
    );
}

#[test]
fn an_event_without_a_window_says_so() {
    let event = EventFacts {
        index: 1,
        kind: EventKind::Key,
        location: (0.0, 0.0),
        window_number: 0,
        target: None,
        key_window: None,
        main_window: None,
        app_active: false,
        hit: Vec::new(),
        responder_before: None,
        responder_after: None,
    };
    assert_eq!(
        event_line(&event),
        "input #1 key-down at (0,0) window=none(0) key=none main=none active=0; target: -; hit: -; \
         responder: - -> -"
    );
}

#[test]
fn a_key_change_says_whether_the_window_is_a_child() {
    let mut overlay = window(9);
    overlay.parent = Some(5);
    assert!(key_change_line(true, &overlay).starts_with("became key (child=1): #9 "));
    assert!(key_change_line(false, &window(5)).starts_with("resigned key (child=0): #5 "));
}

#[test]
fn an_overlay_line_puts_the_expected_rectangle_beside_cefs() {
    let line = overlay_line(
        "v2",
        Some(Frame {
            x: 4.0,
            y: 82.0,
            width: 390.0,
            height: 600.0,
        }),
        Frame {
            x: 4.0,
            y: 82.0,
            width: 390.0,
            height: 600.0,
        },
        Frame {
            x: 104.0,
            y: 182.0,
            width: 390.0,
            height: 600.0,
        },
        true,
        false,
    );
    assert_eq!(
        line,
        "overlay of view v2: expected=(4,82 390x600) bounds=(4,82 390x600) \
         in_screen=(104,182 390x600) visible=1 drawn=0"
    );
    assert!(
        overlay_line("v3", None, Frame::default(), Frame::default(), false, false)
            .contains("expected=hidden")
    );
}

#[test]
fn a_dump_header_names_its_reason_and_what_was_left_out() {
    assert_eq!(
        dump_header("layout", 2, 3, 17),
        "window dump 2/4 (layout): 3 windows, 17 input events so far"
    );
    assert!(dump_header("start", 1, MAX_WINDOWS + 5, 0).ends_with(", the first 32 listed"));
}

#[test]
fn the_summary_says_what_is_no_longer_logged() {
    assert_eq!(
        exhausted_line("input events", 30),
        "the first 30 input events are logged; later ones are only counted"
    );
}

/// A tree of numbers: node `n` has the children `children[n]`.
fn visit_tree(children: &[Vec<usize>], limits: TreeLimits) -> (Vec<(usize, usize)>, usize) {
    let mut seen = Vec::new();
    let left_out = walk_tree(
        0,
        limits,
        &mut |node: &usize| children[*node].clone(),
        &mut |depth, node: &usize| seen.push((depth, *node)),
    );
    (seen, left_out)
}

#[test]
fn the_tree_walk_goes_depth_first_in_order() {
    let tree = vec![vec![1, 3], vec![2], vec![], vec![]];
    let (seen, left_out) = visit_tree(
        &tree,
        TreeLimits {
            max_depth: 8,
            max_nodes: 100,
        },
    );
    assert_eq!(seen, vec![(0, 0), (1, 1), (2, 2), (1, 3)]);
    assert_eq!(left_out, 0);
}

#[test]
fn the_tree_walk_stops_at_its_depth_and_counts_what_it_left_out() {
    let tree = vec![vec![1, 3], vec![2], vec![], vec![]];
    let (seen, left_out) = visit_tree(
        &tree,
        TreeLimits {
            max_depth: 1,
            max_nodes: 100,
        },
    );
    assert_eq!(seen, vec![(0, 0), (1, 1), (1, 3)]);
    assert_eq!(left_out, 1);
}

#[test]
fn the_tree_walk_stops_at_its_node_count() {
    let tree = vec![vec![1, 2, 3], vec![], vec![], vec![]];
    let (seen, left_out) = visit_tree(
        &tree,
        TreeLimits {
            max_depth: 8,
            max_nodes: 2,
        },
    );
    assert_eq!(seen, vec![(0, 0), (1, 1)]);
    assert_eq!(left_out, 2);
}
