//! Draws the shell to pictures, off the screen, to look at a theme without
//! replacing the running shell:
//! `NORBANNER_PREVIEW=<folder> cargo test -p norbanner preview -- --ignored`.
//!
//! The folder holds `wall.png` (the wallpaper) and `back.png` (what would be
//! behind the panels), as large as the picture to draw; each result is
//! written there as raw premultiplied BGRA.

use std::{path::PathBuf, sync::Arc, time::Duration};

use norbanner_config::Mode;
use norbanner_shell::wallpaper;
use norbanner_theme::{Theme, Variant};

use super::*;
use crate::state::{ActiveWindow, Clock};

#[test]
#[ignore = "writes pictures of the shell; needs a GPU and NORBANNER_PREVIEW"]
fn preview() -> Result<()> {
    let Ok(folder) = std::env::var("NORBANNER_PREVIEW") else {
        return Ok(());
    };
    let folder = PathBuf::from(folder);
    // SAFETY: COM for this test thread.
    let _ = unsafe {
        windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
        )
    };
    register_class()?;
    let gpu = Gpu::new()?;
    let (mut config, _) = norbanner_config::load_or_default(&norbanner_config::default_path());
    crate::strings::set_language(config.general.language);
    config.appearance.neon_frame = false;
    let saved = config.clone();
    let wall = wallpaper::full(&folder.join("wall.png"), 4096);
    let back = wallpaper::full(&folder.join("back.png"), 4096);
    let (Some(wall), Some(back)) = (wall, back) else {
        anyhow::bail!("wall.png and back.png are needed");
    };
    let (w, h) = (back.width as i32, back.height as i32);
    let source = norbanner_theme::source_from_pixels(&wallpaper::pixels_of(&wall)).unwrap_or(0);
    let apps = norbanner_shell::apps::list();
    let mut launcher = LauncherState::default();
    launcher.taskbar = config.bar.pins.clone().unwrap_or_default();
    launcher.refresh(&apps, &config);
    let mut state = SystemState {
        clock: Clock::now(),
        apps: Arc::new(apps),
        user_name: "Norbanner".into(),
        wallpaper: Some((1, Arc::new(wall))),
        active: Some(ActiveWindow {
            hwnd: 0,
            title: "Explorador de archivos".into(),
            app_id: "Microsoft.Windows.Explorer".into(),
        }),
        network: Some(norbanner_shell::status::network()),
        ..Default::default()
    };
    let mut song = crate::media::Track::default();
    song.title = "Rain Over Me".into();
    song.artist = "Pitbull".into();
    song.playing = true;
    state.media = Some(song);
    state.usage = norbanner_shell::sysinfo::Sampler::default().sample();
    state.icons.start(HWND::default());
    state.battery = Some(norbanner_shell::system::Battery {
        percent: 79,
        charging: true,
        saver: false,
    });
    for name in ["wall.png", "back.png"] {
        let path = folder.join(name);
        if let Some(image) = wallpaper::thumbnail(&path, 128) {
            state.shelf.thumbs.insert(path.clone(), Arc::new(image));
        }
        state.shelf.items.push(path);
    }
    state.shelf.items.push(r"C:\Windows\notepad.exe".into());
    // The bar's apps: pinned, open, in front, and with several windows.
    let app = |id: &str, windows: &[isize]| crate::state::DesktopApp {
        app_id: id.into(),
        windows: windows.to_vec(),
        ..Default::default()
    };
    let pins = config.bar.pins.clone().unwrap_or_default();
    let counts: [&[isize]; 6] = [&[], &[0], &[1, 2], &[3], &[4, 5, 6], &[7; 12]];
    state.desktop_apps = vec![
        pins.iter()
            .zip(counts.iter().cycle())
            .map(|(id, windows)| app(id, windows))
            .chain([app(r"C:\Windows\notepad.exe", &[20, 21])])
            .collect(),
        vec![app(r"C:\Windows\regedit.exe", &[30, 31])],
    ];
    for dark in [true, false] {
        config.theme.mode = if dark { Mode::Dark } else { Mode::Light };
        config.theme.liquid_glass = true;
        config.theme.glass_frame = "soft".into();
        let palette = Theme::from_source(source, dark, Variant::Fidelity)
            .palette
            .liquid(dark);
        for view in [
            "bar",
            "bar-side",
            "bar-clear",
            "bar-half",
            "bar-pane",
            "bar-pane-half",
            "bar-pane-solid",
            "bar-pane-side",
            "bar-whole",
            "bar-clear-whole",
            "bar-pane-whole",
            // Over a moving wallpaper, with no picture of it.
            "bar-live-side",
            "bar-clear-live-side",
            "bar-pane-live-side",
            "dashboard",
            "launcher",
            "session",
            "dashboard-live",
            "session-live",
            // As the settings have the frame and the bar.
            "own-bar",
            "own-dashboard",
            "own-dashboard-empty",
            "own-launcher",
            "own-launcher-live",
            "own-dashboard-live",
            "own-commands",
            "own-gallery",
            "own-beside",
            // The bar's app icons, by size.
            "own-icons-20",
            "own-icons-35",
            "own-icons-50",
            "own-icons-75",
            "own-icons-100",
            "own-numbers",
            "own-centre",
            // Two monitors, with more apps than fit.
            "own-more",
            "own-many-more",
            "own-update-more",
            "bottom-more",
            "own-windows",
            "side-more",
            "top-more",
        ] {
            // `NORBANNER_PREVIEW_ONLY=own` draws only some.
            if std::env::var("NORBANNER_PREVIEW_ONLY").is_ok_and(|only| !view.contains(&only)) {
                continue;
            }
            // Far from every monitor.
            let rect = RECT {
                left: -20_000,
                top: 0,
                right: -20_000 + w,
                bottom: h,
            };
            let mut screen = Screen::new(&gpu, 1, rect, 1.0)?;
            let own = view.strip_prefix("own-");
            let mut config = config.clone();
            if own.is_some() {
                config
                    .theme
                    .glass_frame
                    .clone_from(&saved.theme.glass_frame);
                config.theme.frame_transparency = saved.theme.frame_transparency;
                config.theme.liquid_glass = saved.theme.liquid_glass;
                // A drawer out of the bar itself.
                if view == "own-beside" {
                    config.launcher.side = config.bar.side;
                }
            }
            if let Some(step) = view.strip_prefix("own-icons-") {
                config.bar.icon_size = "custom".into();
                config.bar.custom_icon_size = step.parse()?;
            }
            launcher.clear();
            launcher.query = match view {
                "own-commands" => ">".into(),
                "own-gallery" => ">wallpaper ".into(),
                _ => String::new(),
            };
            launcher.refresh(&state.apps, &config);
            if let Some(gallery) = &mut launcher.gallery {
                loop {
                    let wanted = gallery.wanted(&launcher.items, launcher.first);
                    if wanted.is_empty() {
                        break;
                    }
                    for path in wanted {
                        let image = wallpaper::preview(&path, 320);
                        gallery.arrived(&path, image);
                    }
                }
            }
            if own.is_none() {
                config.bar.centered = !view.ends_with("whole");
                config.theme.glass_frame = if view.starts_with("bar-pane") {
                    "pane"
                } else if matches!(
                    view,
                    "bar-clear" | "bar-clear-whole" | "bar-clear-live-side" | "bar-half"
                ) {
                    "clear"
                } else {
                    "soft"
                }
                .into();
                config.theme.frame_transparency = match view {
                    "bar-half" => 0.4,
                    "bar-pane-half" => 0.5,
                    "bar-pane-solid" => 0.0,
                    _ => 1.0,
                };
                config.bar.side = if view.ends_with("side") || view.ends_with("-whole") {
                    norbanner_config::Side::Left
                } else {
                    norbanner_config::Side::Bottom
                };
            }
            state.monitors = vec![(1, 1), (2, 2)];
            if let Some(side) = view.strip_suffix("-more").filter(|_| own.is_none()) {
                config.bar.side = match side {
                    "top" => norbanner_config::Side::Top,
                    "bottom" => norbanner_config::Side::Bottom,
                    _ => norbanner_config::Side::Right,
                };
            }
            if view.ends_with("more") {
                config.bar.workspaces.max_window_icons = 2;
                screen.bar_state.folder_open = Some(bar::MORE);
                screen.folder.set(true, 0.0, Instant::now());
            }
            if view == "own-many-more" {
                let list = &mut state.desktop_apps[0];
                let ids: Vec<String> = state.apps.iter().take(24).map(|a| a.id.clone()).collect();
                list.extend(ids.iter().map(|id| app(id, &[40])));
            }
            if view == "own-update-more" {
                screen.update.set(true, 0.0, Instant::now());
            }
            if view == "own-windows" {
                let app = app(r"C:\Windows\notepad.exe", &[20, 21]);
                let at = Rect::new(4.0, h as f32 * 0.4, 32.0, 32.0);
                screen.window_app = Some((at, app));
                screen.windows.set(true, 0.0, Instant::now());
            }
            state.app_numbers = view == "own-numbers";
            state.engine = view.contains("live");
            let now = Instant::now();
            let kept = view
                .ends_with("-empty")
                .then(|| std::mem::take(&mut state.shelf.items));
            match own
                .unwrap_or(view)
                .trim_end_matches("-live")
                .trim_end_matches("-empty")
            {
                "dashboard" => screen.dashboard.set(true, 0.0, now),
                "launcher" | "commands" | "gallery" | "beside" => {
                    screen.launcher.set(true, 0.0, now)
                }
                "session" | "centre" => screen.session.set(true, 0.0, now),
                _ => {}
            }
            let tokens = Tokens::for_scale(&config, 1.0);
            let session = SessionState::default();
            // Both buffers, and time for the icons to arrive.
            for _ in 0..if dark && view != "session" { 25 } else { 6 } {
                screen.behind = gpu.picture(&back, back.width, back.height);
                state.icons.receive();
                screen.draw(
                    &gpu,
                    &config,
                    &tokens,
                    &palette,
                    &state,
                    &launcher,
                    &session,
                    Instant::now() + Duration::from_secs(5),
                )?;
                std::thread::sleep(Duration::from_millis(60));
            }
            if let Some(items) = kept {
                state.shelf.items = items;
            }
            let image = screen.surface.pixels(&gpu)?;
            let name = format!("{view}-{}.bgra", if dark { "dark" } else { "light" });
            std::fs::write(folder.join(name), &image.bgra)?;
        }
    }
    Ok(())
}

/// Clocks in depth over `wall.png`, and the editor's inspector: written as
/// `depth.bgra`, `edit-*.bgra`.
#[test]
#[ignore = "writes a picture; needs a GPU and NORBANNER_PREVIEW"]
fn depth_clock() -> Result<()> {
    use crate::modules::widgets;
    let Ok(folder) = std::env::var("NORBANNER_PREVIEW") else {
        return Ok(());
    };
    let folder = PathBuf::from(folder);
    // SAFETY: COM for this test thread.
    let _ = unsafe {
        windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        )
    };
    register_class()?;
    let gpu = Gpu::new()?;
    let (config, _) = norbanner_config::load_or_default(&norbanner_config::default_path());
    let Some(wall) = wallpaper::full(&folder.join("wall.png"), 4096) else {
        anyhow::bail!("wall.png is needed");
    };
    let (w, h) = (wall.width as i32, wall.height as i32);
    let began = Instant::now();
    let subject = norbanner_shell::subject::Subject::find(&wall);
    println!("subject: {} in {:?}", subject.is_some(), began.elapsed());
    let state = SystemState {
        clock: Clock::now(),
        wallpaper: Some((1, Arc::new(wall))),
        subject: Some((1, subject.map(Arc::new))),
        ..Default::default()
    };
    let mut config = config;
    config.desktop.wallpaper = true;
    let clock = norbanner_config::Widget {
        kind: "clock".into(),
        style: "huge".into(),
        depth: true,
        background: "none".into(),
        x: 0.25,
        y: 0.08,
        width: 680.0,
        height: 300.0,
        ..Default::default()
    };
    let palette = Theme::from_source(0x00e0_4060, true, Variant::Fidelity).palette;
    let outline = norbanner_config::Widget {
        style: "outline".into(),
        depth: false,
        ..clock.clone()
    };
    let behind = norbanner_config::Widget {
        depth: true,
        date_free: true,
        date_x: 0.1,
        date_y: 0.6,
        date_size: 34.0,
        ..outline.clone()
    };
    let apart = norbanner_config::Widget {
        x: 0.01,
        width: 300.0,
        height: 150.0,
        date_x: -1.0,
        date_size: 22.0,
        ..behind.clone()
    };
    let editor = widgets::DeskView {
        editing: true,
        focus: Some(0),
        ..Default::default()
    };
    let list = widgets::DeskView {
        list: Some(crate::actions::DeskList::Style),
        list_scroll: 400.0,
        ..editor
    };
    let small = widgets::DeskView {
        panel_scroll: 60.0,
        ..editor
    };
    for (name, widget, view, (w, h)) in [
        ("depth", &clock, widgets::DeskView::default(), (w, h)),
        ("edit-panel", &outline, editor, (1366, 768)),
        ("edit-list", &clock, list, (1366, 768)),
        ("edit-depth", &behind, editor, (1366, 768)),
        ("edit-apart", &apart, editor, (1366, 768)),
        ("edit-small", &outline, small, (900, 560)),
    ] {
        let rect = RECT {
            left: -20_000,
            top: 0,
            right: -20_000 + w,
            bottom: h,
        };
        let mut screen = Screen::new(&gpu, 1, rect, 1.0)?;
        let tokens = Tokens::for_scale(&config, 1.0);
        let mut hits = Vec::new();
        gpu.frame_clear(&mut screen.surface, 96.0, |p| {
            let mut ui = Ui {
                p,
                pal: &palette,
                t: &tokens,
                config: &config,
                state: &state,
                hits: &mut hits,
                pointer: None,
                pressed: false,
                now: Instant::now(),
                layer: palette.surface_container,
            };
            let extras = widgets::DeskExtras {
                icons: &[],
                fences: &[],
                band: None,
                dragged: None,
                hover: None,
                hover_left: None,
                slots: &[],
                targets: &[],
                drop_fence: None,
                drop_fade: 0.0,
                palettes: (palette, palette, true),
            };
            let bounds = Rect::new(0.0, 0.0, w as f32, h as f32);
            widgets::draw(&mut ui, bounds, std::slice::from_ref(widget), view, extras);
        })?;
        // The frame drawn is the other buffer now.
        gpu.frame_parts(&mut screen.surface, 96.0, &[], |_| {})?;
        std::fs::write(
            folder.join(format!("{name}.bgra")),
            &screen.surface.pixels(&gpu)?.bgra,
        )?;
    }
    Ok(())
}

/// Widgets of liquid glass, flat and turned in depth, over `wall.png` and
/// over a moving wallpaper, where the shell only has a picture of another
/// one (pale red here: none of it may show): written as `glass-*.bgra`,
/// 1920×1080.
#[test]
#[ignore = "writes pictures; needs a GPU and NORBANNER_PREVIEW"]
fn glass_widgets() -> Result<()> {
    use crate::modules::widgets;
    let Ok(folder) = std::env::var("NORBANNER_PREVIEW") else {
        return Ok(());
    };
    let folder = PathBuf::from(folder);
    // SAFETY: COM for this test thread.
    let _ = unsafe {
        windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        )
    };
    register_class()?;
    let gpu = Gpu::new()?;
    let Some(wall) = wallpaper::full(&folder.join("wall.png"), 4096) else {
        anyhow::bail!("wall.png is needed");
    };
    let widget = |kind: &str, style: &str, background: &str, at: [f32; 4], tilt: f32| {
        norbanner_config::Widget {
            kind: kind.into(),
            style: style.into(),
            background: background.into(),
            x: at[0] / 1920.0,
            y: at[1] / 1080.0,
            width: at[2],
            height: at[3],
            tilt,
            ..Default::default()
        }
    };
    let placed = [
        widget(
            "lyrics",
            "beautiful",
            "none",
            [120.0, 800.0, 340.0, 220.0],
            0.0,
        ),
        widget("clock", "liquid", "none", [660.0, 60.0, 600.0, 280.0], 0.0),
        widget(
            "clock",
            "liquid",
            "none",
            [700.0, 700.0, 500.0, 240.0],
            24.0,
        ),
        widget(
            "lyrics",
            "beautiful",
            "liquid",
            [120.0, 60.0, 340.0, 240.0],
            26.0,
        ),
        widget(
            "calendar",
            "month",
            "glass",
            [120.0, 420.0, 300.0, 300.0],
            0.0,
        ),
        widget(
            "music",
            "front",
            "glass",
            [1480.0, 420.0, 260.0, 400.0],
            -26.0,
        ),
        widget(
            "system",
            "rings",
            "liquid",
            [1480.0, 80.0, 320.0, 160.0],
            0.0,
        ),
    ];
    let folders: Vec<widgets::DeskIcon> = [520.0, 1260.0, 1380.0]
        .into_iter()
        .map(|x| widgets::DeskIcon {
            id: format!("c:\\folder-{x}"),
            name: "Carpeta".into(),
            rect: Rect::new(x, 360.0, 117.0, 134.0),
            folder: true,
            selected: false,
        })
        .collect();
    let mut config = norbanner_config::Config::default();
    config.desktop.icon_size = "large".into();
    config.desktop.wallpaper = true;
    config.theme.liquid_glass = true;
    let palette = Theme::from_source(0x0020_80e0, true, Variant::Fidelity)
        .palette
        .liquid(true);
    let light = Theme::from_source(0x0020_80e0, false, Variant::Fidelity).palette;
    let (w, h) = (1920, 1080);
    for (name, engine, themed) in [
        ("glass-still", false, true),
        ("glass-live", true, true),
        ("glass-live-plain", true, false),
    ] {
        let picture = if engine {
            norbanner_shell::icons::IconImage {
                width: 64,
                height: 36,
                bgra: [170, 170, 255, 255].repeat(64 * 36),
            }
        } else {
            wall.clone()
        };
        let mut blurred = crate::backdrop::shrink(&picture, 360);
        crate::backdrop::blur(&mut blurred, 12);
        let state = SystemState {
            clock: Clock::now(),
            wallpaper: Some((if engine { 2 } else { 1 }, Arc::new(picture))),
            backdrop: Some((if engine { 2 } else { 1 }, Arc::new(blurred))),
            engine,
            ..Default::default()
        };
        config.theme.liquid_glass = themed;
        let rect = RECT {
            left: -20_000,
            top: 0,
            right: -20_000 + w,
            bottom: h,
        };
        let mut screen = Screen::new(&gpu, 1, rect, 1.0)?;
        let tokens = Tokens::for_scale(&config, 1.0);
        let mut hits = Vec::new();
        let mut glass = crate::ui::glass(&config, &palette);
        if let Some((look, _)) = &mut glass
            && crate::ui::still_wallpaper(&config, &state)
        {
            look.wallpaper = gpu.wallpaper_picture(&state.wallpaper, w as u32, h as u32);
        }
        gpu.frame_clear(&mut screen.surface, 96.0, |p| {
            p.glass = glass;
            let mut ui = Ui {
                p,
                pal: &palette,
                t: &tokens,
                config: &config,
                state: &state,
                hits: &mut hits,
                pointer: None,
                pressed: false,
                now: Instant::now(),
                layer: palette.surface_container,
            };
            let extras = widgets::DeskExtras {
                icons: &folders,
                fences: &[],
                band: None,
                dragged: None,
                hover: None,
                hover_left: None,
                slots: &[],
                targets: &[],
                drop_fence: None,
                drop_fade: 0.0,
                palettes: (palette, light, true),
            };
            let bounds = Rect::new(0.0, 0.0, w as f32, h as f32);
            widgets::draw(
                &mut ui,
                bounds,
                &placed,
                widgets::DeskView::default(),
                extras,
            );
        })?;
        // The frame drawn is the other buffer now.
        gpu.frame_parts(&mut screen.surface, 96.0, &[], |_| {})?;
        std::fs::write(
            folder.join(format!("{name}.bgra")),
            &screen.surface.pixels(&gpu)?.bgra,
        )?;
    }
    Ok(())
}

/// The drip music widget with `art.png` as the cover, over `wall.png`: turned
/// in depth, flat and small, as its drips grow and let go. Written as
/// `drip-*.bgra`, 1920×1080, with what each frame takes.
#[test]
#[ignore = "writes pictures; needs a GPU and NORBANNER_PREVIEW"]
fn drip_widget() -> Result<()> {
    use crate::modules::widgets;
    let Ok(folder) = std::env::var("NORBANNER_PREVIEW") else {
        return Ok(());
    };
    let folder = PathBuf::from(folder);
    // SAFETY: COM for this test thread.
    let _ = unsafe {
        windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        )
    };
    register_class()?;
    let gpu = Gpu::new()?;
    let (Some(wall), Some(art)) = (
        wallpaper::full(&folder.join("wall.png"), 4096),
        wallpaper::full(&folder.join("art.png"), 640),
    ) else {
        anyhow::bail!("wall.png and art.png are needed");
    };
    let widget = |color: &str, at: [f32; 4], tilt: f32| norbanner_config::Widget {
        kind: "music".into(),
        style: "drip".into(),
        color: color.into(),
        x: at[0] / 1920.0,
        y: at[1] / 1080.0,
        width: at[2],
        height: at[3],
        tilt,
        ..Default::default()
    };
    let placed = [
        widget("#7a45ff", [1180.0, 60.0, 500.0, 900.0], -22.0),
        widget("#7a45ff", [640.0, 60.0, 400.0, 720.0], 0.0),
        widget("primary", [330.0, 60.0, 240.0, 380.0], 0.0),
        widget("#ff7a1a", [80.0, 480.0, 300.0, 540.0], 0.0),
    ];
    let mut track = crate::media::Track::default();
    track.title = "SAN MIGUEL".into();
    track.artist = "Farruko".into();
    track.playing = true;
    (track.previous, track.toggle, track.next) = (true, true, true);
    track.shuffle = Some(false);
    track.repeat = Some(crate::media::Repeat::All);
    track.timeline = crate::media::Timeline::starting(Duration::from_secs(149), 1.0);
    track.artwork = Some(Arc::new(art));
    let mut config = norbanner_config::Config::default();
    config.desktop.wallpaper = true;
    let palette = Theme::from_source(0x0020_80e0, true, Variant::Fidelity).palette;
    let light = Theme::from_source(0x0020_80e0, false, Variant::Fidelity).palette;
    let mut state = SystemState {
        clock: Clock::now(),
        wallpaper: Some((1, Arc::new(wall))),
        media: Some(track),
        ..Default::default()
    };
    let (w, h) = (1920, 1080);
    let rect = RECT {
        left: -20_000,
        top: 0,
        right: -20_000 + w,
        bottom: h,
    };
    let mut screen = Screen::new(&gpu, 1, rect, 1.0)?;
    let tokens = Tokens::for_scale(&config, 1.0);
    // `NORBANNER_PREVIEW_COST=1` only measures: the processor time of a frame.
    let cost = std::env::var("NORBANNER_PREVIEW_COST").is_ok();
    let many = (0..if cost { 400 } else { 0 }).map(|k| ("cost", 7.0 + k as f32 / 30.0, 1));
    let mut counted = None;
    let is_play = |kind: &crate::ui::HitKind| {
        use crate::{actions::Action, ui::HitKind};
        matches!(
            kind,
            HitKind::Click(Action::Media(crate::media::Control::PlayPause))
        )
    };
    for (name, clock, shown) in [
        ("first", 2.9, 4),
        ("a", 3.0, 4),
        ("b", 3.9, 4),
        ("c", 4.45, 4),
        ("d", 6.2, 4),
        ("one", 6.3, 1),
        ("one", 6.4, 1),
        ("one", 6.5, 1),
        ("none", 6.6, 0),
        ("none", 6.7, 0),
        ("none", 6.8, 0),
    ]
    .into_iter()
    .filter(|_| !cost)
    .chain(many)
    {
        if cost && counted.is_none() && clock > 9.0 {
            counted = Some((crate::pace::cpu_time(), Instant::now(), clock));
        }
        let begun = Instant::now();
        state.drip.clock = clock;
        let mut hits = Vec::new();
        let took = gpu.timed(|| {
            let _ = gpu.frame_clear(&mut screen.surface, 96.0, |p| {
                let mut ui = Ui {
                    p,
                    pal: &palette,
                    t: &tokens,
                    config: &config,
                    state: &state,
                    hits: &mut hits,
                    pointer: None,
                    pressed: false,
                    now: Instant::now(),
                    layer: palette.surface_container,
                };
                let extras = widgets::DeskExtras {
                    icons: &[],
                    fences: &[],
                    band: None,
                    dragged: None,
                    hover: None,
                    hover_left: None,
                    slots: &[],
                    targets: &[],
                    drop_fence: None,
                    drop_fade: 0.0,
                    palettes: (palette, light, true),
                };
                let bounds = Rect::new(0.0, 0.0, w as f32, h as f32);
                widgets::draw(
                    &mut ui,
                    bounds,
                    &placed[placed.len() - shown..],
                    widgets::DeskView::default(),
                    extras,
                );
            });
        });
        if cost {
            continue;
        }
        // Each card's ring pauses: nothing else takes the click at its centre.
        let rings: Vec<Rect> = hits
            .iter()
            .filter(|h| is_play(&h.kind))
            .map(|h| h.rect)
            .collect();
        assert_eq!(rings.len(), shown, "a play button on each card");
        for ring in rings {
            let (x, y) = ring.center();
            let top = hits.iter().rev().find(|h| h.rect.contains(x, y));
            assert!(top.is_some_and(|h| is_play(&h.kind)), "covered: {ring:?}");
            println!("drip-{name}: play at {ring:?}");
        }
        println!(
            "drip-{name}: graphics card {took:.2} ms, in all {} ms",
            begun.elapsed().as_millis()
        );
        // The frame drawn is the other buffer now.
        gpu.frame_parts(&mut screen.surface, 96.0, &[], |_| {})?;
        std::fs::write(
            folder.join(format!("drip-{name}.bgra")),
            &screen.surface.pixels(&gpu)?.bgra,
        )?;
    }
    if let Some((from, at, clock)) = counted {
        let frames = (7.0 + 400.0 / 30.0 - clock) * 30.0;
        println!(
            "cost: {:.2} ms of processor, {:.2} ms in all, each frame",
            (crate::pace::cpu_time() - from).as_secs_f32() * 1000.0 / frames,
            at.elapsed().as_secs_f32() * 1000.0 / frames
        );
    }
    Ok(())
}

/// The control centre beside the user's picture on the bar's four sides, dark
/// and light, with and without liquid glass, and on a short screen: written
/// as `cc-*.bgra` with their size in the name.
#[test]
#[ignore = "writes pictures; needs a GPU and NORBANNER_PREVIEW"]
fn control_centre() -> Result<()> {
    use norbanner_config::Side;
    let Ok(folder) = std::env::var("NORBANNER_PREVIEW") else {
        return Ok(());
    };
    let folder = PathBuf::from(folder);
    // SAFETY: COM for this test thread.
    let _ = unsafe {
        windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        )
    };
    register_class()?;
    let gpu = Gpu::new()?;
    let mut config = norbanner_config::Config::default();
    config.bar.centered = true;
    config.appearance.neon_frame = false;
    let (Some(wall), Some(back)) = (
        wallpaper::full(&folder.join("wall.png"), 4096),
        wallpaper::full(&folder.join("back.png"), 4096),
    ) else {
        anyhow::bail!("wall.png and back.png are needed");
    };
    let cover = wallpaper::thumbnail(&folder.join("wall.png"), 128).map(Arc::new);
    let mut song = crate::media::Track::default();
    song.title = "Rain Over Me".into();
    song.artist = "Pitbull, Marc Anthony".into();
    (song.playing, song.toggle) = (true, true);
    (song.previous, song.next) = (true, true);
    song.artwork = cover.clone();
    let monitor = 1;
    let mut state = SystemState {
        clock: Clock::now(),
        user_name: "Norbanner".into(),
        avatar: cover,
        wallpaper: Some((1, Arc::new(wall))),
        network: Some(norbanner_shell::status::Network::Wifi {
            bars: 4,
            has_internet: true,
        }),
        volume: Some(norbanner_shell::status::Volume {
            level: 3,
            percent: 62,
            muted: false,
        }),
        bluetooth: Some(true),
        battery: Some(norbanner_shell::system::Battery {
            percent: 79,
            charging: false,
            saver: false,
        }),
        media: Some(song),
        cover_color: Some(norbanner_theme::Color::rgba(0.9, 0.4, 0.2, 1.0)),
        ..Default::default()
    };
    state.brightness.insert(monitor, 0.35);
    state.wifi.report = Some(norbanner_shell::wifi::Report {
        adapter: true,
        on: true,
        location: true,
        networks: vec![norbanner_shell::wifi::Network {
            ssid: "Wi-Fi casa".into(),
            bars: 4,
            connected: true,
            saved: true,
            secured: true,
        }],
    });
    let counting = crate::state::Countdown {
        ends: Instant::now() + Duration::from_secs(5 + 872),
        total: Duration::from_secs(900),
    };
    for (name, side, dark, glass, timer, (w, h)) in [
        ("bottom", Side::Bottom, true, true, false, (1600, 900)),
        ("top", Side::Top, false, true, true, (1600, 900)),
        ("left", Side::Left, true, false, true, (1600, 900)),
        ("right", Side::Right, false, false, false, (1600, 900)),
        ("short", Side::Bottom, true, true, true, (1024, 500)),
        ("left-glass", Side::Left, true, true, false, (1600, 900)),
    ] {
        config.theme.mode = if dark { Mode::Dark } else { Mode::Light };
        config.theme.liquid_glass = glass;
        config.theme.glass_frame = "pane".into();
        config.bar.side = side;
        state.timer = timer.then_some(counting);
        state.timer_done = (!timer).then_some((Instant::now(), 15));
        let mut palette = Theme::from_source(0x0030_60d0, dark, Variant::Fidelity).palette;
        if glass {
            palette = palette.liquid(dark);
        }
        let rect = RECT {
            left: -20_000,
            top: 0,
            right: -20_000 + w,
            bottom: h,
        };
        let mut screen = Screen::new(&gpu, monitor, rect, 1.0)?;
        // As the main screen, which has the notices.
        (screen.rect.left, screen.rect.right) = (0, w);
        screen.session.set(true, 0.0, Instant::now());
        let tokens = Tokens::for_scale(&config, 1.0);
        for _ in 0..4 {
            screen.behind = gpu.picture(&back, back.width, back.height);
            screen.draw(
                &gpu,
                &config,
                &tokens,
                &palette,
                &state,
                &LauncherState::default(),
                &SessionState::default(),
                Instant::now() + Duration::from_secs(5),
            )?;
        }
        let image = screen.surface.pixels(&gpu)?;
        std::fs::write(folder.join(format!("cc-{name}-{w}x{h}.bgra")), &image.bgra)?;
    }
    Ok(())
}

/// The desktop as its layer draws it, with folders and, when `NORBANNER_LIVE`
/// names a GIF or a video, that playing behind everything: written as
/// `desktop.bgra`.
#[test]
#[ignore = "writes a picture; needs a GPU and NORBANNER_PREVIEW"]
fn desktop() -> Result<()> {
    use crate::modules::widgets::{self, DeskIcon};
    let Ok(folder) = std::env::var("NORBANNER_PREVIEW") else {
        return Ok(());
    };
    let folder = PathBuf::from(folder);
    // SAFETY: COM for this test thread.
    let _ = unsafe {
        windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
        )
    };
    register_class()?;
    let gpu = Gpu::new()?;
    let (mut config, _) = norbanner_config::load_or_default(&norbanner_config::default_path());
    config.desktop.wallpaper = true;
    config.desktop.icon_size = "large".into();
    let Some(wall) = wallpaper::full(&folder.join("wall.png"), 4096) else {
        anyhow::bail!("wall.png is needed");
    };
    let (w, h) = (wall.width as i32, wall.height as i32);
    let mut live = std::env::var("NORBANNER_LIVE")
        .ok()
        .and_then(|path| crate::live_wallpaper::Live::open(&path, w as u32, &gpu));
    if let Some(live) = &mut live {
        let began = Instant::now();
        while !live.shown() && began.elapsed() < Duration::from_secs(5) {
            live.advance(&gpu, Instant::now());
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    let mut blurred = crate::backdrop::shrink(&wall, 360);
    crate::backdrop::blur(&mut blurred, 12);
    let source = norbanner_theme::source_from_pixels(&wallpaper::pixels_of(&wall)).unwrap_or(0);
    let state = SystemState {
        clock: Clock::now(),
        wallpaper: Some((1, Arc::new(wall))),
        backdrop: Some((1, Arc::new(blurred))),
        live: live
            .as_ref()
            .is_some_and(crate::live_wallpaper::Live::shown),
        notice: Some(crate::modules::notice::Notice {
            kind: crate::modules::notice::Kind::Failed,
            title: crate::strings::word("wall_live_failed").into(),
            body: crate::strings::word("wall_live_failed_body").into(),
            at: Instant::now(),
        }),
        ..Default::default()
    };
    let palette = Theme::from_source(source, true, Variant::Fidelity).palette;
    let rect = RECT {
        left: -20_000,
        top: 0,
        right: -20_000 + w,
        bottom: h,
    };
    let mut screen = Screen::new(&gpu, 1, rect, 1.0)?;
    let tokens = Tokens::for_scale(&config, 1.0);
    let icons: Vec<DeskIcon> = (0..6)
        .map(|n| DeskIcon {
            id: format!("c:\\folder-{n}"),
            name: format!("Carpeta {n}"),
            rect: Rect::new(
                900.0 + n as f32 * 120.0,
                120.0 + n as f32 * 90.0,
                110.0,
                120.0,
            ),
            folder: true,
            selected: false,
        })
        .collect();
    let mut hits = Vec::new();
    let bounds = Rect::new(0.0, 0.0, w as f32, h as f32);
    gpu.frame_clear(&mut screen.surface, 96.0, |p| {
        if let Some(live) = &live {
            live.paint(p, bounds);
        }
        let mut ui = Ui {
            p,
            pal: &palette,
            t: &tokens,
            config: &config,
            state: &state,
            hits: &mut hits,
            pointer: None,
            pressed: false,
            now: Instant::now(),
            layer: palette.surface_container,
        };
        let extras = widgets::DeskExtras {
            icons: &icons,
            fences: &[],
            band: None,
            dragged: None,
            hover: None,
            hover_left: None,
            slots: &[],
            targets: &[],
            drop_fence: None,
            drop_fade: 0.0,
            palettes: (palette, palette, true),
        };
        widgets::draw(
            &mut ui,
            bounds,
            &config.desktop.widgets,
            widgets::DeskView::default(),
            extras,
        );
        let soon = Instant::now() + Duration::from_secs(1);
        crate::modules::notice::draw(&mut ui, bounds, 0.0, soon);
    })?;
    gpu.frame_parts(&mut screen.surface, 96.0, &[], |_| {})?;
    std::fs::write(
        folder.join("desktop.bgra"),
        &screen.surface.pixels(&gpu)?.bgra,
    )?;
    Ok(())
}

/// Star Play at a few moments: arriving, counting down (YES), with NO
/// chosen, and going in as a television switched off: written as
/// `star-*.bgra`, 1920×1080.
#[test]
#[ignore = "writes pictures; needs a GPU and NORBANNER_PREVIEW"]
fn star_play() -> Result<()> {
    use crate::modules::overlay::{self, Overlay};
    let Ok(folder) = std::env::var("NORBANNER_PREVIEW") else {
        return Ok(());
    };
    let folder = PathBuf::from(folder);
    // SAFETY: COM for this test thread.
    let _ = unsafe {
        windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        )
    };
    register_class()?;
    let gpu = Gpu::new()?;
    let (config, _) = norbanner_config::load_or_default(&norbanner_config::default_path());
    let palette = Theme::from_source(0x00e0_4060, true, Variant::Fidelity).palette;
    let state = SystemState::default();
    let (w, h) = (1920, 1080);
    let now = Instant::now();
    let ago = |seconds: f32| {
        now.checked_sub(Duration::from_secs_f32(seconds))
            .unwrap_or(now)
    };
    let mut shots = vec![
        (
            "star-arriving".to_string(),
            Overlay::StarPlay {
                start: ago(0.7),
                pressed: None,
                no: false,
            },
        ),
        (
            "star-yes".to_string(),
            Overlay::StarPlay {
                start: ago(2.3),
                pressed: None,
                no: false,
            },
        ),
        (
            "star-no".to_string(),
            Overlay::StarPlay {
                start: ago(2.3),
                pressed: None,
                no: true,
            },
        ),
    ];
    // Going in, as a television switched off.
    for e in [0.1f32, 0.2, 0.27, 0.36, 0.45, 0.55, 0.65, 0.78] {
        shots.push((
            format!("star-off-{:03}", (e * 1000.0).round() as u32),
            Overlay::StarPlay {
                start: ago(3.0),
                pressed: Some(ago(e)),
                no: false,
            },
        ));
    }
    for (name, welcome) in shots {
        let rect = RECT {
            left: -20_000,
            top: 0,
            right: -20_000 + w,
            bottom: h,
        };
        let mut screen = Screen::new(&gpu, 1, rect, 1.0)?;
        let tokens = Tokens::for_scale(&config, 1.0);
        let mut hits = Vec::new();
        gpu.frame_clear(&mut screen.surface, 96.0, |p| {
            let mut ui = Ui {
                p,
                pal: &palette,
                t: &tokens,
                config: &config,
                state: &state,
                hits: &mut hits,
                pointer: None,
                pressed: false,
                now,
                layer: palette.surface_container,
            };
            overlay::draw(
                &mut ui,
                Rect::new(0.0, 0.0, w as f32, h as f32),
                welcome,
                now,
            );
        })?;
        // The frame drawn is the other buffer now.
        gpu.frame_parts(&mut screen.surface, 96.0, &[], |_| {})?;
        std::fs::write(
            folder.join(format!("{name}.bgra")),
            &screen.surface.pixels(&gpu)?.bgra,
        )?;
    }
    Ok(())
}
