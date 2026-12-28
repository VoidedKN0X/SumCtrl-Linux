// SPDX-License-Identifier: GPL-3.0-only
//! The calculator's big line (CalcScreen.kt's Display text): a label that draws the typing cursor
//! in the accent colour, turns a tap into a character offset, and can turn itself upside down
//! (the easter egg for 80085 and 5318008).

use std::cell::{Cell, RefCell};

use gtk::glib;
use gtk::graphene;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Readout {
        pub label: RefCell<Option<gtk::Label>>,
        /// Where to draw the cursor, as a character offset in the label's text.
        pub cursor: Cell<Option<usize>>,
        /// Rotation in degrees.
        pub angle: Cell<f64>,
        pub cursor_color: Cell<Option<gtk::gdk::RGBA>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Readout {
        const NAME: &'static str = "SumCtrlReadout";
        type Type = super::Readout;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_layout_manager_type::<gtk::BinLayout>();
        }
    }

    impl ObjectImpl for Readout {
        fn dispose(&self) {
            if let Some(l) = self.label.take() {
                l.unparent();
            }
        }
    }

    impl WidgetImpl for Readout {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let w = self.obj();
            let Some(label) = self.label.borrow().clone() else { return };
            let (wd, ht) = (w.width() as f32, w.height() as f32);
            let angle = self.angle.get();
            if angle != 0.0 {
                snapshot.save();
                snapshot.translate(&graphene::Point::new(wd / 2.0, ht / 2.0));
                snapshot.rotate(angle as f32);
                snapshot.translate(&graphene::Point::new(-wd / 2.0, -ht / 2.0));
            }
            w.snapshot_child(&label, snapshot);
            if let Some(off) = self.cursor.get() {
                let text = label.text();
                let idx = text.char_indices().nth(off).map(|(i, _)| i).unwrap_or(text.len());
                let layout = label.layout();
                let (strong, _) = layout.cursor_pos(idx as i32);
                let (lx, ly) = label.layout_offsets();
                let origin = label.compute_point(&*w, &graphene::Point::new(0.0, 0.0)).unwrap_or(graphene::Point::new(0.0, 0.0));
                let s = gtk::pango::SCALE as f32;
                let x = origin.x() + lx as f32 + strong.x() as f32 / s;
                let y = origin.y() + ly as f32 + strong.y() as f32 / s;
                let h = strong.height() as f32 / s;
                let color = self.cursor_color.get().unwrap_or(gtk::gdk::RGBA::new(0.655, 0.545, 0.98, 1.0));
                snapshot.append_color(&color, &graphene::Rect::new(x - 1.5, y, 3.0, h));
            }
            if angle != 0.0 {
                snapshot.restore();
            }
        }
    }
}

glib::wrapper! {
    pub struct Readout(ObjectSubclass<imp::Readout>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Readout {
    pub fn new() -> Self {
        let r: Readout = glib::Object::new();
        // (Too long for four lines: the end, where you type, stays visible.)
        let label = gtk::Label::builder().xalign(1.0).justify(gtk::Justification::Right).wrap(true).wrap_mode(gtk::pango::WrapMode::Char).lines(4).ellipsize(gtk::pango::EllipsizeMode::Start).build();
        label.add_css_class("readout");
        label.set_parent(&r);
        r.imp().label.replace(Some(label));
        r
    }

    pub fn label(&self) -> gtk::Label {
        self.imp().label.borrow().clone().expect("label")
    }

    pub fn set_cursor(&self, offset: Option<usize>, color: gtk::gdk::RGBA) {
        self.imp().cursor.set(offset);
        self.imp().cursor_color.set(Some(color));
        self.queue_draw();
    }

    pub fn angle(&self) -> f64 {
        self.imp().angle.get()
    }

    pub fn set_angle(&self, a: f64) {
        self.imp().angle.set(a);
        self.queue_draw();
    }

    /// The character offset nearest to a point in this widget's coordinates.
    pub fn offset_at(&self, x: f64, y: f64) -> usize {
        let label = self.label();
        let Some(p) = self.compute_point(&label, &graphene::Point::new(x as f32, y as f32)) else { return 0 };
        let (lx, ly) = label.layout_offsets();
        let s = gtk::pango::SCALE as f64;
        let layout = label.layout();
        let (_, idx, trailing) = layout.xy_to_index(((p.x() as f64 - lx as f64) * s) as i32, ((p.y() as f64 - ly as f64) * s) as i32);
        let text = label.text();
        let idx = (idx.max(0) as usize).min(text.len());
        text[..idx].chars().count() + trailing.max(0) as usize
    }
}
