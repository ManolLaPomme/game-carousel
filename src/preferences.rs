//! The preferences: what to show and in which order, how to launch it, other applications to add.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};

use crate::apps::{self, App};
use crate::config::Style;
use crate::i18n::T;
use crate::window::State;

const ROW_ICON: i32 = 32;

/// The groups of the main page, filled again after each change.
struct Page {
    state: Rc<State>,
    shown: adw::PreferencesGroup,
    hidden: adw::PreferencesGroup,
    launch: adw::PreferencesGroup,
    rows: RefCell<Vec<(adw::PreferencesGroup, adw::PreferencesRow)>>,
}

pub fn open(state: &Rc<State>) {
    let page = Rc::new(Page {
        state: state.clone(),
        shown: adw::PreferencesGroup::builder().title(T.shown).description(T.shown_help).build(),
        hidden: adw::PreferencesGroup::builder().title(T.hidden).description(T.hidden_help).build(),
        launch: adw::PreferencesGroup::builder().title(T.when_launched).build(),
        rows: RefCell::default(),
    });
    page.fill(0);

    let dialog = adw::PreferencesDialog::builder().title(T.preferences).build();
    let add = adw::ButtonRow::builder().title(T.add).start_icon_name("list-add-symbolic").build();
    add.connect_activated(glib::clone!(
        #[weak]
        dialog,
        #[strong]
        page,
        move |_| dialog.push_subpage(&chooser(&page, &dialog))
    ));
    let adding = adw::PreferencesGroup::new();
    adding.add(&add);
    let content = adw::PreferencesPage::new();
    let appearance = adw::PreferencesGroup::builder().title(T.appearance).build();
    appearance.add(&style(state));
    appearance.add(&blur(state));
    for group in [&page.shown, &page.hidden, &adding, &page.launch, &appearance] {
        content.add(group);
    }
    dialog.add(&content);
    let rows = page.rows.borrow().len();
    dialog.set_content_height(height(rows).min(state.window.height()));
    dialog.present(Some(&state.window));
    page.focus(0);
    if rows == 0 {
        add.grab_focus();
    }
}

fn style(state: &Rc<State>) -> adw::ComboRow {
    let names = Style::ALL.map(|style| match style {
        Style::Cards => T.cards,
        Style::Icons => T.icons,
    });
    let current = Style::ALL.iter().position(|style| *style == state.config.style()).unwrap_or(0);
    let row = adw::ComboRow::builder()
        .title(T.style)
        .model(&gtk::StringList::new(&names))
        .selected(current as u32)
        .build();
    row.connect_selected_notify(glib::clone!(
        #[strong]
        state,
        move |row| {
            let Some(style) = Style::ALL.get(row.selected() as usize) else { return };
            state.report(T.save_failed, state.config.set_style(*style));
            state.refresh();
        }
    ));
    row
}

fn blur(state: &Rc<State>) -> adw::SwitchRow {
    let row =
        adw::SwitchRow::builder().title(T.blur).subtitle(T.blur_help).active(state.config.blur()).build();
    row.connect_active_notify(glib::clone!(
        #[strong]
        state,
        move |row| {
            state.report(T.save_failed, state.config.set_blur(row.is_active()));
            state.refresh();
        }
    ));
    row
}

/// Height showing this many rows without scrolling.
fn height(rows: usize) -> i32 {
    const TITLES_AND_BUTTON: usize = 616;
    const ROW: usize = 56;
    (TITLES_AND_BUTTON + ROW * rows) as i32
}

impl Page {
    /// Lists the applications, and gives the focus back to the row at this place.
    fn fill(self: &Rc<Self>, focus: usize) {
        for (group, row) in self.rows.take() {
            group.remove(&row);
        }
        let state = &self.state;
        let shown = apps::shown(&state.apps, &state.config);
        for app in &shown {
            self.add(&self.shown, self.switch(app, true));
        }
        for app in &state.apps {
            if (app.is_launcher() || app.is_game()) && !app.is_shown(&state.config) {
                self.add(&self.hidden, self.switch(app, false));
            }
        }
        for app in shown.iter().filter(|app| !app.actions().is_empty()) {
            self.add(&self.launch, ways_to_launch(state, app));
        }
        for group in [&self.shown, &self.hidden, &self.launch] {
            group.set_visible(self.rows.borrow().iter().any(|(owner, _)| owner == group));
        }
        self.focus(focus);
    }

    fn add(&self, group: &adw::PreferencesGroup, row: impl IsA<gtk::Widget> + IsA<adw::PreferencesRow>) {
        group.add(&row);
        self.rows.borrow_mut().push((group.clone(), row.upcast()));
    }

    /// Gives the focus to the row at this place, or to the last one.
    fn focus(&self, place: usize) {
        let rows = self.rows.borrow();
        if let Some((_, row)) = rows.get(place).or(rows.last()) {
            row.grab_focus();
        }
    }

    fn switch(self: &Rc<Self>, app: &App, shown: bool) -> adw::SwitchRow {
        // A name is not markup: it may contain "&" or "<".
        let row = adw::SwitchRow::builder().use_markup(false).title(&app.name).active(shown).build();
        row.add_prefix(&app.icon(ROW_ICON));
        if shown {
            row.add_prefix(&gtk::Image::from_icon_name("list-drag-handle-symbolic"));
            self.make_movable(&row, &app.id);
        }
        row.connect_active_notify(glib::clone!(
            #[strong(rename_to = page)]
            self,
            #[strong(rename_to = id)]
            app.id,
            move |row| {
                let place = page.rows.borrow().iter().position(|(_, other)| other == row).unwrap_or(0);
                page.show(&id, row.is_active());
                // The row is on its way: let GTK finish with it before replacing it.
                let page = page.clone();
                glib::idle_add_local_once(move || page.fill(place));
            }
        ));
        row
    }

    /// Shows an application, at the end, or hides it.
    fn show(&self, id: &str, visible: bool) -> bool {
        let state = &self.state;
        let shown = apps::shown(&state.apps, &state.config);
        let mut order: Vec<_> =
            shown.iter().map(|app| app.id.as_str()).filter(|other| *other != id).collect();
        if visible {
            order.push(id);
        }
        let saved = state.config.set_order(&order).and_then(|()| state.config.set_visible(id, visible));
        state.refresh();
        state.report(T.save_failed, saved)
    }

    /// Puts an application at this place among those shown.
    fn move_to(self: &Rc<Self>, id: &str, place: usize) {
        let state = &self.state;
        let shown = apps::shown(&state.apps, &state.config);
        let mut order: Vec<_> =
            shown.iter().map(|app| app.id.as_str()).filter(|other| *other != id).collect();
        if place > order.len() {
            return;
        }
        order.insert(place, id);
        state.report(T.save_failed, state.config.set_order(&order));
        state.refresh();
        self.fill(place);
    }

    fn make_movable(self: &Rc<Self>, row: &adw::SwitchRow, id: &str) {
        let place = self.rows.borrow().len();
        let drag = gtk::DragSource::builder()
            .actions(gdk::DragAction::MOVE)
            .content(&gdk::ContentProvider::for_value(&id.to_value()))
            .build();
        drag.connect_drag_begin(glib::clone!(
            #[weak]
            row,
            move |drag, _| drag.set_icon(Some(&gtk::WidgetPaintable::new(Some(&row))), 24, 24)
        ));
        row.add_controller(drag);

        // Dropping a row on another one gives it its place.
        let drop = gtk::DropTarget::new(glib::Type::STRING, gdk::DragAction::MOVE);
        drop.connect_drop(glib::clone!(
            #[strong(rename_to = page)]
            self,
            move |_, moved, _, _| {
                let Ok(moved) = moved.get::<String>() else { return false };
                // The drag is not over yet: let GTK finish with the rows before replacing them.
                let page = page.clone();
                glib::idle_add_local_once(move || page.move_to(&moved, place));
                true
            }
        ));
        row.add_controller(drop);

        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_key_pressed(glib::clone!(
            #[strong(rename_to = page)]
            self,
            #[to_owned]
            id,
            move |_, key, _, modifiers| {
                let to = match key {
                    _ if !modifiers.contains(gdk::ModifierType::ALT_MASK) => None,
                    gdk::Key::Up => place.checked_sub(1),
                    gdk::Key::Down => Some(place + 1),
                    _ => None,
                };
                let Some(to) = to else { return glib::Propagation::Proceed };
                page.move_to(&id, to);
                glib::Propagation::Stop
            }
        ));
        row.add_controller(keys);
    }
}

/// The choice between the ways to start that an application declares.
fn ways_to_launch(state: &Rc<State>, app: &App) -> adw::ComboRow {
    let actions = app.actions();
    let names: Vec<_> =
        std::iter::once(T.open_normally).chain(actions.iter().map(|(_, name)| name.as_str())).collect();
    let current = state.config.action(&app.id);
    let selected =
        actions.iter().position(|(id, _)| Some(id) == current.as_ref()).map_or(0, |index| index + 1);
    let row = adw::ComboRow::builder()
        .use_markup(false)
        .title(&app.name)
        .model(&gtk::StringList::new(&names))
        .selected(selected as u32)
        .build();
    row.add_prefix(&app.icon(ROW_ICON));
    row.connect_selected_notify(glib::clone!(
        #[strong]
        state,
        #[strong(rename_to = app_id)]
        app.id,
        move |row| {
            let action = (row.selected() as usize).checked_sub(1).and_then(|index| actions.get(index));
            state.report(T.save_failed, state.config.set_action(&app_id, action.map(|(id, _)| id.as_str())));
        }
    ));
    row
}

/// The page to add any other installed application: type, go down, press Enter.
fn chooser(page: &Rc<Page>, dialog: &adw::PreferencesDialog) -> adw::NavigationPage {
    let state = &page.state;
    let search = gtk::SearchEntry::builder().placeholder_text(T.search).hexpand(true).build();
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .valign(gtk::Align::Start)
        .build();
    let candidates: Vec<App> = state
        .apps
        .iter()
        .filter(|app| !app.is_launcher() && !app.is_game() && !app.is_shown(&state.config))
        .cloned()
        .collect();
    for app in &candidates {
        let row = adw::ActionRow::builder().use_markup(false).title(&app.name).activatable(true).build();
        row.add_prefix(&app.icon(ROW_ICON));
        list.append(&row);
    }
    let names: Vec<_> = candidates.iter().map(|app| app.name.to_lowercase()).collect();
    list.set_filter_func(glib::clone!(
        #[weak]
        search,
        #[upgrade_or]
        true,
        move |row| names[row.index() as usize].contains(&search.text().trim().to_lowercase())
    ));
    search.connect_search_changed(glib::clone!(
        #[weak]
        list,
        move |_| list.invalidate_filter()
    ));
    // Enter in the search field picks the first match.
    search.connect_activate(glib::clone!(
        #[weak]
        list,
        move |search| {
            let wanted = search.text().trim().to_lowercase();
            let mut index = 0;
            while let Some(row) = list.row_at_index(index) {
                if row.is_child_visible() && !wanted.is_empty() {
                    row.emit_activate();
                    return;
                }
                index += 1;
            }
        }
    ));
    search.connect_stop_search(glib::clone!(
        #[weak]
        dialog,
        move |_| {
            dialog.pop_subpage();
        }
    ));
    list.connect_row_activated(glib::clone!(
        #[weak]
        dialog,
        #[strong]
        page,
        move |_, row| {
            let app = &candidates[row.index() as usize];
            if page.show(&app.id, true) {
                dialog.pop_subpage();
                // The newcomer is the last one shown.
                page.fill(apps::shown(&page.state.apps, &page.state.config).len() - 1);
            }
        }
    ));

    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(18)
        .margin_top(12)
        .margin_bottom(24)
        .margin_start(12)
        .margin_end(12)
        .build();
    content.append(&search);
    content.append(&list);
    let scrolled = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&adw::Clamp::builder().child(&content).build())
        .build();
    let view = adw::ToolbarView::builder().content(&scrolled).build();
    view.add_top_bar(&adw::HeaderBar::new());
    let subpage = adw::NavigationPage::builder().title(T.add.trim_end_matches('…')).child(&view).build();
    subpage.connect_shown(move |_| {
        search.grab_focus();
    });
    subpage
}
