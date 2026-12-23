#![windows_subsystem = "windows"]

mod charts;
mod pages;
mod snapshot;
mod ui;

use iced::{
    Element, Size, Subscription, Task, Theme, event, keyboard,
    widget::{image as picture, operation},
    window,
};
use lmd_core::{
    Cancel, Drive, Execution, Kind, LogEntry, Point, Progress, Report, Selection, Treatment, drives,
};
use std::{
    collections::BTreeSet,
    env,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

type El<'a> = Element<'a, Msg>;
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn logo() -> ::image::RgbaImage {
    ::image::load_from_memory_with_format(include_bytes!("../app.ico"), ::image::ImageFormat::Ico)
        .expect("embedded icon")
        .into_rgba8()
}
fn main() -> iced::Result {
    let ico = logo();
    let icon = window::icon::from_rgba(ico.to_vec(), ico.width(), ico.height()).ok();
    iced::application(App::boot, App::update, App::view)
        .title("lickmydisk")
        .default_font(ui::FONT)
        .theme(|_: &App| Theme::Light)
        .subscription(App::subscription)
        .scale_factor(|s| s.zoom)
        .window(window::Settings {
            size: Size::new(1220., 800.),
            min_size: Some(Size::new(820., 540.)),
            position: if snapshot::options().is_some() {
                window::Position::Specific(iced::Point::new(-16000., -16000.))
            } else {
                window::Position::Centered
            },
            icon,
            exit_on_close_request: false,
            ..Default::default()
        })
        .run()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Start,
    Overview,
    Category(Kind),
    Map,
    Timeline,
    Preview,
    Journal,
    About,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Modal {
    Confirm(bool),
    Tile(usize),
}
#[derive(Debug, Clone)]
enum Msg {
    DemoFrame(window::Screenshot),
    Capture,
    Page(Page),
    Demo,
    Pick,
    Folder(Option<PathBuf>),
    Scan(String),
    Refresh,
    Cancel,
    Tick,
    Escape,
    Close,
    Export,
    Saved(Result<bool, String>),
    Search(String),
    More,
    Fold(String),
    Toggle(usize),
    Hibernate(String),
    SelectDefault,
    Clear,
    Back,
    Review,
    Acknowledge(bool),
    Execute,
    Copy(String),
    Settings(Kind),
    Drill(usize),
    Tile(usize, bool),
    Hover(Option<usize>),
    History(usize),
    NoticeOff,
    Zoom(i8),
}
type ScanOutput = (Arc<Report>, Vec<Point>, Option<String>);
enum Finished {
    Scan(Result<ScanOutput, String>),
    Clean(Result<Execution, String>),
}
struct Busy {
    cancel: Cancel,
    progress: Arc<Mutex<Progress>>,
    result: mpsc::Receiver<Finished>,
    cleaning: bool,
    after: bool,
    start: Instant,
}
struct App {
    icon: picture::Handle,
    volumes: Vec<Drive>,
    report: Option<Arc<Report>>,
    selection: Selection,
    history: Vec<Point>,
    point: usize,
    log: Vec<LogEntry>,
    last: Option<Execution>,
    busy: Option<Busy>,
    page: Page,
    back: Page,
    modal: Option<Modal>,
    query: String,
    limit: usize,
    folded: BTreeSet<String>,
    focus: usize,
    hover: Option<usize>,
    notice: Option<String>,
    toast: Option<(String, Instant)>,
    quitting: bool,
    zoom: f32,
    dialog: bool,
    export: Option<snapshot::Export>,
}

impl App {
    fn new() -> Self {
        let img = logo();
        Self {
            icon: picture::Handle::from_rgba(img.width(), img.height(), img.into_vec()),
            volumes: drives(),
            report: None,
            selection: Selection::new(),
            history: vec![],
            point: 0,
            log: vec![],
            last: None,
            busy: None,
            page: Page::Start,
            back: Page::Overview,
            modal: None,
            query: String::new(),
            limit: 60,
            folded: BTreeSet::new(),
            focus: 0,
            hover: None,
            notice: None,
            toast: None,
            quitting: false,
            zoom: 1.,
            dialog: false,
            export: None,
        }
    }
    fn boot() -> (Self, Task<Msg>) {
        let mut app = Self::new();
        if let Some(export) = snapshot::options() {
            let (r, h) = lmd_core::demo();
            app.show(Arc::new(r), h);
            app.page = export.page;
            app.export = Some(export);
            return (app, Task::none());
        }
        let task = match env::args_os().nth(1) {
            Some(x) if x == "--demo" => app.update(Msg::Demo),
            Some(x) => app.update(Msg::Folder(Some(x.into()))),
            None => Task::none(),
        };
        (app, task)
    }
    fn subscription(&self) -> Subscription<Msg> {
        if self.export.is_some() {
            return iced::time::every(Duration::from_millis(450)).map(|_| Msg::Capture);
        }
        let events = event::listen_with(|ev, _, _| match ev {
            iced::Event::Window(window::Event::FileDropped(p)) => Some(Msg::Folder(Some(p))),
            iced::Event::Window(window::Event::CloseRequested) => Some(Msg::Close),
            iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                match key.as_ref() {
                    keyboard::Key::Named(keyboard::key::Named::Escape) => Some(Msg::Escape),
                    keyboard::Key::Named(keyboard::key::Named::F5) => Some(Msg::Refresh),
                    keyboard::Key::Character(k) if modifiers.control() => match k {
                        "o" | "O" => Some(Msg::Pick),
                        "+" | "=" => Some(Msg::Zoom(1)),
                        "-" => Some(Msg::Zoom(-1)),
                        "0" => Some(Msg::Zoom(0)),
                        _ => None,
                    },
                    _ => None,
                }
            }
            _ => None,
        });
        if self.busy.is_some() || self.toast.is_some() {
            Subscription::batch([
                events,
                iced::time::every(Duration::from_millis(90)).map(|_| Msg::Tick),
            ])
        } else {
            events
        }
    }
    fn page(&mut self, page: Page) -> Task<Msg> {
        if page == Page::Preview && self.page != Page::Preview {
            self.back = self.page;
        }
        if page == Page::Start {
            self.volumes = drives();
        }
        if page == Page::Journal {
            self.log = lmd_core::journal(None).unwrap_or_else(|e| {
                self.notice = Some(format!("无法读取操作记录  {e}"));
                vec![]
            });
        }
        if page != Page::Map {
            self.focus = 0;
        }
        self.page = page;
        self.query.clear();
        self.folded.clear();
        self.limit = 60;
        self.hover = None;
        operation::snap_to("sheet", operation::RelativeOffset::START)
    }
    fn show(&mut self, report: Arc<Report>, history: Vec<Point>) {
        self.selection = report.suggested();
        self.report = Some(report);
        self.history = history;
        self.point = self.history.len().saturating_sub(1);
        self.focus = 0;
        self.hover = None;
    }
    fn spawn(
        &mut self,
        cleaning: bool,
        after: bool,
        work: impl FnOnce(&Cancel, &mut dyn FnMut(Progress)) -> Finished + Send + 'static,
    ) {
        let cancel = Cancel::default();
        let progress = Arc::new(Mutex::new(Progress::default()));
        let (tx, result) = mpsc::channel();
        self.busy = Some(Busy {
            cancel: cancel.clone(),
            progress: progress.clone(),
            cleaning,
            after,
            result,
            start: Instant::now(),
        });
        thread::spawn(move || {
            let answer = work(&cancel, &mut |p| *progress.lock().unwrap() = p);
            let _ = tx.send(answer);
        });
    }
    fn scan(&mut self, path: String, after: bool) {
        if !after {
            self.notice = None;
            self.last = None;
        }
        self.spawn(false, after, move |cancel, progress| {
            let data = lmd_core::scan(&path, cancel, progress)
                .map(|report| {
                    let (points, error) = if cancel.stopped() {
                        (vec![], None)
                    } else {
                        match lmd_core::save(&report) {
                            Ok(h) => (h, None),
                            Err(e) => (
                                vec![Point {
                                    at: report.at,
                                    total: report.total,
                                    free: report.free,
                                    categories: report.categories.clone(),
                                }],
                                Some(format!("时间线未保存  {e}")),
                            ),
                        }
                    };
                    (Arc::new(report), points, error)
                })
                .map_err(|e| format!("{e:#}"));
            Finished::Scan(data)
        })
    }
    fn tick(&mut self) -> Task<Msg> {
        if self
            .toast
            .as_ref()
            .is_some_and(|(_, t)| t.elapsed() > Duration::from_secs(2))
        {
            self.toast = None;
        }
        let Some(busy) = &self.busy else {
            return Task::none();
        };
        let data = match busy.result.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return Task::none(),
            Err(_) => {
                if busy.cleaning {
                    Finished::Clean(Err("执行中断，请核对操作记录".into()))
                } else {
                    Finished::Scan(Err("扫描中断".into()))
                }
            }
        };
        let busy = self.busy.take().unwrap();
        if self.quitting {
            return iced::exit();
        }
        match data {
            Finished::Scan(result) => {
                if !busy.cancel.stopped() {
                    match result {
                        Ok((r, h, notice)) => {
                            if notice.is_some() {
                                self.notice = notice;
                            }
                            self.show(r, h);
                            return self.page(if busy.after {
                                Page::Journal
                            } else {
                                Page::Overview
                            });
                        }
                        Err(e) => self.notice = Some(e),
                    }
                }
                if busy.after {
                    return self.page(Page::Journal);
                }
            }
            Finished::Clean(result) => {
                match result {
                    Ok(summary) => self.last = Some(summary),
                    Err(e) => self.notice = Some(format!("已停止后续操作，请核对记录。{e}")),
                }
                self.selection.clear();
                let path = self.report.take().unwrap().root.clone();
                self.history.clear();
                self.scan(path, true);
            }
        }
        Task::none()
    }
    fn permanent(&self) -> bool {
        self.report.as_ref().is_some_and(|r| {
            r.picked(&self.selection)
                .any(|i| i.treatment != Treatment::Personal)
        })
    }
    fn toast(&mut self, s: &str) {
        self.toast = Some((s.into(), Instant::now()));
    }
    fn update(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::Capture if self.export.is_some() => {
                return window::oldest()
                    .and_then(window::screenshot)
                    .map(Msg::DemoFrame);
            }
            Msg::DemoFrame(frame) => {
                let Some(export) = self.export.as_mut() else {
                    return Task::none();
                };
                if frame.rgba.chunks_exact(4).all(|p| p == &frame.rgba[..4]) {
                    export.attempts += 1;
                    if export.attempts < 8 {
                        return Task::none();
                    }
                    std::process::exit(1)
                }
                if snapshot::save(&export.path, frame).is_err() {
                    std::process::exit(1)
                }
                self.export = None;
                return iced::exit();
            }
            Msg::Tick => return self.tick(),
            Msg::Close => {
                if let Some(busy) = &self.busy {
                    self.quitting = true;
                    busy.cancel.stop();
                    return Task::none();
                } else {
                    return iced::exit();
                }
            }
            Msg::Escape | Msg::Cancel => {
                if let Some(busy) = &self.busy {
                    busy.cancel.stop();
                } else if self.modal.take().is_none() && !self.dialog {
                    if self.page == Page::Map
                        && let Some(r) = &self.report
                    {
                        self.focus = r.nodes[self.focus].parent.unwrap_or(0);
                        self.hover = None;
                    } else if self.page == Page::Preview {
                        return self.page(self.back);
                    } else if !self.query.is_empty() {
                        self.query.clear();
                    }
                }
                return Task::none();
            }
            _ if self.busy.is_some() => return Task::none(),
            _ => (),
        }
        if self.dialog && !matches!(msg, Msg::Folder(_) | Msg::Saved(_)) {
            return Task::none();
        }
        if let Some(modal) = self.modal {
            match (modal, &msg) {
                (Modal::Confirm(_), Msg::Acknowledge(v)) => self.modal = Some(Modal::Confirm(*v)),
                (Modal::Confirm(ack), Msg::Execute)
                    if self.page == Page::Preview && (ack || !self.permanent()) =>
                {
                    if let Some(r) = self.report.clone()
                        && !r.demo
                        && !self.selection.is_empty()
                    {
                        let ids = self.selection.clone();
                        self.last = None;
                        self.notice = None;
                        self.modal = None;
                        self.spawn(true, false, move |cancel, progress| {
                            Finished::Clean(
                                lmd_core::execute(&r, &ids, cancel, progress)
                                    .map_err(|e| format!("{e:#}")),
                            )
                        });
                    }
                }
                (Modal::Tile(_), Msg::Copy(_) | Msg::Toggle(_) | Msg::Drill(_)) => {
                    self.modal = None;
                    return self.update(msg);
                }
                _ => (),
            }
            return Task::none();
        }
        match msg {
            Msg::Page(p) => return self.page(p),
            Msg::Back => return self.page(self.back),
            Msg::Demo => {
                let (r, h) = lmd_core::demo();
                self.show(Arc::new(r), h);
                self.notice = None;
                self.last = None;
                return self.page(Page::Overview);
            }
            Msg::Pick => {
                self.dialog = true;
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("选择要分析的文件夹")
                            .pick_folder()
                            .await
                            .map(|f| f.path().to_owned())
                    },
                    Msg::Folder,
                );
            }
            Msg::Folder(path) => {
                self.dialog = false;
                if let Some(p) = path {
                    if p.is_dir()
                        && let Some(s) = p.to_str()
                    {
                        self.scan(s.into(), false);
                    } else {
                        self.notice = Some("请选择本地文件夹".into());
                    }
                }
            }
            Msg::Scan(path) => self.scan(path, false),
            Msg::Refresh => {
                if self.page == Page::Start {
                    self.volumes = drives();
                } else if let Some(r) = &self.report
                    && !r.demo
                {
                    self.scan(r.root.clone(), false);
                }
            }
            Msg::Export => {
                if let Some(r) = self.report.clone() {
                    self.dialog = true;
                    let ids = self.selection.clone();
                    return Task::perform(
                        async move {
                            let file = rfd::AsyncFileDialog::new()
                                .set_title("导出报告 · 包含本地路径")
                                .add_filter("JSON", &["json"])
                                .set_file_name("lickmydisk.json")
                                .save_file()
                                .await;
                            let Some(f) = file else { return Ok(false) };
                            let json = r.json(&ids).map_err(|e| e.to_string())?;
                            f.write(json.as_bytes()).await.map_err(|e| e.to_string())?;
                            Ok(true)
                        },
                        Msg::Saved,
                    );
                }
            }
            Msg::Saved(r) => {
                self.dialog = false;
                match r {
                    Ok(true) => self.toast("报告已保存"),
                    Err(e) => self.notice = Some(e),
                    _ => (),
                }
            }
            Msg::Search(q) => {
                self.query = q;
                self.limit = 60;
                self.folded.clear();
                return operation::snap_to("sheet", operation::RelativeOffset::START);
            }
            Msg::More => self.limit += 60,
            Msg::Fold(group) => {
                if !self.folded.remove(&group) {
                    self.folded.insert(group);
                }
            }
            Msg::Toggle(id) => {
                if let Some(r) = &self.report
                    && r.items.get(id).is_some_and(|i| i.selectable)
                    && !self.selection.remove(&id)
                {
                    self.selection.insert(id);
                }
            }
            Msg::Hibernate(group) => {
                if let Some(r) = &self.report {
                    self.selection = r.hibernate(&group);
                    return self.page(Page::Preview);
                }
            }
            Msg::SelectDefault => {
                if let Some(r) = &self.report {
                    self.selection = r.suggested();
                }
            }
            Msg::Clear => self.selection.clear(),
            Msg::Review => {
                if self.page == Page::Preview
                    && !self.selection.is_empty()
                    && self.report.as_ref().is_some_and(|r| !r.demo)
                {
                    self.modal = Some(Modal::Confirm(false));
                }
            }
            Msg::Drill(id) => {
                self.focus = id;
                return self.page(Page::Map);
            }
            Msg::Tile(id, right) => {
                if let Some(r) = &self.report
                    && let Some(n) = r.nodes.get(id)
                {
                    if right {
                        self.modal = Some(Modal::Tile(id));
                    } else if n.children.iter().any(|&c| r.nodes[c].bytes > 0) {
                        self.focus = id;
                        self.hover = None;
                    } else if let Some(i) = n.item
                        && r.items[i].selectable
                    {
                        return self.update(Msg::Toggle(i));
                    } else {
                        self.modal = Some(Modal::Tile(id));
                    }
                }
            }
            Msg::Hover(id) => self.hover = id,
            Msg::History(n) => self.point = n.min(self.history.len().saturating_sub(1)),
            Msg::Copy(s) => {
                self.toast("已复制");
                return iced::clipboard::write(s);
            }
            Msg::Settings(kind) => {
                let uri = if kind == Kind::App {
                    "ms-settings:appsfeatures"
                } else {
                    "ms-settings:storagesense"
                };
                let exe =
                    Path::new(&env::var_os("SystemRoot").unwrap_or_default()).join("explorer.exe");
                if let Err(e) = std::process::Command::new(exe).arg(uri).spawn() {
                    self.notice = Some(e.to_string());
                }
            }
            Msg::NoticeOff => self.notice = None,
            Msg::Zoom(n) => {
                self.zoom = if n == 0 {
                    1.
                } else {
                    (self.zoom + 0.1 * n as f32).clamp(0.8, 1.4)
                }
            }
            _ => (),
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests;
