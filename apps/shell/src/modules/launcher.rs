//! The launcher at the bottom of the screen. Typing searches the Start
//! menu's apps; a leading `>` lists commands (calculator, wallpaper,
//! colour variant, light/dark, session actions); arithmetic shows its
//! result live.

use std::{
    cell::Cell,
    path::PathBuf,
    time::{Duration, Instant},
};

use norbanner_config::Config;
use norbanner_core::{calc, fuzzy, geom::Rect, sdf::Blob};
use norbanner_shell::{apps::App, desktop_items, session, wallpaper::Folder};

use super::{
    categories::{self, Category},
    gallery::{self, Gallery},
};
use crate::{
    actions::Action,
    icons,
    render::paint::TextStyle,
    state,
    strings::{text, word},
    ui::{Ctx, Ui},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    App(String),
    Calc(String),
    /// Puts this text in the search field (e.g. `>wallpaper `).
    Complete(String),
    Run(Action),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub kind: Kind,
    pub title: String,
    pub subtitle: String,
    pub glyph: char,
    /// A command's id, shown as what to type (`>neon`); empty otherwise.
    pub tag: &'static str,
    /// A command's group ([`WALLPAPERS`] … [`ENDING`]), for the dividers
    /// and colours; 0 otherwise.
    pub group: u8,
}

#[derive(Default)]
pub struct LauncherState {
    pub query: String,
    pub selected: usize,
    pub first: usize,
    pub items: Vec<Item>,
    /// Nothing typed: the home view (greeting, shortcuts, frequent apps
    /// as a grid) instead of a result list.
    pub home: bool,
    /// What the home view shows below the pinned apps.
    pub view: View,
    /// The apps by category, the categories in display order, empty ones
    /// left out.
    pub categories: Vec<(Category, Vec<Item>)>,
    /// The home view's grid: the most launched apps, then alphabetical.
    pub pinned: Vec<Item>,
    /// The home view's app list: "Most used", then every app under its
    /// letter.
    pub list: Vec<Row>,
    /// The first row of `list` shown.
    pub list_first: usize,
    /// Ids of the apps pinned to Windows' taskbar: the grid starts with
    /// them.
    pub taskbar: Vec<String>,
    /// How much Windows has seen each app used (runs and minutes in
    /// focus), by app id.
    pub windows_usage: std::collections::HashMap<String, u32>,
    /// How many times each app was opened from the launcher.
    usage: std::collections::HashMap<String, u32>,
    usage_loaded: bool,
    /// The wallpaper command's gallery, while it shows.
    pub gallery: Option<Gallery>,
    /// The rows of results that fit, as last drawn.
    pub fit: Cell<usize>,
    /// The keyboard languages installed (handle, name) and the one in use,
    /// for `>keyboard `.
    pub layouts: Vec<(isize, String)>,
    pub layout: isize,
    /// The desktop item being renamed (its id and the name shown), for
    /// `>rename `.
    pub renaming: Option<(String, String)>,
    /// What the last command is doing or did, and since when.
    pub status: Option<(Status, Instant)>,
}

/// What a command is doing or did, shown over the bottom of the launcher.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Working(String),
    Done(String),
    Failed(String),
}

/// How long a finished command's status stays.
pub const STATUS_SHOWN: Duration = Duration::from_millis(2600);

/// The home view: pinned apps over the categories, one category's apps,
/// or every app A–Z.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Categories,
    Category(usize),
    List,
}

/// A row of the home view's app list.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Header(String),
    App(Item),
}

/// Columns and rows of the home view's app grid.
pub const GRID_COLUMNS: usize = 6;
pub const GRID_ROWS: usize = 2;
/// Columns of a category's app grid.
pub const CATEGORY_COLUMNS: usize = 6;
/// Help files, manuals, uninstallers and websites Start lists beside the
/// apps they belong to.
fn is_helper(name: &str) -> bool {
    let name = norbanner_core::fuzzy::fold(name);
    [
        "help",
        "ayuda",
        "aide",
        "ajuda",
        "uninstall",
        "desinstal",
        "readme",
        "leame",
        "lisezmoi",
        "manual",
        "documentation",
        "documentacion",
        "website",
        "sitio web",
        "release notes",
        "notas de la version",
        "license",
        "licencia",
        "faq",
        "what's new",
        "novedades",
    ]
    .iter()
    .any(|word| name.contains(word))
}

/// Apps most people open often, to fill the grid before any record of use.
fn is_well_known(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    [
        "microsoft.windows.explorer",
        "immersivecontrolpanel",
        "microsoft.windowsstore",
        "windowscalculator",
        "microsoft.windows.photos",
        "windowsnotepad",
        "windowsterminal",
        "msedge",
        "chrome",
        "firefox",
        "spotify",
        "discord",
        "steam",
        "whatsapp",
        "telegram",
        "vscode",
        "visualstudiocode",
        "winword",
        "excel",
        "powerpnt",
        "outlook",
        "msteams",
        "paint",
        "screensketch",
        "windowscamera",
    ]
    .iter()
    .any(|token| id.contains(token))
}

/// Rows in the "Most used" part of the app list.
const MOST_USED: usize = 5;

fn usage_path() -> std::path::PathBuf {
    norbanner_config::data_dir().join("launches.json")
}

fn command(name: &str, desc: &str, glyph: char, kind: Kind) -> Item {
    Item {
        kind,
        title: name.to_string(),
        subtitle: desc.to_string(),
        glyph,
        tag: "",
        group: 0,
    }
}

impl LauncherState {
    /// The app a click on the launcher would open: in the search results or
    /// anywhere in the home view.
    pub fn app_of(&self, action: &Action) -> Option<String> {
        match action {
            Action::LauncherApp(id) => Some(id.clone()),
            Action::LauncherRun(index) => match &self.items.get(*index)?.kind {
                Kind::App(id) => Some(id.clone()),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn set_status(&mut self, status: Status) {
        self.status = Some((status, Instant::now()));
    }

    /// Whether something in it moves on its own now (frames are needed): a
    /// wallpaper's card growing, or a command's status.
    pub fn animating(&self, now: Instant) -> bool {
        let growing = self.gallery.as_ref().is_some_and(|g| g.moving(now));
        let status = self.status.as_ref().is_some_and(|(status, since)| {
            matches!(status, Status::Working(_))
                || now.saturating_duration_since(*since) < STATUS_SHOWN + Duration::from_millis(300)
        });
        growing || status
    }

    pub fn clear(&mut self) {
        self.renaming = None;
        self.view = View::Categories;
        self.list_first = 0;
        self.query.clear();
        self.selected = 0;
        self.first = 0;
    }

    pub fn type_text(&mut self, text: &str) {
        self.query.push_str(text);
        self.selected = 0;
        self.first = 0;
    }

    pub fn backspace(&mut self, word: bool) {
        if word {
            let trimmed = self.query.trim_end().len();
            self.query.truncate(trimmed);
            let cut = self
                .query
                .rfind(|c: char| c.is_whitespace() || c == '>')
                .map_or(0, |i| i + 1);
            self.query.truncate(cut);
        } else {
            self.query.pop();
        }
        self.selected = 0;
        self.first = 0;
    }

    /// Rows of results that fit at once.
    fn shown(&self) -> usize {
        match self.fit.get() {
            0 => 8,
            fit => fit,
        }
    }

    /// Moves the selection, and the rows shown after it.
    pub fn move_selection(&mut self, delta: i32) {
        if self.items.is_empty() {
            return;
        }
        let last = self.items.len() as i32 - 1;
        self.selected = (self.selected as i32 + delta).clamp(0, last) as usize;
        self.follow_selection();
    }

    /// A page up (−1) or down (1).
    pub fn page(&mut self, delta: i32) {
        let page = if self.in_gallery() {
            gallery::COLUMNS * gallery::ROWS
        } else {
            self.shown()
        };
        self.move_selection(delta * page as i32);
    }

    /// Scrolls just enough for the selection to show: by whole rows of
    /// cards in the gallery, by rows of results elsewhere.
    fn follow_selection(&mut self) {
        let (columns, rows) = if self.in_gallery() {
            (gallery::COLUMNS, gallery::ROWS)
        } else {
            (1, self.shown())
        };
        let row = self.selected / columns;
        let first = self.first / columns;
        let first = first.clamp((row + 1).saturating_sub(rows), row);
        self.first = first * columns;
        if let Some(gallery) = &mut self.gallery {
            gallery.touched();
        }
    }

    /// Whether the wallpaper cards show instead of rows.
    pub fn in_gallery(&self) -> bool {
        self.gallery.as_ref().is_some_and(|g| !g.is_empty())
    }

    /// The wheel: the rows move, and the selection stays among them.
    pub fn scroll(&mut self, delta: i32) {
        if self.in_gallery() {
            // A row of cards at a time, the selection going with it.
            self.move_selection(delta * gallery::COLUMNS as i32);
            return;
        }
        let shown = self.shown();
        let max_first = self.items.len().saturating_sub(shown) as i32;
        self.first = (self.first as i32 + delta).clamp(0, max_first) as usize;
        self.selected = self
            .selected
            .clamp(self.first, self.first + shown.saturating_sub(1))
            .min(self.items.len().saturating_sub(1));
    }

    /// Counts a launch of `id`, so it rises among the frequent apps.
    pub fn record(&mut self, id: &str) {
        self.load_usage();
        *self.usage.entry(id.to_string()).or_insert(0) += 1;
        if let Ok(text) = serde_json::to_string(&self.usage) {
            let path = usage_path();
            if let Some(folder) = path.parent() {
                let _ = std::fs::create_dir_all(folder);
            }
            let _ = std::fs::write(path, text);
        }
    }

    fn load_usage(&mut self) {
        if self.usage_loaded {
            return;
        }
        self.usage_loaded = true;
        if let Ok(text) = std::fs::read_to_string(usage_path()) {
            self.usage = serde_json::from_str(&text).unwrap_or_default();
        }
    }

    /// Builds the home view: the grid, "Most used" and the A–Z list.
    fn build_home(&mut self, apps: &[App]) {
        self.load_usage();
        let item = |app: &App| Item {
            kind: Kind::App(app.id.clone()),
            title: app.name.clone(),
            subtitle: String::new(),
            glyph: icons::APPS,
            tag: "",
            group: 0,
        };
        let mut alphabetical: Vec<&App> = apps.iter().collect();
        alphabetical.sort_by_key(|app| app.name.to_lowercase());
        // Launches from here weigh more than Windows' record of runs and
        // minutes in focus.
        let score = |app: &&App| {
            self.usage.get(&app.id).copied().unwrap_or(0) * 5
                + self.windows_usage.get(&app.id).copied().unwrap_or(0)
        };
        let pins: Vec<&App> = self
            .taskbar
            .iter()
            .filter_map(|id| apps.iter().find(|app| &app.id == id))
            .collect();
        let is_pin = |app: &&App| pins.iter().any(|p| p.id == app.id);
        let mut used: Vec<&App> = alphabetical
            .iter()
            .copied()
            .filter(|a| score(a) > 0 && !is_helper(&a.name))
            .collect();
        used.sort_by_key(|app| std::cmp::Reverse(score(app)));
        // "Most used" leaves out the pins, which lead the grid anyway.
        let most: Vec<&App> = used
            .iter()
            .copied()
            .filter(|a| !is_pin(a))
            .take(MOST_USED)
            .collect();
        // The grid: the taskbar's pins, then what is used most, then well
        // known apps, then the rest; never help files or uninstallers.
        let mut pinned: Vec<&App> = pins.clone();
        let well_known = alphabetical
            .iter()
            .copied()
            .filter(|a| is_well_known(&a.id));
        let rest = alphabetical.iter().copied().filter(|a| !is_helper(&a.name));
        for app in used
            .iter()
            .copied()
            .filter(|a| !most.iter().any(|m| m.id == a.id))
            .chain(well_known)
            .chain(rest)
        {
            if pinned.len() >= GRID_COLUMNS * GRID_ROWS {
                break;
            }
            if !pinned.iter().any(|p| p.id == app.id) {
                pinned.push(app);
            }
        }
        self.pinned = pinned.into_iter().map(item).collect();
        let mut list = Vec::new();
        if !most.is_empty() {
            list.push(Row::Header(text().most_used.to_string()));
            list.extend(most.into_iter().map(|a| Row::App(item(a))));
        }
        let mut letter = String::new();
        // Help files and uninstallers stay reachable by searching.
        for app in alphabetical.into_iter().filter(|a| !is_helper(&a.name)) {
            let first = app
                .name
                .chars()
                .next()
                .filter(|c| c.is_alphabetic())
                .map_or("#".to_string(), |c| c.to_uppercase().collect());
            if first != letter {
                letter = first.clone();
                list.push(Row::Header(first));
            }
            list.push(Row::App(item(app)));
        }
        self.list = list;
        self.list_first = self.list_first.min(self.list.len().saturating_sub(1));
        // Categories: most used first inside each.
        let mut ranked: Vec<&App> = apps.iter().filter(|a| !is_helper(&a.name)).collect();
        ranked.sort_by_key(|app| (std::cmp::Reverse(score(app)), app.name.to_lowercase()));
        self.categories = categories::ALL
            .iter()
            .map(|&category| {
                let items: Vec<Item> = ranked
                    .iter()
                    .copied()
                    .filter(|app| categories::classify(&app.name, &app.id) == category)
                    .map(item)
                    .collect();
                (category, items)
            })
            .filter(|(_, items)| !items.is_empty())
            .collect();
    }

    /// Scrolls the A–Z list, or a category's grid, by `delta` rows.
    pub fn scroll_list(&mut self, delta: i32) {
        let rows = match self.view {
            View::Categories => 0,
            View::List => self.list.len(),
            View::Category(i) => self
                .categories
                .get(i)
                .map_or(0, |(_, items)| items.len().div_ceil(CATEGORY_COLUMNS)),
        };
        let last = rows.saturating_sub(1) as i32;
        self.list_first = (self.list_first as i32 + delta).clamp(0, last) as usize;
    }

    /// Shows `view` in the home view, from its top.
    pub fn show(&mut self, view: View) {
        self.view = view;
        self.list_first = 0;
    }

    /// Moves the selection on the home grid.
    pub fn move_grid(&mut self, dx: i32, dy: i32) {
        if self.items.is_empty() {
            return;
        }
        let last = self.items.len() as i32 - 1;
        let next = self.selected as i32 + dx + dy * GRID_COLUMNS as i32;
        self.selected = next.clamp(0, last) as usize;
    }

    /// Rebuilds the rows for the current query.
    pub fn refresh(&mut self, apps: &[App], config: &Config) {
        let prefix = config.launcher.action_prefix.as_str();
        let query = self.query.clone();
        self.home = query.trim().is_empty();
        if self.home {
            self.gallery = None;
            self.build_home(apps);
            self.items = self.pinned.clone();
            self.selected = self.selected.min(self.items.len().saturating_sub(1));
            self.first = 0;
            return;
        }
        self.items =
            if let Some(rest) = query.strip_prefix(prefix) {
                let (name, argument) = split_command(rest);
                if argument.is_none() || name != "wallpaper" {
                    self.gallery = None;
                }
                if let ("wallpaper", Some(filter)) = (name.as_str(), argument) {
                    return self.show_gallery(filter, config);
                }
                match (name.as_str(), argument) {
                    ("keyboard", Some(filter)) => self.languages(filter),
                    ("rename", Some(name)) if self.renaming.is_some() => {
                        let old = self.renaming.as_ref().map_or("", |(_, shown)| shown);
                        vec![rename_row(old, name)]
                    }
                    _ => commands(rest, config),
                }
            } else {
                self.gallery = None;
                let mut items = Vec::new();
                if config.launcher.enable_calculator && calc::looks_like_math(&query) {
                    items.push(calc_item(&query));
                }
                let web = Item {
                    kind: Kind::Run(Action::WebSearch(query.trim().to_string())),
                    title: text().search_web.replace("{}", query.trim()),
                    subtitle: String::new(),
                    glyph: icons::TRAVEL_EXPLORE,
                    tag: "",
                    group: 0,
                };
                items.extend(fuzzy::rank(&query, apps, |a| &a.search).into_iter().map(
                    |(app, _)| Item {
                        kind: Kind::App(app.id.clone()),
                        title: app.name.clone(),
                        subtitle: String::new(),
                        glyph: icons::APPS,
                        tag: "",
                        group: 0,
                    },
                ));
                items.push(web);
                items
            };
        self.selected = self.selected.min(self.items.len().saturating_sub(1));
        self.first = self.first.min(self.items.len().saturating_sub(1));
        self.follow_selection();
    }

    /// `>wallpaper `: the folder is listed as the gallery opens, starting on
    /// the wallpaper set now; what is typed then filters it.
    fn show_gallery(&mut self, filter: &str, config: &Config) {
        let opened = !self.gallery.as_ref().is_some_and(|g| g.is_of(config));
        let gallery = if opened {
            self.gallery.insert(Gallery::open(config))
        } else {
            self.gallery.get_or_insert_with(|| Gallery::open(config))
        };
        self.items = gallery.items(filter);
        if opened && let Some(index) = gallery.current_index(&self.items) {
            self.selected = index;
        }
        self.selected = self.selected.min(self.items.len().saturating_sub(1));
        self.follow_selection();
    }

    /// `>keyboard `: the languages installed in Windows.
    fn languages(&self, filter: &str) -> Vec<Item> {
        let query = fuzzy::fold(filter.trim());
        let mut items: Vec<Item> = self
            .layouts
            .iter()
            .filter(|(_, name)| fuzzy::score(&query, &fuzzy::fold(name)).is_some())
            .map(|(handle, name)| {
                let on = *handle == self.layout;
                command(
                    name,
                    if on { word("wall_current") } else { "" },
                    if on {
                        icons::CHECK
                    } else {
                        icons::TRAVEL_EXPLORE
                    },
                    Kind::Run(Action::SetKeyboard(*handle)),
                )
            })
            .collect();
        items.push(command(
            word("keyboard_settings"),
            "",
            icons::SETTINGS,
            Kind::Run(Action::OpenKeyboardSettings),
        ));
        items
    }

    /// What running row `index` does: an action for the app, or `None`
    /// when it only changed the query (the caller refreshes).
    pub fn run(&mut self, index: usize, config: &Config) -> Option<Action> {
        let item = self.items.get(index)?.clone();
        match item.kind {
            Kind::App(id) => Some(Action::Launch(id)),
            Kind::Calc(result) => Some(Action::CopyText(result)),
            Kind::Complete(text) => {
                self.query = format!("{}{text}", config.launcher.action_prefix);
                self.selected = 0;
                self.first = 0;
                None
            }
            Kind::Run(action) => Some(action),
        }
    }
}

fn calc_item(expression: &str) -> Item {
    let result = calc::eval(expression).map(calc::format).unwrap_or_default();
    Item {
        kind: Kind::Calc(result.clone()),
        title: format!("{} = {result}", expression.trim()),
        subtitle: text().copy_result.to_string(),
        glyph: icons::CALCULATE,
        tag: "",
        group: 0,
    }
}

/// `wallpaper sea` → `wallpaper` and `sea`; without a space there is no
/// argument yet. Commands are written in any case.
fn split_command(rest: &str) -> (String, Option<&str>) {
    let rest = rest.trim_start();
    match rest.split_once(' ') {
        Some((name, argument)) => (fuzzy::fold(name), Some(argument)),
        None => (fuzzy::fold(rest), None),
    }
}

/// The command with this id (`neon`), for shortcuts; none that ends the
/// session, which one key pressed by mistake must not do.
pub fn by_id(id: &str, config: &Config) -> Option<Item> {
    catalogue(config)
        .into_iter()
        .find(|item| item.tag == id && item.group != ENDING)
}

/// The groups commands show in, with a line between them. Those that end
/// the session take the error colour.
const WALLPAPERS: u8 = 1;
const LOOK: u8 = 2;
const DESKTOP: u8 = 3;
const TOOLS: u8 = 4;
const SESSION: u8 = 5;
const ENDING: u8 = 6;

/// Every command. Ids are in English and work in every language ("wall",
/// "shut"), beside the names.
fn catalogue(config: &Config) -> Vec<Item> {
    use crate::actions::Desk;
    let s = text();
    let folder = norbanner_shell::wallpaper::folder(&config.paths.wallpaper_dir);
    // Says whether the wallpapers folder has been chosen.
    let wallpapers = match &folder {
        Folder::Chosen(path) => word("wall_folder_is").replace("{}", &path.to_string_lossy()),
        Folder::Missing(path) => word("wall_folder_missing").replace("{}", &path.to_string_lossy()),
        Folder::Pictures(_) | Folder::None => word("wall_folder_unset").into(),
    };
    let complete = |text: &str| Kind::Complete(text.into());
    let session = |action| Kind::Run(Action::Session(action));
    let mut all = Vec::new();
    let mut add = |group: u8, tag: &'static str, title: &str, about: &str, glyph, kind| {
        all.push(Item {
            tag,
            group,
            ..command(title, about, glyph, kind)
        });
    };
    add(
        WALLPAPERS,
        "wallpaper",
        s.action_wallpaper,
        &wallpapers,
        icons::WALLPAPER,
        complete("wallpaper "),
    );
    add(
        WALLPAPERS,
        "next",
        word("cmd_next_wallpaper"),
        word("cmd_next_wallpaper_desc"),
        icons::SKIP_NEXT,
        Kind::Run(Action::NextWallpaper),
    );
    add(
        WALLPAPERS,
        "live",
        word("cmd_live"),
        word("cmd_live_desc"),
        icons::MOVIE,
        Kind::Run(Action::PickLiveWallpaper),
    );
    if !config.desktop.live_wallpaper.is_empty() {
        add(
            WALLPAPERS,
            "still",
            word("live_wallpaper_off"),
            word("cmd_still_desc"),
            icons::CLOSE,
            Kind::Run(Action::StopLiveWallpaper),
        );
    }
    add(
        WALLPAPERS,
        "walls",
        word("wall_choose_folder"),
        word("cmd_walls_desc"),
        icons::FOLDER,
        Kind::Run(Action::ChooseWallpaperFolder),
    );
    add(
        LOOK,
        "dark",
        s.action_dark,
        s.action_dark_desc,
        icons::DARK_MODE,
        Kind::Run(Action::SetMode(true)),
    );
    add(
        LOOK,
        "light",
        s.action_light,
        s.action_light_desc,
        icons::LIGHT_MODE,
        Kind::Run(Action::SetMode(false)),
    );
    add(
        LOOK,
        "variant",
        s.action_variant,
        s.action_variant_desc,
        icons::PALETTE,
        complete("variant "),
    );
    add(
        LOOK,
        "neon",
        word("neon_frame"),
        word(if config.appearance.neon_frame {
            "neon_turn_off"
        } else {
            "neon_turn_on"
        }),
        icons::BRIGHTNESS_HIGH,
        Kind::Run(Action::ToggleNeon),
    );
    add(
        LOOK,
        "glass",
        word("liquid_glass"),
        word("liquid_glass_desc"),
        icons::WATER_DROP,
        Kind::Run(Action::ToggleLiquidGlass),
    );
    add(
        DESKTOP,
        "widgets",
        s.action_desktop,
        s.action_desktop_desc,
        icons::SCHEDULE,
        Kind::Run(Action::Desk(Desk::Edit(true))),
    );
    add(
        DESKTOP,
        "icons",
        word("cmd_icons"),
        word(if config.desktop.icons {
            "cmd_icons_hide"
        } else {
            "cmd_icons_show"
        }),
        icons::IMAGE,
        Kind::Run(Action::ToggleDesktopIcons),
    );
    add(
        DESKTOP,
        "folder",
        word("new_folder"),
        word("new_folder_desc"),
        icons::APPS,
        complete("folder "),
    );
    add(
        TOOLS,
        "calc",
        s.action_calc,
        s.action_calc_desc,
        icons::CALCULATE,
        complete("calc "),
    );
    add(
        TOOLS,
        "keyboard",
        word("keyboard_title"),
        word("cmd_keyboard_desc"),
        icons::TRAVEL_EXPLORE,
        complete("keyboard "),
    );
    add(
        TOOLS,
        "screenshot",
        word("cmd_screenshot"),
        word("cmd_screenshot_desc"),
        icons::SCREENSHOT_REGION,
        Kind::Run(Action::Screenshot),
    );
    add(
        TOOLS,
        "dashboard",
        word("cmd_dashboard"),
        word("cmd_dashboard_desc"),
        icons::GRAPHIC_EQ,
        Kind::Run(Action::ToggleDashboard),
    );
    add(
        TOOLS,
        "tasks",
        s.task_manager,
        word("cmd_tasks_desc"),
        icons::MEMORY,
        Kind::Run(Action::TaskManager),
    );
    add(
        TOOLS,
        "settings",
        s.action_settings,
        s.action_settings_desc,
        icons::SETTINGS,
        Kind::Run(Action::OpenSettings),
    );
    add(
        SESSION,
        "lock",
        s.action_lock,
        s.action_lock_desc,
        icons::LOCK,
        session(session::Action::Lock),
    );
    add(
        SESSION,
        "sleep",
        s.action_sleep,
        s.action_sleep_desc,
        icons::BEDTIME,
        session(session::Action::Sleep),
    );
    add(
        ENDING,
        "logout",
        s.action_logout,
        s.action_logout_desc,
        icons::LOGOUT,
        session(session::Action::Logout),
    );
    add(
        ENDING,
        "reboot",
        s.action_reboot,
        s.action_reboot_desc,
        icons::RESTART_ALT,
        session(session::Action::Reboot),
    );
    add(
        ENDING,
        "shutdown",
        s.action_shutdown,
        s.action_shutdown_desc,
        icons::POWER_SETTINGS_NEW,
        session(session::Action::Shutdown),
    );
    add(
        ENDING,
        "windows",
        word("return_windows"),
        word("return_windows_desc"),
        icons::LOGOUT,
        Kind::Run(Action::ReturnToWindows),
    );
    add(
        ENDING,
        "quit",
        s.action_quit,
        s.action_quit_desc,
        icons::CLOSE,
        Kind::Run(Action::Quit),
    );
    all
}

/// The row that renames a desktop item to what is typed, or says why not.
fn rename_row(old: &str, typed: &str) -> Item {
    let typed = typed.trim();
    let from = word("rename_from").replace("{}", old);
    if desktop_items::valid_name(typed) {
        let run = Kind::Run(Action::RenameItem(typed.to_string()));
        return command(typed, &from, icons::EDIT, run);
    }
    let problem = word(if typed.is_empty() {
        "rename_type_name"
    } else {
        "rename_invalid"
    });
    let again = Kind::Complete(format!("rename {typed}"));
    command(problem, &from, icons::EDIT, again)
}

fn commands(rest: &str, config: &Config) -> Vec<Item> {
    let s = text();
    match split_command(rest) {
        (name, Some(argument)) if name == "calc" => {
            return if argument.trim().is_empty() {
                vec![command(
                    s.calculator,
                    s.action_calc_desc,
                    icons::CALCULATE,
                    Kind::Complete("calc ".into()),
                )]
            } else {
                vec![calc_item(argument)]
            };
        }
        // `>folder Games`: a new app folder in the bar.
        (name, Some(argument)) if name == "folder" => {
            let name = argument.trim();
            return vec![if name.is_empty() {
                command(
                    word("folder_type_name"),
                    word("new_folder_desc"),
                    icons::APPS,
                    Kind::Complete("folder ".into()),
                )
            } else {
                command(
                    name,
                    word("folder_create"),
                    icons::APPS,
                    Kind::Run(Action::CreateFolder(name.to_string())),
                )
            }];
        }
        (name, Some(argument)) if name == "variant" => {
            return norbanner_theme::Variant::ALL
                .iter()
                .filter(|v| {
                    fuzzy::score(&fuzzy::fold(argument.trim()), &fuzzy::fold(v.id())).is_some()
                })
                .map(|v| {
                    let on = config.theme.variant == v.id();
                    command(
                        v.id(),
                        if on { word("wall_current") } else { "" },
                        if on { icons::CHECK } else { icons::PALETTE },
                        Kind::Run(Action::SetVariant(v.id().to_string())),
                    )
                })
                .collect();
        }
        _ => {}
    }
    let query = fuzzy::fold(rest.trim());
    let mut ranked: Vec<(i32, Item)> = catalogue(config)
        .into_iter()
        .filter_map(|item| {
            let by_name = fuzzy::score(&query, &fuzzy::fold(&item.title));
            let by_id = fuzzy::score(&query, item.tag);
            by_name.max(by_id).map(|score| (score, item))
        })
        .collect();
    if !query.is_empty() {
        ranked.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    }
    ranked.into_iter().map(|(_, item)| item).collect()
}

// ---- The start menu -------------------------------------------------------
//
// Frosted glass, one column, compact:
//
// ┌──────────────────────────────────────────────────────┐
// │ [ 🔍 Search apps and commands                      ] │
// │ Pinned                                               │
// │  ▣    ▣    ▣    ▣    ▣    ▣                          │
// │  ▣    ▣    ▣    ▣    ▣    ▣                          │
// │ All                          [ Categories | A–Z ]    │
// │ ┌──────┐ ┌──────┐ ┌──────┐ ┌──────┐                  │
// │ │ ▣ ▣  │ │ ▣ ▣  │ │ ▣ ▣  │ │ ▣ ▣  │  a category: its │
// │ │ ▣ +5 │ │ ▣ ▣  │ │ ▣    │ │ ▣ ▣  │  first apps and  │
// │ └Games─┘ └──────┘ └──────┘ └──────┘  how many more   │
// │ ┌──────┐ ┌──────┐ ┌──────┐ ┌──────┐                  │
// │ └──────┘ └──────┘ └──────┘ └──────┘                  │
// ├──────────────────────────────────────────────────────┤
// │ (●) Name                    ✂  📋  ☺ │ 📁  ⚙  ⏻      │
// └──────────────────────────────────────────────────────┘
//
// A category opens in place as a grid; "A–Z" lists every app; typing
// shows the matches instead.

/// Sizes shared by `size`, `backdrop` and `draw`.
struct Metrics {
    d: f32,
    width: f32,
    height: f32,
    pad: f32,
    search: f32,
    title: f32,
    cell_h: f32,
    icon: f32,
    tile_h: f32,
    gap: f32,
    strip: f32,
    row: f32,
    header: f32,
}

fn metrics(ui: &Ctx) -> Metrics {
    let d = ui.t.bar_inner / 44.0;
    let pad = 22.0 * d;
    let search = 42.0 * d;
    let title = 34.0 * d;
    let cell_h = 84.0 * d;
    let tile_h = 118.0 * d;
    let gap = 10.0 * d;
    let strip = 60.0 * d;
    let width = 640.0 * d;
    let height = pad
        + search
        + 8.0 * d
        + title
        + cell_h * GRID_ROWS as f32
        + 6.0 * d
        + title
        + tile_h * 2.0
        + gap
        + pad
        + strip;
    Metrics {
        d,
        width,
        height,
        pad,
        search,
        title,
        cell_h,
        icon: 36.0 * d,
        tile_h,
        gap,
        strip,
        row: 44.0 * d,
        header: 28.0 * d,
    }
}

/// The same size whatever is shown, so the drawer never jumps.
pub fn size(ui: &Ctx, launcher: &LauncherState) -> (f32, f32) {
    let m = metrics(ui);
    if launcher.in_gallery() {
        // The cards under the search field.
        let height = m.pad + gallery::height(m.d) + m.search + m.pad + m.strip;
        return (m.width, height);
    }
    (m.width, m.height)
}

/// Over the glass (drawn by the surface shader), which keeps one tone
/// throughout: a hairline above the bottom strip.
pub fn backdrop(ui: &mut Ui, blob: Blob, content: Rect) {
    let pal = *ui.pal;
    let m = metrics(&ui.ctx());
    let strip_y = content.bottom() - m.strip;
    if strip_y > blob.rect.y {
        ui.p.rect(
            Rect::new(blob.rect.x, strip_y, blob.rect.w, 1.0),
            0.0,
            pal.outline_variant.fade(0.5),
        );
    }
}

pub fn draw(ui: &mut Ui, rect: Rect, launcher: &LauncherState) {
    let ctx = ui.ctx();
    let m = metrics(&ctx);
    let inner = Rect::new(
        rect.x + m.pad,
        rect.y + m.pad,
        rect.w - m.pad * 2.0,
        rect.h - m.pad - m.strip,
    );
    let wallpaper_gallery = launcher.in_gallery();
    let search = Rect::new(inner.x, inner.y, inner.w, m.search);
    search_field(ui, search, launcher);
    let body = if wallpaper_gallery {
        let top = search.bottom();
        Rect::new(inner.x, top, inner.w, inner.bottom() - m.pad - top)
    } else {
        Rect::new(
            inner.x,
            search.bottom() + 8.0 * m.d,
            inner.w,
            inner.bottom() - search.bottom() - 8.0 * m.d - m.pad,
        )
    };
    if wallpaper_gallery && let Some(gallery) = &launcher.gallery {
        gallery::draw(ui, body, m.d, launcher, gallery);
    } else if !launcher.home {
        results(ui, body, &m, launcher);
    } else {
        match launcher.view {
            View::Categories => {
                let pinned_h = m.title + m.cell_h * GRID_ROWS as f32;
                pinned(
                    ui,
                    Rect::new(body.x, body.y, body.w, pinned_h),
                    &m,
                    launcher,
                );
                let rest = Rect::new(
                    body.x,
                    body.y + pinned_h + 6.0 * m.d,
                    body.w,
                    body.h - pinned_h - 6.0 * m.d,
                );
                category_tiles(ui, rest, &m, launcher);
            }
            View::Category(index) => category_view(ui, body, &m, launcher, index),
            View::List => list_view(ui, body, &m, launcher),
        }
    }
    strip(
        ui,
        Rect::new(
            rect.x + m.pad,
            rect.bottom() - m.strip,
            rect.w - m.pad * 2.0,
            m.strip,
        ),
        &m,
    );
    status(
        ui,
        Rect::new(inner.x, rect.bottom() - m.strip - m.pad, inner.w, m.pad),
        &m,
        launcher,
    );
}

/// The last command's status, a pill over the bottom of the launcher: a
/// spinner while it works, then a tick (or a warning) that fades.
fn status(ui: &mut Ui, area: Rect, m: &Metrics, launcher: &LauncherState) {
    let Some((status, since)) = &launcher.status else {
        return;
    };
    let t = *ui.t;
    let pal = *ui.pal;
    let age = ui.now.saturating_duration_since(*since).as_secs_f32();
    let (label, glyph, colour) = match status {
        Status::Working(label) => (label, None, pal.primary),
        Status::Done(label) => (label, Some(icons::CHECK), pal.primary),
        Status::Failed(label) => (label, Some(icons::ERROR), pal.error),
    };
    let shown = STATUS_SHOWN.as_secs_f32();
    let fade = if glyph.is_some() {
        (1.0 - (age - shown) / 0.3).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let appear = (age / 0.18).clamp(0.0, 1.0);
    let alpha = fade * appear;
    if alpha <= 0.0 {
        return;
    }
    let style = TextStyle::new(t.font.small).weight(600.0);
    let (tw, _) = ui.p.measure(label, style);
    let h = 30.0 * m.d;
    let w = tw + h + 26.0 * m.d;
    let pill = Rect::new(
        area.x + (area.w - w) / 2.0,
        area.y + (area.h - h) / 2.0 + (1.0 - appear) * 6.0,
        w,
        h,
    );
    let before = ui.p.opacity;
    ui.p.opacity = before * alpha;
    ui.p.glow(pill, h / 2.0, pal.shadow.with_alpha(0.35), 10.0);
    ui.p.rect(pill, h / 2.0, pal.surface_container_high);
    ui.p.outline(pill, h / 2.0, 1.0, colour.with_alpha(0.45));
    let (icx, cy) = (pill.x + h * 0.62, pill.y + h / 2.0);
    match glyph {
        Some(glyph) => ui.p.icon(glyph, icx, cy, h * 0.55, 1.0, colour),
        None => {
            // A spinner: an arc going round.
            let turn = age * std::f32::consts::TAU * 1.2;
            ui.p.arc(icx, cy, h * 0.22, turn, 4.2, 2.2 * m.d, colour);
        }
    }
    ui.p.text(
        label,
        Rect::new(pill.x + h * 1.05, pill.y, tw + 8.0, h),
        style,
        pal.on_surface,
    );
    ui.p.opacity = before;
}

fn title(ui: &mut Ui, rect: Rect, text: &str) {
    let t = *ui.t;
    let pal = *ui.pal;
    ui.p.text(
        text,
        rect,
        TextStyle::new(t.font.smaller).weight(700.0),
        pal.on_surface,
    );
}

/// A title (with an icon, if any) after a "‹" button that goes back to
/// the categories.
fn back_title(ui: &mut Ui, rect: Rect, m: &Metrics, text: &str, glyph: Option<char>) {
    let t = *ui.t;
    let pal = *ui.pal;
    let side = rect.h;
    let back = Rect::new(rect.x - 6.0 * m.d, rect.y, side, side);
    ui.button(
        back,
        t.rounding.small,
        pal.on_surface,
        Action::LauncherView(View::Categories),
    );
    ui.p.icon(
        icons::CHEVRON_LEFT,
        back.center().0,
        back.center().1,
        side * 0.7,
        0.0,
        pal.on_surface,
    );
    let mut x = back.right();
    if let Some(glyph) = glyph {
        ui.p.icon(
            glyph,
            x + side * 0.4,
            rect.y + rect.h / 2.0,
            side * 0.62,
            1.0,
            pal.primary,
        );
        x += side * 0.9;
    }
    title(ui, Rect::new(x, rect.y, rect.right() - x, rect.h), text);
}

/// An app's icon (or the item's glyph) centred in `rect`.
fn item_icon(ui: &mut Ui, item: &Item, rect: Rect) {
    let pal = *ui.pal;
    if let Kind::App(id) = &item.kind
        && let Some(image) = ui.state.icons.get(id)
    {
        ui.p.image_fit(state::image_key(id), &image, rect);
        return;
    }
    let (cx, cy) = rect.center();
    ui.p.icon(item.glyph, cx, cy, rect.w * 0.8, 1.0, pal.primary);
}

/// What clicking an item does.
fn item_action(item: &Item, index: usize) -> Action {
    match &item.kind {
        Kind::App(id) => Action::LauncherApp(id.clone()),
        _ => Action::LauncherRun(index),
    }
}

/// An app as a large icon over its name (up to two lines).
fn app_cell(ui: &mut Ui, cell: Rect, m: &Metrics, item: &Item, action: Action, selected: bool) {
    let t = *ui.t;
    let pal = *ui.pal;
    let hovered = ui.hovered(cell);
    if selected {
        ui.p.rect(cell, t.rounding.small, pal.primary.with_alpha(0.16));
    } else if hovered {
        ui.p.rect(cell, t.rounding.small, pal.on_surface.with_alpha(0.07));
    }
    ui.click(cell, action);
    let icon = Rect::new(
        cell.x + (cell.w - m.icon) / 2.0,
        cell.y + 8.0 * m.d,
        m.icon,
        m.icon,
    );
    item_icon(ui, item, icon);
    ui.p.text(
        &item.title,
        Rect::new(
            cell.x + 2.0,
            icon.bottom() + 5.0 * m.d,
            cell.w - 4.0,
            t.font.small * 2.6,
        ),
        TextStyle::new(t.font.small).center().wrap(),
        pal.on_surface,
    );
}

/// The pinned apps, two rows.
fn pinned(ui: &mut Ui, area: Rect, m: &Metrics, launcher: &LauncherState) {
    let s = text();
    title(ui, Rect::new(area.x, area.y, area.w, m.title), s.pinned);
    let top = area.y + m.title;
    let cell_w = area.w / GRID_COLUMNS as f32;
    for (index, item) in launcher.pinned.iter().enumerate() {
        let cell = Rect::new(
            area.x + (index % GRID_COLUMNS) as f32 * cell_w,
            top + (index / GRID_COLUMNS) as f32 * m.cell_h,
            cell_w,
            m.cell_h,
        )
        .inset(2.0 * m.d);
        let selected = index == launcher.selected;
        app_cell(ui, cell, m, item, item_action(item, index), selected);
    }
}

/// "All" with the view switch on the right, and the category tiles.
fn category_tiles(ui: &mut Ui, area: Rect, m: &Metrics, launcher: &LauncherState) {
    let t = *ui.t;
    let pal = *ui.pal;
    let s = text();
    let head = Rect::new(area.x, area.y, area.w, m.title);
    title(ui, head, s.everything);
    // The switch: a pill with the A–Z list.
    let style = TextStyle::new(t.font.small).weight(600.0);
    let (w, _) = ui.p.measure(s.view_list, style);
    let pill_w = w + t.icon.small + 22.0 * m.d;
    let pill = Rect::new(
        head.right() - pill_w,
        head.y + head.h * 0.14,
        pill_w,
        head.h * 0.72,
    );
    ui.p.rect(
        pill,
        t.rounding.small,
        pal.surface_container_highest.fade(0.6),
    );
    ui.button(
        pill,
        t.rounding.small,
        pal.on_surface,
        Action::LauncherView(View::List),
    );
    ui.p.icon(
        icons::SORT_BY_ALPHA,
        pill.x + 8.0 * m.d + t.icon.small / 2.0,
        pill.center().1,
        t.icon.small * 0.9,
        0.0,
        pal.primary,
    );
    ui.p.text(
        s.view_list,
        Rect::new(pill.x + 12.0 * m.d + t.icon.small, pill.y, w + 4.0, pill.h),
        style,
        pal.on_surface,
    );

    let top = head.bottom();
    let columns = 4;
    let tile_w = (area.w - m.gap * (columns as f32 - 1.0)) / columns as f32;
    for (index, (category, items)) in launcher.categories.iter().enumerate().take(8) {
        let tile = Rect::new(
            area.x + (index % columns) as f32 * (tile_w + m.gap),
            top + (index / columns) as f32 * (m.tile_h + m.gap),
            tile_w,
            m.tile_h,
        );
        let hovered = ui.hovered(tile);
        ui.p.rect(
            tile,
            t.rounding.medium,
            pal.surface_container_highest
                .fade(if hovered { 0.75 } else { 0.5 }),
        );
        ui.click(tile, Action::LauncherView(View::Category(index)));
        // Up to four app icons, two by two; the fourth spot counts the
        // rest when there are more.
        let label_h = t.font.small * 1.9;
        let grid = Rect::new(
            tile.x + tile.w * 0.18,
            tile.y + 10.0 * m.d,
            tile.w * 0.64,
            tile.h - label_h - 14.0 * m.d,
        );
        let side = (grid.w / 2.0).min(grid.h / 2.0);
        let icon = side * 0.62;
        let more = items.len() > 4;
        for (k, item) in items.iter().take(if more { 3 } else { 4 }).enumerate() {
            let cx = grid.x + grid.w / 4.0 + (k % 2) as f32 * grid.w / 2.0;
            let cy = grid.y + side / 2.0 + (k / 2) as f32 * side;
            item_icon(
                ui,
                item,
                Rect::new(cx - icon / 2.0, cy - icon / 2.0, icon, icon),
            );
        }
        if more {
            let cx = grid.x + grid.w * 0.75;
            let cy = grid.y + side * 1.5;
            // Wide enough for "+12".
            let w = icon * 1.3;
            let r = Rect::new(cx - w / 2.0, cy - icon / 2.0, w, icon);
            ui.p.rect(r, t.rounding.small, pal.primary.with_alpha(0.18));
            ui.p.text(
                &format!("+{}", items.len() - 3),
                r,
                TextStyle::new(t.font.small * 0.9).weight(700.0).center(),
                pal.primary,
            );
        }
        ui.p.text(
            category.label(),
            Rect::new(
                tile.x + 6.0,
                tile.bottom() - label_h - 4.0 * m.d,
                tile.w - 12.0,
                label_h,
            ),
            TextStyle::new(t.font.small).weight(600.0).center(),
            pal.on_surface,
        );
    }
}

/// One category's apps as a scrolling grid.
fn category_view(ui: &mut Ui, area: Rect, m: &Metrics, launcher: &LauncherState, index: usize) {
    let t = *ui.t;
    let pal = *ui.pal;
    let s = text();
    let Some((category, items)) = launcher.categories.get(index) else {
        return;
    };
    let head = Rect::new(area.x, area.y, area.w, m.title);
    back_title(ui, head, m, category.label(), Some(category.glyph()));
    let count = s.apps_count.replace("{}", &items.len().to_string());
    ui.p.text(
        &count,
        Rect::new(head.right() - 120.0 * m.d, head.y, 120.0 * m.d, head.h),
        TextStyle::new(t.font.small),
        pal.on_surface_variant,
    );
    let grid = Rect::new(area.x, head.bottom(), area.w, area.bottom() - head.bottom());
    ui.scroll(grid, Action::LauncherListScroll(0));
    let cell_w = grid.w / CATEGORY_COLUMNS as f32;
    let rows = ((grid.h / m.cell_h).floor() as usize).max(1);
    let first = launcher.list_first * CATEGORY_COLUMNS;
    for (k, item) in items
        .iter()
        .enumerate()
        .skip(first)
        .take(rows * CATEGORY_COLUMNS)
    {
        let slot = k - first;
        let cell = Rect::new(
            grid.x + (slot % CATEGORY_COLUMNS) as f32 * cell_w,
            grid.y + (slot / CATEGORY_COLUMNS) as f32 * m.cell_h,
            cell_w,
            m.cell_h,
        )
        .inset(2.0 * m.d);
        app_cell(ui, cell, m, item, item_action(item, 0), false);
    }
}

/// Every app A–Z ("Most used" first), in two columns of rows.
fn list_view(ui: &mut Ui, area: Rect, m: &Metrics, launcher: &LauncherState) {
    let t = *ui.t;
    let pal = *ui.pal;
    let s = text();
    let head = Rect::new(area.x, area.y, area.w, m.title);
    back_title(ui, head, m, s.all_apps, None);
    let list = Rect::new(area.x, head.bottom(), area.w, area.bottom() - head.bottom());
    ui.scroll(list, Action::LauncherListScroll(0));
    ui.p.clip(list);
    let col_w = (list.w - m.gap) / 2.0;
    let mut column = 0;
    let mut y = list.y;
    for row in launcher.list.iter().skip(launcher.list_first) {
        let h = match row {
            Row::Header(_) => m.header,
            Row::App(_) => m.row,
        };
        if y + h > list.bottom() + 0.5 {
            if column == 1 {
                break;
            }
            column = 1;
            y = list.y;
        }
        let x = list.x + column as f32 * (col_w + m.gap);
        match row {
            Row::Header(label) => ui.p.text(
                label,
                Rect::new(x + 4.0 * m.d, y, col_w, h),
                TextStyle::new(t.font.smaller).weight(700.0),
                pal.primary,
            ),
            Row::App(item) => app_row(
                ui,
                Rect::new(x, y, col_w, h).inset_xy(0.0, 1.0),
                m,
                item,
                item_action(item, 0),
                false,
            ),
        }
        y += h;
    }
    ui.p.unclip();
}

fn search_field(ui: &mut Ui, search: Rect, launcher: &LauncherState) {
    let t = *ui.t;
    let pal = *ui.pal;
    let a = pal.primary;
    let s = text();
    ui.p.rect(
        search,
        search.h / 2.0,
        pal.surface_container_highest.fade(0.8),
    );
    let icon_x = search.x + t.padding.large + t.icon.small / 2.0;
    let (_, cy) = search.center();
    ui.p.icon(icons::SEARCH, icon_x, cy, t.icon.small, 0.0, a);
    let text_x = icon_x + t.icon.small / 2.0 + t.spacing.medium;
    let text_rect = Rect::new(
        text_x,
        search.y,
        search.right() - t.padding.large - text_x,
        search.h,
    );
    let style = TextStyle::new(t.font.smaller);
    let caret = |x: f32| Rect::new(x, search.y + search.h * 0.28, 1.5, search.h * 0.44);
    if launcher.query.is_empty() {
        ui.p.rect(caret(text_rect.x), 0.75, a);
        ui.p.text(
            s.launcher_placeholder,
            text_rect.offset(t.spacing.small, 0.0),
            style,
            pal.on_surface_variant,
        );
    } else {
        ui.p.text(&launcher.query, text_rect, style, pal.on_surface);
        let (w, _) = ui.p.measure(&launcher.query, style);
        ui.p.rect(
            caret((text_rect.x + w + 1.0).min(text_rect.right())),
            0.75,
            a,
        );
    }
}

/// An app (or result) row: icon and name, highlighted when `selected`.
fn app_row(ui: &mut Ui, r: Rect, m: &Metrics, item: &Item, action: Action, selected: bool) {
    let t = *ui.t;
    let pal = *ui.pal;
    let hovered = ui.hovered(r);
    if selected {
        ui.p.rect(r, t.rounding.small, pal.primary.with_alpha(0.16));
    } else if hovered {
        ui.p.rect(r, t.rounding.small, pal.on_surface.with_alpha(0.07));
    }
    ui.click(r, action);
    let side = 28.0 * m.d;
    let icon = Rect::new(r.x + 8.0 * m.d, r.y + (r.h - side) / 2.0, side, side);
    let mut right = r.right() - 6.0 * m.d;
    if item.tag.is_empty() {
        item_icon(ui, item, icon);
    } else {
        // A command: its glyph on a tinted tile (the error colour for
        // those that end the session), and what to type on the right.
        let ink = if item.group == ENDING {
            pal.error
        } else {
            pal.primary
        };
        ui.p.rect(
            icon,
            8.0 * m.d,
            ink.with_alpha(if selected { 0.24 } else { 0.14 }),
        );
        let (cx, cy) = icon.center();
        ui.p.icon(item.glyph, cx, cy, side * 0.62, 1.0, ink);
        let label = format!("{}{}", ui.config.launcher.action_prefix, item.tag);
        let style = TextStyle::new(t.font.small * 0.92).weight(600.0).mono();
        let (w, _) = ui.p.measure(&label, style);
        let chip_h = 20.0 * m.d;
        let chip = Rect::new(
            right - w - 14.0 * m.d,
            r.y + (r.h - chip_h) / 2.0,
            w + 14.0 * m.d,
            chip_h,
        );
        ui.p.rect(
            chip,
            chip_h / 2.0,
            pal.on_surface
                .with_alpha(if selected { 0.12 } else { 0.06 }),
        );
        ui.p.text(
            &label,
            chip,
            style.center(),
            if selected {
                pal.on_surface
            } else {
                pal.on_surface_variant
            },
        );
        right = chip.x - 8.0 * m.d;
    }
    let tx = icon.right() + 12.0 * m.d;
    let tw = right - tx;
    let style = TextStyle::new(t.font.smaller).weight(if selected { 600.0 } else { 500.0 });
    if item.subtitle.is_empty() {
        ui.p.text(
            &item.title,
            Rect::new(tx, r.y, tw, r.h),
            style,
            pal.on_surface,
        );
    } else {
        let half = r.h / 2.0;
        ui.p.text(
            &item.title,
            Rect::new(tx, r.y + half * 0.15, tw, half),
            style,
            pal.on_surface,
        );
        ui.p.text(
            &item.subtitle,
            Rect::new(tx, r.y + half * 0.95, tw, half * 0.8),
            TextStyle::new(t.font.small),
            pal.on_surface_variant,
        );
    }
}

/// Something typed: the matches, the selected one highlighted, in two
/// columns.
fn results(ui: &mut Ui, area: Rect, m: &Metrics, launcher: &LauncherState) {
    let t = *ui.t;
    let pal = *ui.pal;
    let s = text();
    if launcher.items.is_empty() {
        ui.p.text(
            s.no_results,
            Rect::new(area.x, area.y, area.w, m.row),
            TextStyle::new(t.font.smaller).center(),
            pal.on_surface_variant,
        );
        return;
    }
    ui.scroll(area, Action::LauncherSelect(usize::MAX));
    let fit = ((area.h / m.row).floor() as usize).max(1);
    launcher.fit.set(fit);
    scroll_mark(ui, area, launcher.first, fit, launcher.items.len());
    let area = Rect::new(area.x, area.y, area.w - 10.0 * m.d, area.h);
    for (row, index) in (launcher.first..launcher.items.len()).take(fit).enumerate() {
        let item = &launcher.items[index];
        let r = Rect::new(area.x, area.y + row as f32 * m.row, area.w, m.row).inset_xy(0.0, 1.0);
        // Commands in groups: a thin line where a new group starts.
        if row > 0
            && item.group != 0
            && launcher.items[index - 1].group != 0
            && launcher.items[index - 1].group != item.group
        {
            ui.p.rect(
                Rect::new(r.x + 44.0 * m.d, r.y - 1.0, r.w - 52.0 * m.d, 1.0),
                0.0,
                pal.outline_variant.fade(0.6),
            );
        }
        app_row(
            ui,
            r,
            m,
            item,
            Action::LauncherRun(index),
            index == launcher.selected,
        );
    }
}

/// Where the rows shown are among all of them: a thin mark on the right
/// edge of `area`. Nothing when they all fit.
pub fn scroll_mark(ui: &mut Ui, area: Rect, first: usize, shown: usize, total: usize) {
    if total <= shown || shown == 0 {
        return;
    }
    let pal = *ui.pal;
    let w = 3.0;
    let track = Rect::new(area.right() - w, area.y, w, area.h);
    let h = (track.h * shown as f32 / total as f32).max(18.0);
    let at = first as f32 / (total - shown) as f32;
    ui.p.rect(track, w / 2.0, pal.on_surface.with_alpha(0.06));
    ui.p.rect(
        Rect::new(track.x, track.y + (track.h - h) * at.min(1.0), w, h),
        w / 2.0,
        pal.primary.with_alpha(0.6),
    );
}

/// How lit the Settings button is now (0–1), breathing every 1.6 s.
fn settings_pulse(now: std::time::Instant) -> f32 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let t = now.duration_since(*START.get_or_init(|| now)).as_secs_f32();
    0.5 - 0.5 * (t * std::f32::consts::TAU / 1.6).cos()
}

/// The account on the left; tools, files, settings and power on the right.
fn strip(ui: &mut Ui, rect: Rect, m: &Metrics) {
    let t = *ui.t;
    let pal = *ui.pal;
    let side = 34.0 * m.d;
    let cy = rect.y + rect.h / 2.0;
    let avatar = Rect::new(rect.x, cy - side / 2.0, side, side);
    if let Some(image) = ui.state.avatar.clone() {
        ui.p.image(state::image_key("avatar"), &image, avatar, side / 2.0);
    } else {
        ui.p.rect(avatar, side / 2.0, pal.primary_container);
        ui.p.icon(
            icons::ACCOUNT_CIRCLE,
            avatar.center().0,
            cy,
            side * 0.8,
            1.0,
            pal.on_primary_container,
        );
    }
    let name = ui.state.user_name.clone();
    let buttons = [
        (icons::SCREENSHOT_REGION, Action::Screenshot),
        (icons::CONTENT_PASTE, Action::ClipboardHistory),
        (icons::MOOD, Action::EmojiPanel),
        (
            icons::FOLDER,
            Action::OpenPath(PathBuf::from("explorer.exe")),
        ),
        (icons::SETTINGS, Action::OpenSettings),
        // Back to Windows as it was (asks first).
        (icons::LOGOUT, Action::ReturnToWindows),
        (icons::POWER_SETTINGS_NEW, Action::ToggleSession),
    ];
    let gap = 4.0 * m.d;
    let total = buttons.len() as f32 * (side + gap) - gap + 10.0 * m.d;
    ui.p.text(
        &name,
        Rect::new(
            avatar.right() + 10.0 * m.d,
            rect.y,
            rect.w - side - 20.0 * m.d - total,
            rect.h,
        ),
        TextStyle::new(t.font.smaller).weight(600.0),
        pal.on_surface,
    );
    let mut x = rect.right() - total;
    for (k, (glyph, action)) in buttons.into_iter().enumerate() {
        // A thin divider between the tools and the system buttons.
        if k == 3 {
            ui.p.rect(
                Rect::new(x + 4.0 * m.d, cy - side * 0.3, 1.0, side * 0.6),
                0.0,
                pal.outline_variant,
            );
            x += 10.0 * m.d;
        }
        let r = Rect::new(x, cy - side / 2.0, side, side);
        let hovered = ui.hovered(r);
        // Settings breathes until it has been opened once: the gear itself
        // fills, takes the accent, turns a little and glows (a halo of the
        // same glyph), with no box behind it.
        let beckon = glyph == icons::SETTINGS && !ui.config.launcher.settings_seen;
        if hovered {
            ui.p.rect(r, t.rounding.small, pal.on_surface.with_alpha(0.08));
        }
        ui.click(r, action);
        let (icx, size) = (r.center().0, side * 0.56);
        if beckon {
            let pulse = settings_pulse(ui.now);
            let ink = pal.on_surface.mix(pal.primary, 0.35 + 0.65 * pulse);
            ui.p.rotated(pulse * 45.0, icx, cy, |p| {
                for (grow, alpha) in [(1.5, 0.12), (1.3, 0.2), (1.14, 0.3)] {
                    p.icon(
                        glyph,
                        icx,
                        cy,
                        size * (1.0 + (grow - 1.0) * pulse),
                        1.0,
                        pal.primary.with_alpha(alpha * pulse),
                    );
                }
                p.icon(glyph, icx, cy, size * (1.0 + 0.08 * pulse), pulse, ink);
            });
        } else {
            ui.p.icon(
                glyph,
                icx,
                cy,
                size,
                0.0,
                if hovered { pal.primary } else { pal.on_surface },
            );
        }
        x += side + gap;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(count: usize) -> LauncherState {
        let item = || command("row", "", icons::APPS, Kind::Complete(String::new()));
        LauncherState {
            items: (0..count).map(|_| item()).collect(),
            fit: Cell::new(5),
            ..Default::default()
        }
    }

    #[test]
    fn a_desktop_item_is_renamed_from_its_own_row_only() {
        let config = Config::default();
        let mut launcher = LauncherState {
            query: format!("{}rename Notas 2", config.launcher.action_prefix),
            ..Default::default()
        };
        let rename = Kind::Run(Action::RenameItem("Notas 2".into()));
        launcher.refresh(&[], &config);
        assert!(launcher.items.iter().all(|item| item.kind != rename));

        launcher.renaming = Some(("c:\\notas.txt".into(), "Notas".into()));
        launcher.refresh(&[], &config);
        assert_eq!(launcher.items.len(), 1);
        assert_eq!(launcher.items[0].kind, rename);

        launcher.query = format!("{}rename a/b", config.launcher.action_prefix);
        launcher.refresh(&[], &config);
        assert!(matches!(launcher.items[0].kind, Kind::Complete(_)));

        launcher.clear();
        assert_eq!(launcher.renaming, None);
    }

    #[test]
    fn apps_can_be_dragged_with_or_without_a_search() {
        let launcher = LauncherState {
            items: vec![
                command("a", "", 'a', Kind::App("one".into())),
                command("b", "", 'b', Kind::Run(Action::OpenSettings)),
            ],
            ..Default::default()
        };
        let app = |action: Action| launcher.app_of(&action);
        assert_eq!(
            app(Action::LauncherApp("two".into())).as_deref(),
            Some("two")
        );
        assert_eq!(app(Action::LauncherRun(0)).as_deref(), Some("one"));
        assert_eq!(app(Action::LauncherRun(1)), None);
        assert_eq!(app(Action::LauncherRun(9)), None);
    }

    #[test]
    fn the_selection_reaches_the_last_row_and_stays_in_view() {
        let mut launcher = rows(12);
        for _ in 0..20 {
            launcher.move_selection(1);
            let shown = launcher.first..launcher.first + 5;
            assert!(shown.contains(&launcher.selected));
        }
        assert_eq!((launcher.selected, launcher.first), (11, 7));
        launcher.page(-1);
        assert_eq!((launcher.selected, launcher.first), (6, 6));
        launcher.page(-9);
        assert_eq!((launcher.selected, launcher.first), (0, 0));
    }

    #[test]
    fn the_wheel_never_leaves_the_selection_out_of_the_list() {
        let mut launcher = rows(3);
        launcher.scroll(1);
        assert!(launcher.selected < 3 && launcher.first == 0);
        let mut launcher = rows(0);
        launcher.scroll(1);
        assert_eq!(launcher.selected, 0);
    }

    #[test]
    fn the_gallery_scrolls_past_its_first_rows() -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("norbanner-gallery-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        for n in 0..23 {
            std::fs::write(dir.join(format!("wall-{n:02}.png")), b"x")?;
        }
        let mut config = Config::default();
        config.paths.wallpaper_dir = dir.to_string_lossy().into_owned();
        let mut launcher = LauncherState {
            query: ">Wallpaper ".into(),
            ..Default::default()
        };
        launcher.refresh(&[], &config);
        assert!(launcher.in_gallery());
        assert_eq!(launcher.items.len(), 23);
        // Wheel: a row of cards at a time, down to the last one.
        for _ in 0..10 {
            launcher.scroll(1);
        }
        assert_eq!(launcher.selected, 22);
        // Six rows of four; the last three show.
        assert_eq!(launcher.first, 12);
        // Typing filters what was listed.
        launcher.type_text("07");
        launcher.refresh(&[], &config);
        assert_eq!(launcher.items.len(), 1);
        std::fs::remove_dir_all(&dir)?;
        launcher.clear();
        launcher.refresh(&[], &config);
        assert!(launcher.home && launcher.gallery.is_none());
        Ok(())
    }

    #[test]
    fn commands_are_unique_and_found_by_id_in_any_case() {
        let config = Config::default();
        let all = catalogue(&config);
        let mut ids: Vec<_> = all.iter().map(|item| item.tag).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all.len());
        for item in &all {
            let found = commands(&item.tag.to_uppercase(), &config);
            assert_eq!(found.first().map(|i| i.tag), Some(item.tag));
            // No word was left without its text.
            assert!(!item.title.contains('_'), "{}", item.title);
            assert!(!item.subtitle.contains('_'), "{}", item.subtitle);
        }
        // A shortcut may not end the session.
        assert!(by_id("neon", &config).is_some());
        assert!(by_id("shutdown", &config).is_none());
    }
}
