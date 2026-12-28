//! The carousel itself: a row of tiles, the selected one in the centre.

use std::cell::{Cell, OnceCell, RefCell};

use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk::{glib, graphene, gsk};

use crate::apps::App;
use crate::card::{Card, SLANT};
use crate::config::Style;
use crate::layout::{self, Cards, Layout};

const ICON_SIZE: i32 = 208;
/// From the top of a tile to the centre of its icon: its padding (see style.css) and half the icon.
const ICON_CENTRE: f64 = 20.0 + ICON_SIZE as f64 / 2.0;
const DURATION_MS: u32 = 220;
/// Cards have further to go.
const CARDS_DURATION_MS: u32 = 320;

type OnPick = Box<dyn Fn(&App)>;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Carousel {
        pub apps: RefCell<Vec<App>>,
        pub tiles: RefCell<Vec<gtk::Widget>>,
        pub style: Cell<Style>,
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
            let (width, height) = (f64::from(width), f64::from(height));
            match self.style.get() {
                Style::Cards => self.allocate_cards(width, height),
                Style::Icons => self.allocate_icons(width, height),
            }
        }
    }

    impl Carousel {
        fn allocate_cards(&self, width: f64, height: f64) {
            let tiles = self.tiles.borrow();
            let cards = Cards::new(tiles.len().max(1), width, height);
            let lean = SLANT * cards.height;
            for (index, tile) in tiles.iter().enumerate() {
                let place = cards.place(index, self.position.get());
                tile.set_child_visible(place.opacity > 0.0);
                if place.opacity == 0.0 {
                    continue;
                }
                let card = tile.downcast_ref::<Card>().expect("cards in this style");
                card.set_shape(place.open, cards.open, cards.zoom);
                card.set_opacity(place.opacity);
                // GTK wants it asked, though a card takes the size it is given.
                card.measure(gtk::Orientation::Horizontal, -1);
                let left = width / 2.0 + place.x - (place.width + lean) / 2.0;
                let corner = graphene::Point::new(left as f32, ((height - cards.height) / 2.0) as f32);
                let (w, h) = ((place.width + lean).round() as i32, cards.height.round() as i32);
                card.allocate(w, h, -1, Some(gsk::Transform::new().translate(&corner)));
            }
        }

        fn allocate_icons(&self, width: f64, height: f64) {
            let tiles = self.tiles.borrow();
            let layout = Layout::new(tiles.len().max(1), width, height);
            for (index, tile) in tiles.iter().enumerate() {
                let (_, natural, _, _) = tile.measure(gtk::Orientation::Horizontal, -1);
                let w = natural.min(layout::MAX_TILE_WIDTH as i32);
                let place = layout.place(index, self.position.get());
                let left = width / 2.0 + place.x - f64::from(w) * place.scale / 2.0;
                let visible = left < width && left + f64::from(w) * place.scale > 0.0;
                tile.set_child_visible(visible);
                if !visible {
                    continue;
                }
                let (_, h, _, _) = tile.measure(gtk::Orientation::Vertical, w);
                // Icons are aligned, whatever the number of lines of the names.
                let top = height / 2.0 - ICON_CENTRE * place.scale;
                let corner = graphene::Point::new(left as f32, top as f32);
                let scale = place.scale as f32;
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
    pub fn show(&self, apps: Vec<App>, style: Style) {
        let imp = self.imp();
        let selected = self.selected().and_then(|before| apps.iter().position(|app| app.id == before.id));
        self.animation().pause();
        for tile in imp.tiles.take() {
            tile.unparent();
        }
        imp.style.set(style);
        let tiles = apps
            .iter()
            .map(|app| match style {
                Style::Cards => self.card(app),
                Style::Icons => self.icon(app),
            })
            .collect();
        self.animation().set_duration(match style {
            Style::Cards => CARDS_DURATION_MS,
            Style::Icons => DURATION_MS,
        });
        imp.tiles.replace(tiles);
        imp.apps.replace(apps);
        let selected = selected.unwrap_or(0);
        self.jump_to(selected);
    }

    /// Selects this application, if it is there, without any animation.
    pub fn select(&self, id: &str) {
        let index = self.imp().apps.borrow().iter().position(|app| app.id == id);
        if let Some(index) = index {
            self.jump_to(index);
        }
    }

    fn jump_to(&self, index: usize) {
        self.imp().target.set(index as i64);
        self.move_to(index as f64);
    }

    pub fn selected(&self) -> Option<App> {
        let apps = self.imp().apps.borrow();
        let index = self.imp().target.get().checked_rem_euclid(apps.len() as i64)?;
        apps.get(index as usize).cloned()
    }

    /// Selects the tile `steps` further to the right (to the left if negative).
    pub fn turn(&self, steps: i64) {
        let imp = self.imp();
        let count = imp.apps.borrow().len();
        if count < 2 {
            return;
        }
        let (width, height) = (self.width().into(), self.height().into());
        let loops = match imp.style.get() {
            Style::Cards => Cards::new(count, width, height).loops,
            Style::Icons => Layout::new(count, width, height).loops,
        };
        if !loops && imp.target.get() != imp.target.get().rem_euclid(count as i64) {
            // It was a loop until the screen changed.
            self.jump_to(imp.target.get().rem_euclid(count as i64) as usize);
        }
        imp.target.set(layout::after(imp.target.get(), steps, count, loops));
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

    fn card(&self, app: &App) -> gtk::Widget {
        let card = Card::new(app);
        let click = gtk::GestureClick::new();
        // Not a click next to the cards, which closes the carousel.
        click.connect_pressed(|click, _, _, _| {
            click.set_state(gtk::EventSequenceState::Claimed);
        });
        click.connect_released(glib::clone!(
            #[weak(rename_to = this)]
            self,
            #[strong]
            app,
            move |click, _, x, y| {
                if click.widget().is_some_and(|card| card.contains(x, y))
                    && let Some(on_pick) = this.imp().on_pick.get()
                {
                    on_pick(&app);
                }
            }
        ));
        card.add_controller(click);
        card.set_parent(self);
        card.upcast()
    }

    fn icon(&self, app: &App) -> gtk::Widget {
        let name = gtk::Label::builder()
            .label(&app.name)
            .wrap(true)
            .lines(3)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .justify(gtk::Justification::Center)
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
        tile.upcast()
    }
}
