use super::*;
use iced_test::Simulator;
use std::{fs, process::Command};

fn ui(app: &App, w: f32, h: f32) -> Simulator<'_, Msg, Theme, iced::Renderer> {
    Simulator::with_size(
        iced::Settings {
            default_font: ui::FONT,
            ..Default::default()
        },
        Size::new(w, h),
        app.view(),
    )
}
fn press(app: &mut App, name: &str) {
    let mut sim = ui(app, 1220., 800.);
    sim.click(name).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let messages = sim.into_messages().collect::<Vec<_>>();
    for message in messages {
        let _ = app.update(message);
    }
}
fn snapshot(app: &App, tag: &str, w: f32, h: f32) {
    let mut sim = ui(app, w, h);
    let snap = sim.snapshot(&Theme::Light).unwrap();
    let temp = tempfile::tempdir().unwrap();
    assert!(snap.matches_image(temp.path().join(tag)).unwrap());
    let image = fs::read_dir(temp.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/screens");
    fs::create_dir_all(&dir).unwrap();
    let rendered = ::image::open(image).unwrap();
    assert_eq!(
        (rendered.width(), rendered.height()),
        ((2. * w) as u32, (2. * h) as u32)
    );
    rendered
        .thumbnail(w as u32, h as u32)
        .save(dir.join(format!("{tag}.png")))
        .unwrap();
}
fn settle(app: &mut App) {
    let begin = Instant::now();
    while app.busy.is_some() {
        assert!(
            begin.elapsed() < Duration::from_secs(20),
            "worker timed out"
        );
        thread::sleep(Duration::from_millis(10));
        let _ = app.update(Msg::Tick);
    }
    assert!(app.notice.is_none(), "{:?}", app.notice);
}
#[test]
fn desktop_flow() {
    if env::var_os("LMD_UI_FIXTURE").is_none() {
        let home = tempfile::tempdir().unwrap();
        let status = Command::new(env::current_exe().unwrap())
            .args(["--exact", "tests::desktop_flow", "--nocapture"])
            .env("LMD_UI_FIXTURE", "1")
            .env("LMD_HOME", home.path())
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let mut app = App::new();
    app.volumes = vec![
        Drive {
            root: "C:\\".into(),
            label: "Windows".into(),
            fixed: true,
            free: 255_300_000_000,
            total: 512_000_000_000,
            ..Drive::default()
        },
        Drive {
            root: "D:\\".into(),
            label: "Studio".into(),
            fixed: true,
            free: 712_000_000_000,
            total: 2_000_000_000_000,
            ..Drive::default()
        },
    ];
    let save = |app: &App, tag| snapshot(app, tag, 1220., 800.);
    save(&app, "start");
    press(&mut app, "查看演示");
    assert_eq!(app.page, Page::Overview);
    assert_eq!(app.selection.len(), 4);
    save(&app, "overview");
    snapshot(&app, "compact", 880., 610.);
    for _ in 0..6 {
        let _ = app.update(Msg::Zoom(1));
    }
    assert_eq!(app.zoom, 1.4);
    let _ = app.update(Msg::Zoom(0));
    assert_eq!(app.zoom, 1.);
    press(&mut app, "项目");
    assert_eq!(app.page, Page::Category(Kind::Project));
    save(&app, "projects");
    snapshot(&app, "compact-projects", 820., 540.);
    let _ = app.update(Msg::Search("pixel".into()));
    assert!(ui(&app, 1220., 800.).find("pixel-forge").is_ok());
    press(&mut app, "休眠…");
    assert_eq!(app.selection.len(), 3);
    assert_eq!(app.page, Page::Preview);
    let _ = app.update(Msg::Review);
    assert!(app.modal.is_none());
    save(&app, "preview");
    press(&mut app, "全盘");
    assert_eq!(app.page, Page::Map);
    save(&app, "map");
    let mut sim = ui(&app, 1220., 800.);
    sim.point_at(iced::Point::new(250., 127.));
    sim.simulate([iced::Event::Mouse(iced::mouse::Event::ButtonPressed(
        iced::mouse::Button::Right,
    ))]);
    let events = sim.into_messages().collect::<Vec<_>>();
    for msg in events {
        let _ = app.update(msg);
    }
    assert!(matches!(app.modal, Some(Modal::Tile(_))));
    press(&mut app, "关闭");
    assert_eq!(app.modal, None);
    let mut sim = ui(&app, 1220., 800.);
    sim.point_at(iced::Point::new(250., 127.));
    sim.simulate(iced_test::simulator::click());
    let events = sim.into_messages().collect::<Vec<_>>();
    for msg in events {
        let _ = app.update(msg);
    }
    assert_ne!(app.focus, 0);
    let _ = app.update(Msg::Escape);
    assert_eq!(app.focus, 0);
    press(&mut app, "时间线");
    assert_eq!(app.page, Page::Timeline);
    save(&app, "timeline");
    let mut sim = ui(&app, 1220., 800.);
    sim.point_at(iced::Point::new(345., 222.));
    sim.simulate(iced_test::simulator::click());
    let events = sim.into_messages().collect::<Vec<_>>();
    for msg in events {
        let _ = app.update(msg);
    }
    assert_ne!(app.point, 11);

    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("小型工程");
    let modules = project.join("node_modules");
    fs::create_dir_all(&modules).unwrap();
    fs::write(project.join("package.json"), "{}").unwrap();
    fs::write(project.join("package-lock.json"), "{}").unwrap();
    fs::write(modules.join("bundle.js"), vec![42u8; 2 << 20]).unwrap();
    let _ = app.update(Msg::Folder(Some(dir.path().to_owned())));
    settle(&mut app);
    assert!(!app.report.as_ref().unwrap().demo);
    assert_eq!(app.history.len(), 1);
    let _ = app.update(Msg::Refresh);
    settle(&mut app);
    assert_eq!(app.history.len(), 2);
    press(&mut app, "项目");
    press(&mut app, "休眠…");
    assert_eq!(app.selection.len(), 1);
    press(&mut app, "清理…");
    assert_eq!(app.modal, Some(Modal::Confirm(false)));
    save(&app, "confirm");
    snapshot(&app, "compact-confirm", 820., 540.);
    press(&mut app, "确认清理");
    assert!(app.busy.is_none() && modules.exists());
    let _ = app.update(Msg::Clear);
    assert_eq!(app.selection.len(), 1);
    press(&mut app, "取消");
    assert!(app.modal.is_none() && modules.exists());
    press(&mut app, "清理…");
    let _ = app.update(Msg::Acknowledge(true));
    press(&mut app, "确认清理");
    settle(&mut app);
    assert_eq!(app.page, Page::Journal);
    assert_eq!(app.log[0].command(), Some("npm ci"));
    assert!(project.join("package.json").exists() && !modules.exists());
    save(&app, "journal");
}
