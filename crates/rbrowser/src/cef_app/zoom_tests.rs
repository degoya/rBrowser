use std::cell::Cell;
use std::rc::Rc;

use super::*;

/// A page of a host whose level every page of it shares, as Chromium keeps it per host.
struct Page {
    id: i32,
    host: Rc<Cell<f64>>,
    open: Cell<bool>,
    sets: Cell<usize>,
}

impl Page {
    fn on(id: i32, host: &Rc<Cell<f64>>) -> Self {
        Self {
            id,
            host: Rc::clone(host),
            open: Cell::new(true),
            sets: Cell::new(0),
        }
    }
}

impl Zoomable for &Page {
    fn id(&self) -> i32 {
        self.id
    }

    fn alive(&self) -> bool {
        self.open.get()
    }

    fn level(&self) -> f64 {
        self.host.get()
    }

    fn set_level(&self, level: f64) {
        self.sets.set(self.sets.get() + 1);
        self.host.set(level);
    }
}

// RB-099-34: a panel without the panel runtime (a third party's) zoomed the host
// `rbrowser://ui` on Ctrl + wheel - Chromium tells rBrowser nothing - and every window of the
// shell grew until a page loaded again. The next reading puts the host back to none.
#[test]
fn a_panel_that_zoomed_the_shell_s_host_is_put_back_to_none() {
    let host = Rc::new(Cell::new(0.0));
    let shell = Page::on(1, &host);
    let panels = Page::on(2, &host);
    let mut watched = Vec::new();
    watch(&mut watched, &shell);
    watch(&mut watched, &panels);
    assert_eq!(hold_at_none(&mut watched), 0, "nothing zoomed, nothing set");
    assert_eq!(shell.sets.get() + panels.sets.get(), 0);

    // One wheel notch in the panels window: Chromium's 110 %.
    host.set(0.5);
    assert_eq!(hold_at_none(&mut watched), 1, "one put back takes the host");
    assert_eq!(host.get(), 0.0);
    assert_eq!(hold_at_none(&mut watched), 0, "and stays at none");
}

#[test]
fn a_zoom_out_and_an_unreadable_level_count_as_zoomed() {
    for level in [-0.5, -3.0, 9.0, f64::NAN] {
        let host = Rc::new(Cell::new(level));
        let page = Page::on(1, &host);
        let mut watched = vec![&page];
        assert_eq!(hold_at_none(&mut watched), 1, "{level}");
        assert_eq!(host.get(), 0.0, "{level}");
    }
    let host = Rc::new(Cell::new(-0.0));
    let page = Page::on(1, &host);
    assert_eq!(hold_at_none(&mut vec![&page]), 0, "-0 is none");
}

#[test]
fn a_page_is_watched_once_and_let_go_when_it_closed() {
    let host = Rc::new(Cell::new(0.0));
    let shell = Page::on(1, &host);
    let gallery = Page::on(7, &host);
    let mut watched = Vec::new();
    watch(&mut watched, &shell);
    watch(&mut watched, &shell);
    watch(&mut watched, &gallery);
    assert_eq!(watched.len(), 2, "a page that loads again is one entry");

    gallery.open.set(false);
    host.set(1.0);
    assert_eq!(hold_at_none(&mut watched), 1);
    assert_eq!(gallery.sets.get(), 0, "a closed page is never set");
    assert_eq!(watched.len(), 1, "and goes");
}
