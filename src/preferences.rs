//! The preferences: what to show, how to launch it, other applications to add.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use crate::apps::App;
use crate::i18n::T;
use crate::window::State;

const ROW_ICON: i32 = 32;

pub fn open(state: &Rc<State>) {
    let launchers: Vec<_> = state.apps.iter().filter(|app| app.is_launcher()).collect();
    let games: Vec<_> = state.apps.iter().filter(|app| app.is_game() && !app.is_launcher()).collect();
    let added: Vec<_> = state.apps.iter().filter(|app| is_added(app, state)).collect();
    let several_ways: Vec<_> =
        [&launchers, &games, &added].into_iter().flatten().filter(|app| !app.actions().is_empty()).collect();

    let sizes = [launchers.len(), games.len(), added.len(), several_ways.len()];
    let dialog = adw::PreferencesDialog::builder()
        .title(T.preferences)
        .content_height(height(&sizes).min(state.window.height()))
        .build();
    let page = adw::PreferencesPage::new();
    dialog.add(&page);

    let first = [
        switches(state, &page, T.launchers, &launchers),
        switches(state, &page, T.other_games, &games),
        switches(state, &page, T.added, &added),
    ]
    .into_iter()
    .flatten()
    .next();

    let add = adw::ButtonRow::builder().title(T.add).start_icon_name("list-add-symbolic").build();
    add.connect_activated(glib::clone!(
        #[weak]
        dialog,
        #[strong]
        state,
        move |_| dialog.push_subpage(&chooser(&state, &dialog))
    ));
    let group = adw::PreferencesGroup::new();
    group.add(&add);
    page.add(&group);

    if !several_ways.is_empty() {
        let group = adw::PreferencesGroup::builder().title(T.when_launched).build();
        for app in several_ways {
            group.add(&ways_to_launch(state, app));
        }
        page.add(&group);
    }

    dialog.present(Some(&state.window));
    first.map_or_else(|| add.grab_focus(), |row| row.grab_focus());
}

/// Height showing every row without scrolling: titled groups of these sizes, and the "add" button.
fn height(groups: &[usize]) -> i32 {
    const MARGINS_AND_BUTTON: usize = 200;
    const GROUP_TITLE: usize = 56;
    const ROW: usize = 56;
    let titles = groups.iter().filter(|rows| **rows > 0).count();
    (MARGINS_AND_BUTTON + GROUP_TITLE * titles + ROW * groups.iter().sum::<usize>()) as i32
}

/// Neither a launcher nor a game: there because the user asked for it.
fn is_added(app: &App, state: &State) -> bool {
    !app.is_launcher() && !app.is_game() && app.is_shown(&state.config)
}

/// A group of "shown or not" rows; returns the first one, if any.
fn switches(
    state: &Rc<State>,
    page: &adw::PreferencesPage,
    title: &str,
    apps: &[&App],
) -> Option<adw::SwitchRow> {
    let group = adw::PreferencesGroup::builder().title(title).build();
    let mut first = None;
    for app in apps {
        let row = adw::SwitchRow::builder()
            .title(glib::markup_escape_text(&app.name))
            .active(app.is_shown(&state.config))
            .build();
        row.add_prefix(&app.icon(ROW_ICON));
        row.connect_active_notify(glib::clone!(
            #[strong]
            state,
            #[strong(rename_to = id)]
            app.id,
            move |row| {
                state.report(T.save_failed, state.config.set_visible(&id, row.is_active()));
                state.refresh();
            }
        ));
        group.add(&row);
        first.get_or_insert(row);
    }
    if first.is_some() {
        page.add(&group);
    }
    first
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
        .title(glib::markup_escape_text(&app.name))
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
fn chooser(state: &Rc<State>, dialog: &adw::PreferencesDialog) -> adw::NavigationPage {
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
        let row =
            adw::ActionRow::builder().title(glib::markup_escape_text(&app.name)).activatable(true).build();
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
        state,
        move |_, row| {
            let app = &candidates[row.index() as usize];
            if state.report(T.save_failed, state.config.set_visible(&app.id, true)) {
                state.refresh();
                // Opened again to list the newcomer.
                dialog.force_close();
                open(&state);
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
    let page = adw::NavigationPage::builder().title(T.add.trim_end_matches('…')).child(&view).build();
    page.connect_shown(move |_| {
        search.grab_focus();
    });
    page
}
