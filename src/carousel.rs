//! The carousel itself: a row of tiles in a loop, the selected one in the centre.

use std::cell::{Cell, OnceCell, RefCell};

use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk::{glib, graphene, gsk};

use crate::apps::App;
use crate::layout;

const ICON_SIZE: i32 = 208;
const DURATION_MS: u32 = 220;

type OnPick = Box<dyn Fn(&App)>;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Carousel {
        pub apps: RefCell<Vec<App>>,
        pub tiles: RefCell<Vec<gtk::Button>>,
        /// Selected tile, not brought back within the loop so that the animation takes the right way.
        pub target: Cell<i64>,
        /// Position on screen, on its way to the target.
        pub position: Cell<f64>,
        pub animation: OnceCell<adw::TimedAnimation>,
        pub on_pick: OnceCell<OnPick>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Carousel {
        const NAME: &'static str = "GameCarousel";
        type Type = super::Carousel;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Carousel {
        fn dispose(&self) {
            for tile in self.tiles.take() {
                tile.unparent();
            }
        }
    }

    impl WidgetImpl for Carousel {
        fn measure(&self, _: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            (0, 0, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _: i32) {
            let tiles = self.tiles.borrow();
            for (index, tile) in tiles.iter().enumerate() {
                let (_, w, _, _) = tile.measure(gtk::Orientation::Horizontal, -1);
                let (_, h, _, _) = tile.measure(gtk::Orientation::Vertical, w);
                let place = layout::place(index, tiles.len(), self.position.get(), width.into(), w.into());
                let corner = graphene::Point::new(
                    (f64::from(width) / 2.0 + place.x - f64::from(w) * place.scale / 2.0) as f32,
                    ((f64::from(height) - f64::from(h) * place.scale) / 2.0) as f32,
                );
                let scale = place.scale as f32;
                tile.set_opacity(place.opacity);
                tile.allocate(w, h, -1, Some(gsk::Transform::new().translate(&corner).scale(scale, scale)));
            }
        }
    }
}

glib::wrapper! {
    pub struct Carousel(ObjectSubclass<imp::Carousel>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Carousel {
    /// `on_pick` is called when a tile is clicked.
    pub fn new(on_pick: impl Fn(&App) + 'static) -> Self {
        let this: Self = glib::Object::builder().property("hexpand", true).property("vexpand", true).build();
        this.set_overflow(gtk::Overflow::Hidden);
        let imp = this.imp();
        let _ = imp.on_pick.set(Box::new(on_pick));
        let target = adw::CallbackAnimationTarget::new(glib::clone!(
            #[weak]
            this,
            move |position| this.move_to(position)
        ));
        let animation = adw::TimedAnimation::new(&this, 0.0, 0.0, DURATION_MS, target);
        animation.set_easing(adw::Easing::EaseOutCubic);
        let _ = imp.animation.set(animation);
        this
    }

    /// Shows these applications, keeping the selected one if it is still there.
    pub fn show(&self, apps: Vec<App>) {
        let imp = self.imp();
        let selected = self.selected().and_then(|before| apps.iter().position(|app| app.id == before.id));
        self.animation().pause();
        for tile in imp.tiles.take() {
            tile.unparent();
        }
        let tiles = apps.iter().map(|app| self.tile(app)).collect();
        imp.tiles.replace(tiles);
        imp.apps.replace(apps);
        let selected = selected.unwrap_or(0);
        imp.target.set(selected as i64);
        self.move_to(selected as f64);
    }

    pub fn selected(&self) -> Option<App> {
        let apps = self.imp().apps.borrow();
        let index = self.imp().target.get().checked_rem_euclid(apps.len() as i64)?;
        apps.get(index as usize).cloned()
    }

    /// Selects the tile `steps` further to the right (to the left if negative).
    pub fn turn(&self, steps: i64) {
        let imp = self.imp();
        if imp.apps.borrow().len() < 2 {
            return;
        }
        imp.target.set(imp.target.get() + steps);
        let animation = self.animation();
        animation.pause();
        animation.set_value_from(imp.position.get());
        animation.set_value_to(imp.target.get() as f64);
        animation.play();
    }

    fn animation(&self) -> &adw::TimedAnimation {
        self.imp().animation.get().expect("set in new()")
    }

    fn move_to(&self, position: f64) {
        self.imp().position.set(position);
        self.queue_allocate();
    }

    fn tile(&self, app: &App) -> gtk::Button {
        let name = gtk::Label::builder()
            .label(&app.name)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .max_width_chars(24)
            .build();
        let content = gtk::Box::new(gtk::Orientation::Vertical, 18);
        content.append(&app.icon(ICON_SIZE));
        content.append(&name);
        let tile = gtk::Button::builder().child(&content).css_classes(["tile"]).focusable(false).build();
        tile.connect_clicked(glib::clone!(
            #[weak(rename_to = this)]
            self,
            #[strong]
            app,
            move |_| {
                if let Some(on_pick) = this.imp().on_pick.get() {
                    on_pick(&app);
                }
            }
        ));
        tile.set_parent(self);
        tile
    }
}
