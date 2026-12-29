//! A slanted card. Closed, a narrow one with the cover of the game; open, a wide one with its large picture
//! and its logo. An application that has no picture gets a plain card, in the colour of its icon.

use std::cell::{Cell, OnceCell, RefCell};

use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk::{gdk, gio, glib, graphene, gsk};

use crate::apps::{App, Pictures};
use crate::colour;

/// How far the top of a card leans to the right, compared with its height.
pub const SLANT: f64 = 0.26;
const CORNER: f32 = 22.0;
const BORDER: f32 = 4.0;
const ICON_SIZE: f64 = 128.0;
/// From the edges of an open card to its name or logo.
const MARGIN: f64 = 44.0;
/// Room for the logo, compared with the open card.
const LOGO: (f64, f64) = (0.42, 0.4);

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Card {
        pub name: gtk::Label,
        pub icon: OnceCell<gdk::Paintable>,
        pub colour: Cell<Option<gdk::RGBA>>,
        pub pictures: RefCell<Pictures<gdk::Texture>>,
        /// From 0, closed, to 1.
        pub open: Cell<f64>,
        pub zoom: Cell<f64>,
        /// Width once open: the pictures are laid out for it, not to move while the card opens.
        pub full_width: Cell<f64>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Card {
        const NAME: &'static str = "GameCard";
        type Type = super::Card;
        type ParentType = gtk::Widget;

        fn class_init(class: &mut Self::Class) {
            class.set_css_name("card");
            class.set_accessible_role(gtk::AccessibleRole::Button);
        }
    }

    impl ObjectImpl for Card {
        fn constructed(&self) {
            self.parent_constructed();
            self.name.set_ellipsize(gtk::pango::EllipsizeMode::End);
            self.name.add_css_class("name");
            self.name.set_parent(&*self.obj());
        }

        fn dispose(&self) {
            self.name.unparent();
        }
    }

    impl WidgetImpl for Card {
        fn measure(&self, _: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            (0, 0, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _: i32) {
            let zoom = self.zoom.get();
            let room = (self.full_width.get() / zoom - 2.0 * MARGIN) as i32;
            let (_, natural, _, _) = self.name.measure(gtk::Orientation::Horizontal, -1);
            let w = natural.min(room).max(1);
            let (_, h, _, _) = self.name.measure(gtk::Orientation::Vertical, w);
            let x = (f64::from(width) - f64::from(w) * zoom) / 2.0;
            let y = f64::from(height) - (MARGIN + f64::from(h)) * zoom;
            let corner = graphene::Point::new(x as f32, y as f32);
            let place = gsk::Transform::new().translate(&corner).scale(zoom as f32, zoom as f32);
            self.name.allocate(w, h, -1, Some(place));
        }

        /// The mouse only meets the slanted shape: the corners around it belong to the neighbours.
        fn contains(&self, x: f64, y: f64) -> bool {
            let (width, height) = (f64::from(self.obj().width()), f64::from(self.obj().height()));
            let lean = SLANT * height;
            let left = lean * (1.0 - y / height);
            (0.0..height).contains(&y) && (left..left + width - lean).contains(&x)
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let (width, height) = (self.obj().width() as f32, self.obj().height() as f32);
            let lean = SLANT as f32 * height;
            let zoom = self.zoom.get() as f32;
            let open = self.open.get();
            let bounds = graphene::Rect::new(0.0, 0.0, width, height);
            let shape = gsk::RoundedRect::from_rect(
                graphene::Rect::new(0.0, 0.0, width - lean, height),
                CORNER * zoom,
            );
            let angle = (SLANT as f32).atan().to_degrees();
            let slanted = |draw: &dyn Fn()| {
                snapshot.save();
                snapshot.translate(&graphene::Point::new(lean, 0.0));
                snapshot.transform(Some(&gsk::Transform::new().skew(-angle, 0.0)));
                draw();
                snapshot.restore();
            };
            let shadow = gdk::RGBA::new(0.0, 0.0, 0.0, 0.55);
            slanted(&|| {
                snapshot.append_outset_shadow(&shape, &shadow, 0.0, 6.0 * zoom, 0.0, 22.0 * zoom);
                snapshot.push_rounded_clip(&shape);
                // Upright again: only the shape leans.
                snapshot.transform(Some(&gsk::Transform::new().skew(angle, 0.0)));
                snapshot.translate(&graphene::Point::new(-lean, 0.0));
                self.fill(snapshot, &bounds);
                snapshot.pop();
            });
            if open > 0.0 {
                // From the style sheet: a palette set there is unknown to adw::StyleManager.
                let mut accent = self.obj().color();
                accent.set_alpha(open as f32);
                slanted(&|| snapshot.append_border(&shape, &[BORDER * zoom; 4], &[accent; 4]));
            }
            if self.pictures.borrow().logo.is_none() && open > 0.0 {
                snapshot.push_opacity(open);
                self.obj().snapshot_child(&self.name, snapshot);
                snapshot.pop();
            }
        }
    }

    impl Card {
        fn fill(&self, snapshot: &gtk::Snapshot, bounds: &graphene::Rect) {
            let open = self.open.get();
            let pictures = self.pictures.borrow();
            let colour = self.colour.get().unwrap_or(gdk::RGBA::new(0.2, 0.2, 0.22, 1.0));
            let dark = gdk::RGBA::new(colour.red() * 0.45, colour.green() * 0.45, colour.blue() * 0.45, 1.0);
            let (top, bottom) = (graphene::Point::zero(), graphene::Point::new(0.0, bounds.height()));
            let stops = [gsk::ColorStop::new(0.0, colour), gsk::ColorStop::new(1.0, dark)];
            snapshot.append_linear_gradient(bounds, &top, &bottom, &stops);

            // The picture of an open card keeps its size while the card opens.
            let full = self.full_width.get() as f32 + SLANT as f32 * bounds.height();
            let large = graphene::Rect::new((bounds.width() - full) / 2.0, 0.0, full, bounds.height());
            if let Some(cover) = &pictures.cover {
                covering(snapshot, cover, bounds);
            }
            if let Some(wide) = pictures.wide.as_ref().filter(|_| open > 0.0) {
                snapshot.push_opacity(open);
                covering(snapshot, wide, &large);
                snapshot.pop();
            }
            if pictures.cover.is_none() && pictures.wide.is_none() {
                self.draw_icon(snapshot, bounds);
            } else if open > 0.0 {
                snapshot.push_opacity(open);
                if let Some(logo) = &pictures.logo {
                    // Made for this picture: nothing to add for it to be seen.
                    self.draw_logo(snapshot, logo, bounds);
                } else {
                    let clear = gdk::RGBA::new(0.0, 0.0, 0.0, 0.0);
                    let shade = gdk::RGBA::new(0.0, 0.0, 0.0, 0.7);
                    let stops = [gsk::ColorStop::new(0.45, clear), gsk::ColorStop::new(1.0, shade)];
                    snapshot.append_linear_gradient(bounds, &top, &bottom, &stops);
                }
                snapshot.pop();
            }
        }

        /// In the middle, and a little higher once there is a name under it.
        fn draw_icon(&self, snapshot: &gtk::Snapshot, bounds: &graphene::Rect) {
            let Some(icon) = self.icon.get() else { return };
            let open = self.open.get();
            let size = ICON_SIZE * self.zoom.get() * (1.0 + 0.5 * open);
            let x = (f64::from(bounds.width()) - size) / 2.0;
            let y = (f64::from(bounds.height()) - size) / 2.0 - 24.0 * self.zoom.get() * open;
            snapshot.save();
            snapshot.translate(&graphene::Point::new(x as f32, y as f32));
            icon.snapshot(snapshot.upcast_ref::<gdk::Snapshot>(), size, size);
            snapshot.restore();
        }

        fn draw_logo(&self, snapshot: &gtk::Snapshot, logo: &gdk::Texture, bounds: &graphene::Rect) {
            let height = f64::from(bounds.height());
            let (w, h) = (f64::from(logo.width()), f64::from(logo.height()));
            let scale = (LOGO.0 * self.full_width.get() / w).min(LOGO.1 * height / h);
            let (w, h) = (w * scale, h * scale);
            let x = (f64::from(bounds.width()) - w) / 2.0;
            let y = height - h - MARGIN * self.zoom.get();
            let place = graphene::Rect::new(x as f32, y as f32, w as f32, h as f32);
            snapshot.append_scaled_texture(logo, gsk::ScalingFilter::Trilinear, &place);
        }
    }

    /// Draws a picture over a whole area, cutting what goes past it.
    fn covering(snapshot: &gtk::Snapshot, picture: &gdk::Texture, area: &graphene::Rect) {
        let (w, h) = (picture.width() as f32, picture.height() as f32);
        let scale = (area.width() / w).max(area.height() / h);
        let (w, h) = (w * scale, h * scale);
        let place = graphene::Rect::new(area.x() + (area.width() - w) / 2.0, (area.height() - h) / 2.0, w, h);
        snapshot.append_scaled_texture(picture, gsk::ScalingFilter::Trilinear, &place);
    }
}

glib::wrapper! {
    pub struct Card(ObjectSubclass<imp::Card>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Card {
    pub fn new(app: &App) -> Self {
        let this: Self = glib::Object::new();
        this.update_property(&[gtk::accessible::Property::Label(&app.name)]);
        let imp = this.imp();
        imp.name.set_label(&app.name);
        let files = app.pictures();
        if files.cover.is_none() && files.wide.is_none() {
            let icon = app.icon_paintable(ICON_SIZE as i32 * 2, &this.display());
            imp.colour.set(colour::of(&icon));
            let _ = imp.icon.set(icon);
        }
        // Reading them takes a while: elsewhere, not to delay the window.
        glib::spawn_future_local(glib::clone!(
            #[weak]
            this,
            async move {
                let read = |file: Option<std::path::PathBuf>| {
                    gio::spawn_blocking(move || file.and_then(|file| gdk::Texture::from_filename(file).ok()))
                };
                let (cover, wide, logo) = (read(files.cover), read(files.wide), read(files.logo));
                let pictures = Pictures {
                    cover: cover.await.ok().flatten(),
                    wide: wide.await.ok().flatten(),
                    logo: logo.await.ok().flatten(),
                };
                this.imp().pictures.replace(pictures);
                this.queue_draw();
            }
        ));
        this
    }

    /// Opens the card more or less, for a carousel at this zoom.
    pub fn set_shape(&self, open: f64, full_width: f64, zoom: f64) {
        let imp = self.imp();
        imp.open.set(open);
        imp.full_width.set(full_width);
        imp.zoom.set(zoom);
        self.queue_draw();
    }
}
