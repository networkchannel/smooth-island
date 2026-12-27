//! Start and search are one panel: typing turns the first into the second.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::apps::{App, Kind as Category};
use std::collections::{BTreeMap, HashSet};

const PAD: f32 = 18.0;
const COLS: usize = 6;
const TILE: f32 = 86.0;
pub const ROWS: usize = 7;
const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;

/// What is pinned in Start: the user's choice, or else the taskbar's pins.
pub fn pinned(st: &State) -> &[String] {
    st.cfg.bar.start_pins.as_deref().unwrap_or_else(|| st.pins())
}

const FILTERS: f32 = 48.0;
const ENTRY: f32 = 44.0;
/// Two pinned tiles are as wide as one entry, so that both grids share their lines.
const COLUMNS: usize = 3;
/// Rows of a category next to the others. The rest is a click away.
const FEW: usize = 3;
const FILE: f32 = 44.0;

/// How tall a category is inside: a few apps get the big tiles of the pinned ones.
fn inside(focused: bool, len: usize) -> f32 {
    if big(focused, len) {
        len.div_ceil(COLS) as f32 * TILE
    } else {
        let rows = len.div_ceil(COLUMNS);
        let shown = if focused { rows } else { rows.min(FEW) };
        shown as f32 * ENTRY
    }
}
fn big(focused: bool, len: usize) -> bool {
    focused && len <= COLS * 3
}

fn listed(st: &State) -> &[App] {
    if st.cfg.search.all_apps {
        &st.apps
    } else {
        &[]
    }
}

/// An uninstall can empty the active category while Start is open.
pub fn category(st: &State) -> Option<Category> {
    st.category.filter(|kind| listed(st).iter().any(|a| a.kind == *kind))
}

fn label(kind: Category) -> (&'static str, char) {
    match kind {
        Category::Game => (tr("Games"), '\u{E7FC}'),
        Category::App => (tr("Apps"), g::APPS),
        Category::Shortcut => (tr("Shortcuts"), g::LINK),
        Category::Tool => (tr("Tools"), g::SETTINGS),
        Category::Other => (tr("Other"), g::FOLDER),
    }
}

/// Keep alphabetic order from the worker. Pins belong in a focused category,
/// but appear only once in the overview. Keep empty groups for the filter bar.
fn groups(st: &State) -> BTreeMap<Category, Vec<&App>> {
    let selected = category(st);
    let pins: HashSet<_> = pinned(st).iter().collect();
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for app in listed(st) {
        let group = groups.entry(app.kind).or_default();
        if selected.map_or_else(|| !pins.contains(&app.id), |kind| kind == app.kind) {
            group.push(app);
        }
    }
    groups
}

fn home_height(st: &State, max_rows: usize) -> f32 {
    let pins = pinned(st).len().div_ceil(COLS).clamp(1, max_rows);
    let files = recent(st).div_ceil(2);
    SECTION + pins as f32 * TILE + GAP + if files > 0 { SECTION + files as f32 * FILE + GAP } else { 0.0 }
}

fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        let list = (st.results.len().min(ROWS) as f32 * ROW).max(CARD + 3.0 * LINE);
        // Enough for any of them, so that it stays as it is while going through the list.
        let list = st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE).fold(list, f32::max);
        return (800.0f32.min(ctx.w - 24.0), PAD + 48.0 + 12.0 + list + 12.0 + 20.0 + PAD);
    }
    // A stable panel height keeps the tabs under the pointer while switching.
    let catalog = if listed(st).is_empty() { 0.0 } else { FILTERS + SECTION + FEW as f32 * ENTRY };
    let list = home_height(st, 3) + catalog;
    (640.0, (PAD + 48.0 + 12.0 + list + 10.0 + 40.0 + PAD).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let top = a.cut_top(48.0);
    ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
    a.cut_top(12.0);
    if searching(st) {
        return results(ui, a);
    }
    let mut foot = a.cut_bottom(40.0);
    a.cut_bottom(10.0);
    let groups = groups(st);
    let selected = category(st);
    if !groups.is_empty() {
        let mut tabs = vec![(tr("All").into(), selected.is_none(), Act::Category(None))];
        for &kind in groups.keys() {
            tabs.push((label(kind).0.into(), selected == Some(kind), Act::Category(Some(kind))));
        }
        ui.segments(a.cut_top(38.0), &tabs);
        a.cut_top(FILTERS - 38.0);
    }
    let mut list = if selected.is_none() { home_height(st, usize::MAX) } else { 0.0 };
    for group in groups.values().filter(|v| !v.is_empty()) {
        list += SECTION + inside(selected.is_some(), group.len()) + GAP;
    }
    list -= GAP;
    ui.out.body = Some((a, list));

    let me = foot.cut_left(260.0);
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    ui.p.fill(pic, 15.0, c.accent);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
    ui.center(&initial, pic, 13.5, 600, c.on_accent);
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    for (gl, l, act) in [
        // Behind a menu, so that no single click turns the computer off.
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
    ] {
        let b = foot.cut_right(40.0);
        ui.icon_button(b.center(36.0, 36.0), gl, l, act).tip = Some(l.into());
    }
}
fn recent(st: &State) -> usize {
    if st.cfg.search.recent {
        st.recent.len().min(6)
    } else {
        0
    }
}

fn tile(ui: &mut Ui, r: Rect, id: &str) {
    let name = ui.st.app_name(id);
    let q = r.inset(4.0, 3.0);
    ui.spot(q, &name, 16.0, Act::Launch(id.into())).alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&IconRef::App(key.into()), rect(q.cx() - 20.0, q.y + 12.0, 40.0, 40.0));
    ui.center(&name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
}

fn tiles<'a>(ui: &mut Ui, mut a: Rect, ids: impl Iterator<Item = &'a str>) {
    let ids: Vec<_> = ids.collect();
    for row in ids.chunks(COLS) {
        for (id, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            tile(ui, r, id);
        }
    }
}

fn home(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    let pins = pinned(st);
    let r = ui.section(a, pins.len().div_ceil(COLS).max(1) as f32 * TILE, Some(g::PIN), tr("Pinned"), "");
    if pins.is_empty() {
        ui.center(tr("Right-click an app to pin it here"), r, 13.0, 400, c.faint);
    }
    tiles(ui, r, pins.iter().map(|p| p.as_str()));
    if recent(st) > 0 {
        let files = &st.recent[..recent(st)];
        let mut q = ui.section(a, files.len().div_ceil(2) as f32 * FILE, Some(g::CLOCK), tr("Recent"), "");
        for row in files.chunks(2) {
            for ((name, path), r) in row.iter().zip(q.cut_top(FILE).columns(2, 0.0)) {
                ui.spot(r.inset(1.0, 1.0), name, 12.0, Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::File(path.clone())));
                line(ui, r, &IconRef::File(path.clone()), name);
            }
        }
    }
}

pub fn body(ui: &mut Ui) {
    let st = ui.st;
    let mut a = ui.p.area();
    let focused = category(st).is_some();
    if !focused {
        home(ui, &mut a);
    }
    for (kind, apps) in groups(st).into_iter().filter(|(_, apps)| !apps.is_empty()) {
        let (title, glyph) = label(kind);
        let few = if focused { apps.len() } else { FEW * COLUMNS };
        let more = apps.len() > few;
        let count = if more { format!("{} · {}", tr("Show all"), apps.len()) } else { apps.len().to_string() };
        let head = rect(a.x, a.y, a.w, SECTION - 8.0);
        let mut q = ui.section(&mut a, inside(focused, apps.len()), Some(glyph), title, &count);
        if more {
            ui.spot(head.inset(4.0, 4.0), &format!("{title}. {count}"), 12.0, Act::Category(Some(kind)));
        }
        if big(focused, apps.len()) {
            tiles(ui, q, apps.iter().map(|a| a.id.as_str()));
            continue;
        }
        for row in apps[..few.min(apps.len())].chunks(COLUMNS) {
            for (app, cell) in row.iter().zip(q.cut_top(ENTRY).columns(COLUMNS, 0.0)) {
                entry(ui, app, cell);
            }
        }
    }
}

fn entry(ui: &mut Ui, app: &App, cell: Rect) {
    let r = cell.inset(1.0, 1.0);
    let spot = ui.spot(r, &app.name, 12.0, Act::Launch(app.id.clone()));
    spot.alt = Act::Open(What::Menu(Menu::StartApp(app.id.clone())));
    spot.tip = Some(app.name.clone());
    if ui.p.sees(r) {
        let key = ui.st.cfg.bar.icons.get(&app.id).unwrap_or(&app.id);
        line(ui, cell, &IconRef::App(key.clone()), &app.name);
    }
}
/// A picture and a name, side by side.
fn line(ui: &Ui, cell: Rect, icon: &IconRef, name: &str) {
    let mut r = cell.inset(8.0, 0.0);
    ui.picture(icon, r.cut_left(28.0).center(28.0, 28.0));
    r.cut_left(10.0);
    ui.text(name, r, 12.5, 400, ui.c.text);
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    for (key, what) in [("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))] {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    a.cut_bottom(12.0);
    let mut side = a.cut_right(a.w * 0.4);
    a.cut_right(14.0);
    if st.results.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    for (i, h) in st.results.iter().take(ROWS).enumerate() {
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, 13.0));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
        ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
    let Some(h) = st.results.get(st.selected) else { return };
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(10.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, tr("Open"), Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_entries_stay_in_their_category_and_empty_filters_fall_back() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.cfg.search.all_apps = true;
        st.cfg.bar.start_pins = Some(vec!["orbit".into()]);
        st.apps = vec![App { id: "orbit".into(), kind: Category::Game, ..Default::default() }, App { id: "editor".into(), ..Default::default() }];
        assert!(groups(&st)[&Category::Game].is_empty());
        assert_eq!(groups(&st)[&Category::App].len(), 1);
        st.category = Some(Category::Game);
        assert_eq!(groups(&st)[&Category::Game][0].id, "orbit");
        assert!(groups(&st)[&Category::App].is_empty());
        st.apps.remove(0);
        assert_eq!(category(&st), None);
        assert_eq!(groups(&st)[&Category::App].len(), 1);
        st.cfg.search.all_apps = false;
        assert!(groups(&st).is_empty());
    }
}
