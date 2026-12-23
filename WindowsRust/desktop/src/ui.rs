use crate::*;
use iced::{
    Alignment::Center,
    Border, Color, Fill, Font, Length, Shadow, Vector, font,
    widget::{
        self, button, column, container, image, opaque, progress_bar, row, scrollable, space,
        stack, text, text_input, tooltip,
    },
};
use lmd_core::{size, units};
pub const FONT: Font = Font::with_name("Microsoft YaHei UI");
pub const BOLD: Font = Font {
    weight: font::Weight::Bold,
    ..FONT
};
const DIGITS: Font = Font {
    weight: font::Weight::Semibold,
    ..Font::with_name("Segoe UI")
};
pub const INK: Color = iced::color!(0x25262c);
pub const SUB: Color = iced::color!(0x707583);
pub const BLUE: Color = iced::color!(0x207dfa);
pub const GREEN: Color = iced::color!(0x1baf5a);
pub const ORANGE: Color = iced::color!(0xb2620d);
pub const RED: Color = iced::color!(0xd93832);
pub const PAPER: Color = iced::color!(0xf5f5f7);
pub const LINE: Color = iced::color!(0xe9eaf0);
pub const WHITE: Color = Color::WHITE;
pub const CLEAR: Color = Color::TRANSPARENT;
pub fn tint(c: Color, v: f32) -> Color {
    Color::from_rgb(
        c.r + (1. - c.r) * v,
        c.g + (1. - c.g) * v,
        c.b + (1. - c.b) * v,
    )
}
pub fn palette(k: Kind) -> Color {
    [
        iced::color!(0x2885ff),
        iced::color!(0xff345c),
        iced::color!(0xff9126),
        iced::color!(0xca32de),
        iced::color!(0xb38c6c),
        iced::color!(0x695cff),
        iced::color!(0x14bbcb),
        iced::color!(0x888a93),
        iced::color!(0xb9bbc3),
    ][k as usize]
}
pub fn glyph(k: Kind) -> char {
    [
        '\u{e90f}', '\u{e8b2}', '\u{e7b8}', '\u{e950}', '\u{e8a5}', '\u{e71d}', '\u{e8f1}',
        '\u{e770}', '\u{e8b7}',
    ][k as usize]
}
pub fn icon<'a>(code: char, c: Color, sz: f32) -> widget::Text<'a> {
    text(code.to_string())
        .font(Font::with_name("Segoe Fluent Icons"))
        .size(sz)
        .color(c)
}
pub fn t<'a>(content: impl Into<String>, sz: f32, c: Color) -> widget::Text<'a> {
    text(content.into())
        .size(sz)
        .font(FONT)
        .color(c)
        .wrapping(text::Wrapping::WordOrGlyph)
}
pub fn bold<'a>(content: impl Into<String>, sz: f32) -> widget::Text<'a> {
    t(content, sz, INK).font(BOLD)
}
pub fn note<'a>(content: impl Into<String>) -> widget::Text<'a> {
    t(content, 13., SUB)
}
pub fn metric(bytes: u64, sz: f32) -> El<'static> {
    let (n, u) = units(bytes);
    row![
        t(n, sz, INK).font(DIGITS),
        container(t(u, (sz * 0.45).max(15.), SUB).font(DIGITS))
            .padding(iced::Padding::default().bottom(sz * 0.11))
    ]
    .spacing(6)
    .align_y(iced::Alignment::End)
    .into()
}
pub fn gap() -> widget::Space {
    space().width(Fill)
}
pub fn line() -> El<'static> {
    container(space().height(1).width(Fill))
        .style(panel(LINE, 0.))
        .into()
}
pub fn panel(bg: Color, r: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(bg.into()),
        border: Border::default().rounded(r),
        ..Default::default()
    }
}
pub fn style(bg: Color, r: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let strong = bg == BLUE || bg == RED || bg == iced::color!(0x2865e7);
        let c = match status {
            button::Status::Hovered if strong => tint(bg, 0.11),
            button::Status::Pressed if strong => tint(bg, 0.19),
            button::Status::Hovered => iced::color!(0xe9edf5),
            button::Status::Pressed => iced::color!(0xdce3f0),
            button::Status::Disabled => iced::color!(0xc0c4cc),
            _ => bg,
        };
        button::Style {
            background: Some(c.into()),
            border: Border::default().rounded(r),
            text_color: if strong { WHITE } else { INK },
            ..Default::default()
        }
    }
}
pub fn action(label: &str, msg: Option<Msg>, bg: Color) -> El<'static> {
    let fg = if bg == BLUE || bg == RED || msg.is_none() {
        WHITE
    } else {
        INK
    };
    button(t(label, 15., fg).font(BOLD))
        .on_press_maybe(msg)
        .padding([10, 19])
        .style(style(bg, 24.))
        .into()
}
pub fn link(label: impl Into<String>, msg: Msg) -> El<'static> {
    button(t(label, 14., BLUE))
        .padding([5, 9])
        .on_press(msg)
        .style(style(CLEAR, 8.))
        .into()
}
pub fn tag(label: impl Into<String>, c: Color) -> El<'static> {
    container(t(label, 12., c).font(BOLD))
        .padding([3, 8])
        .style(panel(tint(c, 0.89), 10.))
        .into()
}
pub fn tool(g: char, msg: Msg, label: &str) -> El<'static> {
    tooltip(
        button(icon(g, INK, 16.))
            .padding(10)
            .on_press(msg)
            .style(style(PAPER, 24.)),
        container(t(label, 13., WHITE))
            .padding([5, 9])
            .style(panel(INK, 6.)),
        tooltip::Position::Bottom,
    )
    .gap(5)
    .into()
}
pub fn short(s: &str, max: usize) -> String {
    let mut iter = s.chars();
    if s.chars().count() <= max {
        return s.into();
    }
    let first = iter.by_ref().take(max / 3).collect::<String>();
    let end = iter
        .rev()
        .take(max * 2 / 3 - 1)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<String>();
    format!("{first}…{end}")
}
pub fn bar(value: f32, height: f32, color: Color) -> El<'static> {
    progress_bar(0.0..=1., value)
        .girth(height)
        .style(move |_| progress_bar::Style {
            background: iced::color!(0xe3e5ea).into(),
            bar: color.into(),
            border: Border::default().rounded(height / 2.),
        })
        .into()
}
pub fn sheet<'a>(content: impl Into<El<'a>>, compact: bool) -> El<'a> {
    let content = container(content)
        .width(Fill)
        .max_width(1030)
        .padding([14, if compact { 21 } else { 42 }]);
    scrollable(
        container(content)
            .center_x(Fill)
            .padding(iced::Padding::default().bottom(10)),
    )
    .id("sheet")
    .height(Fill)
    .width(Fill)
    .into()
}
pub fn badge(c: Color) -> El<'static> {
    container(space().width(9).height(9))
        .style(panel(c, 5.))
        .into()
}
impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Self::Start => "选择位置",
            Self::Overview => "概览",
            Self::Category(k) => k.label(),
            Self::Map => "全盘",
            Self::Timeline => "时间线",
            Self::Preview => "清理清单",
            Self::Journal => "清理记录",
            Self::About => "关于",
        }
    }
    pub fn glyph(self) -> char {
        match self {
            Self::Start => '\u{eda2}',
            Self::Overview => '\u{e9d9}',
            Self::Category(k) => glyph(k),
            Self::Map => '\u{eca5}',
            Self::Timeline => '\u{e9d2}',
            Self::Preview => '\u{e9f9}',
            Self::Journal => '\u{e81c}',
            Self::About => '\u{e946}',
        }
    }
}
impl App {
    pub fn view(&self) -> El<'_> {
        widget::responsive(|bounds| {
            self.layout(bounds.width < 1060. || bounds.height < 725., bounds.height)
        })
        .into()
    }
    fn nav(&self, page: Page, compact: bool) -> El<'static> {
        let active = self.page == page;
        let bg = if active {
            iced::color!(0x2865e7)
        } else {
            CLEAR
        };
        let c = if active {
            WHITE
        } else if let Page::Category(k) = page {
            palette(k)
        } else {
            BLUE
        };
        let mut label = row![
            icon(page.glyph(), c, 16.),
            t(
                page.title(),
                if compact { 14. } else { 15. },
                if active { WHITE } else { INK }
            )
            .font(if active { BOLD } else { FONT }),
            gap()
        ]
        .spacing(if compact { 6 } else { 10 })
        .align_y(Center);
        if let Page::Category(k) = page
            && let Some(r) = &self.report
            && let Some(&bytes) = r.categories.get(&k)
        {
            label = label.push(t(size(bytes), 12., if active { WHITE } else { SUB }));
        }
        button(label)
            .width(Fill)
            .padding(if compact { [5, 8] } else { [8, 11] })
            .on_press(Msg::Page(page))
            .style(style(bg, 9.))
            .into()
    }
    fn sidebar(&self, compact: bool) -> El<'_> {
        let heading = |label| {
            container(t(label, 12., SUB)).padding(
                iced::Padding::default()
                    .left(11)
                    .top(if compact { 5 } else { 12 })
                    .bottom(3),
            )
        };
        let brand = row![
            image(self.icon.clone()).width(31).height(31),
            t("lickmydisk", 17., INK).font(DIGITS)
        ]
        .align_y(Center)
        .spacing(10);
        let mut links = column![].spacing(2);
        if self.report.is_some() {
            links = links
                .push(self.nav(Page::Overview, compact))
                .push(heading("空间分类"));
            for &kind in &Kind::ALL[..8] {
                links = links.push(self.nav(Page::Category(kind), compact));
            }
            links = links
                .push(heading("透视"))
                .push(self.nav(Page::Map, compact))
                .push(self.nav(Page::Timeline, compact))
                .push(self.nav(Page::Preview, compact))
                .push(self.nav(Page::Journal, compact))
                .push(heading("扫描"))
                .push(self.nav(Page::Start, compact));
        } else {
            links = links
                .push(self.nav(Page::Start, compact))
                .push(self.nav(Page::Journal, compact))
                .push(
                    button(
                        row![icon('\u{e768}', BLUE, 16.), t("查看演示", 15., INK)]
                            .align_y(Center)
                            .spacing(10),
                    )
                    .style(style(CLEAR, 9.))
                    .width(Fill)
                    .padding([8, 11])
                    .on_press(Msg::Demo),
                );
        }
        let about = button(
            row![
                note(format!("lickmydisk  {VERSION}")),
                gap(),
                icon('\u{e946}', SUB, 14.)
            ]
            .align_y(Center),
        )
        .on_press(Msg::Page(Page::About))
        .width(Fill)
        .style(style(CLEAR, 9.))
        .padding(9);
        container(
            column![
                container(brand).padding([6, 9]),
                scrollable(links)
                    .direction(scrollable::Direction::Vertical(
                        scrollable::Scrollbar::new().width(4).scroller_width(4),
                    ))
                    .height(Fill),
                about
            ]
            .spacing(10),
        )
        .height(Fill)
        .width(if compact { 194 } else { 210 })
        .padding(10)
        .style(panel(iced::color!(0xf8f8fa), 0.))
        .into()
    }
    fn layout(&self, compact: bool, height: f32) -> El<'_> {
        let main = if let Some(busy) = &self.busy {
            self.working(busy)
        } else {
            let mut header = row![bold(self.page.title(), 18.)]
                .spacing(10)
                .align_y(Center);
            let in_report =
                self.report.is_some() && !matches!(self.page, Page::Start | Page::About);
            if let Some(r) = &self.report
                && in_report
            {
                if r.demo {
                    header = header.push(tag("演示数据", ORANGE));
                }
                header = header.push(tooltip(
                    note(short(&r.root, if compact { 19 } else { 38 })),
                    container(note(&r.root)).style(panel(PAPER, 8.)).padding(8),
                    tooltip::Position::Bottom,
                ));
            }
            header = header.push(gap());
            if let Page::Category(_) = self.page {
                header = header.push(
                    text_input("搜索名称或路径", &self.query)
                        .on_input(Msg::Search)
                        .size(16)
                        .padding([7, 12])
                        .width(if compact { 163 } else { 228 }),
                );
                if !self.query.is_empty() {
                    header = header.push(tool('\u{e711}', Msg::Search(String::new()), "清空搜索"));
                }
            }
            if self.page == Page::Start
                || in_report && self.report.as_ref().is_some_and(|r| !r.demo)
            {
                header = header.push(tool('\u{e72c}', Msg::Refresh, "刷新  F5"));
            }
            if in_report {
                header = header.push(tool('\u{e74e}', Msg::Export, "导出 JSON 报告"));
            }
            header = header.push(tool('\u{e8b7}', Msg::Pick, "选择文件夹  Ctrl+O"));
            let mut body = column![container(header).height(59).padding([0, 20]).center_y(59)];
            if let Some(msg) = &self.notice {
                body = body.push(
                    container(
                        row![
                            t(msg, 14., ORANGE).width(Fill),
                            link("关闭", Msg::NoticeOff)
                        ]
                        .align_y(Center),
                    )
                    .padding([6, 18])
                    .style(panel(tint(ORANGE, 0.92), 10.)),
                );
            }
            let view = match (self.page, self.report.as_ref()) {
                (Page::About, _) => self.about(compact),
                (Page::Journal, _) => self.journal_view(compact),
                (Page::Overview, Some(r)) => self.overview(r, compact),
                (Page::Category(k), Some(r)) => self.category(r, k, compact),
                (Page::Preview, Some(r)) => self.preview(r, compact),
                (Page::Map, Some(r)) => self.map(r),
                (Page::Timeline, _) => self.timeline(compact),
                _ => self.start(compact, height),
            };
            body = body.push(view);
            if let Some(r) = self.report.as_deref()
                && matches!(self.page, Page::Preview | Page::Category(_) | Page::Map)
            {
                body = body.push(self.footer(r));
            }
            row![
                self.sidebar(compact),
                container(space().width(1).height(Fill)).style(panel(LINE, 0.)),
                body.width(Fill).height(Fill)
            ]
            .into()
        };
        let mut layers = stack![
            container(main)
                .width(Fill)
                .height(Fill)
                .style(panel(WHITE, 0.))
        ];
        if let Some(modal) = self.modal
            && let Some(r) = &self.report
        {
            let content = self.dialog_view(r, modal, height);
            let dialog = container(content)
                .max_width(705)
                .width(Fill)
                .padding(24)
                .style(|_| container::Style {
                    shadow: Shadow {
                        color: Color::from_rgba(0., 0., 0., 0.17),
                        offset: Vector::new(0., 8.),
                        blur_radius: 25.,
                    },
                    ..panel(WHITE, 20.)(&Theme::Light)
                });
            layers = layers.push(opaque(
                container(dialog)
                    .padding(22)
                    .center(Fill)
                    .style(panel(Color::from_rgba(0.07, 0.09, 0.16, 0.29), 0.)),
            ));
        }
        if let Some((s, _)) = &self.toast {
            layers = layers.push(
                container(
                    container(t(s, 14., WHITE))
                        .padding([9, 18])
                        .style(panel(INK, 22.)),
                )
                .center_x(Fill)
                .padding(12),
            );
        }
        layers.into()
    }
    fn working(&self, work: &Busy) -> El<'_> {
        let p = work.progress.lock().unwrap().clone();
        let title = if work.cancel.stopped() {
            "正在停止…".to_owned()
        } else if work.cleaning {
            if p.count > 0 {
                format!("清理 {} / {}", p.current, p.count)
            } else {
                "正在核对清单".into()
            }
        } else if p.finalizing {
            "正在核对项目与共享文件".into()
        } else if work.after {
            "正在更新扫描结果".into()
        } else {
            "正在分析空间".into()
        };
        let mut col = column![
            image(self.icon.clone()).width(70).height(70),
            bold(title, 26.)
        ]
        .align_x(Center)
        .spacing(18)
        .max_width(560);
        if !work.cleaning {
            col = col.push(note(format!(
                "{} 个文件   ·   {} 个目录   ·   跳过 {} 项",
                p.files, p.directories, p.skipped
            )));
        }
        let value = if work.cleaning {
            (p.current as f32 - 0.5) / p.count.max(1) as f32
        } else {
            0.5 - 0.46 * (work.start.elapsed().as_secs_f32() * 2.8).cos()
        };
        let col = col
            .push(bar(value, 6., BLUE))
            .push(note(short(&p.path, 72)))
            .push(space().height(8))
            .push(action(
                if work.cleaning {
                    "停止后续操作"
                } else {
                    "取消扫描"
                },
                (!work.cancel.stopped()).then_some(Msg::Cancel),
                PAPER,
            ));
        container(col.width(Length::Fill))
            .padding(30)
            .center(Fill)
            .into()
    }
}
