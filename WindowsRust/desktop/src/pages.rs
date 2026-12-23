use crate::{ui::*, *};
use iced::{
    Alignment::{Center, End},
    Fill, Font, Length,
    widget::{button, checkbox, column, container, image, row, scrollable, space},
};
use lmd_core::{Item, Outcome, size};
use std::collections::BTreeMap;

fn category_info(kind: Kind) -> &'static str {
    match kind {
        Kind::Project => {
            "可按锁文件或源码重建的项目产物。项目沉睡满 30 天且近期没有改动时才会预选。"
        }
        Kind::Media => "按文件名和体积识别的编号图片序列。保留所有原始素材。",
        Kind::Cache => "由开发工具管理的共享缓存。实际清除范围由工具决定，未计入预计释放量。",
        Kind::Model => "共享权重请通过模型管理器管理。独立模型文件可以移入回收站。",
        Kind::Large => "普通文件从 100 MB 起，安装包和磁盘映像从 20 MB 起。虚拟磁盘仅供查看。",
        Kind::App => "按安装目录统计占用。如需卸载，请在 Windows 设置中管理。",
        Kind::Data => "应用数据可能包含个人文件，请在对应应用中管理。",
        _ => "Windows 系统文件。请通过系统存储设置管理。",
    }
}

fn description(k: Kind, n: usize) -> String {
    match k {
        Kind::Project => format!("{n} 项依赖与构建产物"),
        Kind::Media => format!("{n} 组图片序列"),
        Kind::Cache => format!("{n} 个缓存位置"),
        Kind::Model => format!("{n} 个仓库与权重"),
        Kind::Large => format!("{n} 个文件"),
        Kind::App => "按安装目录统计".into(),
        Kind::Data => "在对应应用中管理".into(),
        Kind::System => "Windows 系统文件".into(),
        Kind::Other => "查看空间方块图".into(),
    }
}
fn delta(v: i64) -> String {
    format!(
        "{}{}",
        if v < 0 {
            "−"
        } else if v > 0 {
            "+"
        } else {
            ""
        },
        size(v.unsigned_abs())
    )
}
fn item_row(id: usize, i: &Item, checked: bool, indent: bool) -> El<'static> {
    let check: El = if i.selectable {
        checkbox(checked)
            .size(18)
            .on_toggle(move |_| Msg::Toggle(id))
            .into()
    } else {
        icon('\u{e72e}', SUB, 15.).into()
    };
    let (label, color) = match i.treatment {
        Treatment::Guide => ("仅指引", SUB),
        Treatment::Rebuild => ("可再生", BLUE),
        Treatment::Managed => ("工具管理", ORANGE),
        Treatment::Personal => ("个人文件", GREEN),
    };
    let mut content = column![
        row![bold(&i.title, 15.), tag(label, color)]
            .align_y(Center)
            .spacing(9),
        note(&i.reason),
        t(&i.path, 13., SUB)
    ]
    .spacing(4)
    .width(Fill);
    if let Some(why) = &i.warning {
        content = content.push(t(why, 13., ORANGE));
    }
    if let Some(cmd) = &i.restore {
        content = content.push(
            button(t(format!("恢复   {cmd}    ·    复制"), 13., BLUE))
                .style(style(CLEAR, 5.))
                .padding(0)
                .on_press(Msg::Copy(cmd.clone())),
        );
    }
    let mut rhs = column![bold(size(i.bytes), 15.)].align_x(End).spacing(4);
    if i.treatment == Treatment::Rebuild && i.estimate != Some(i.bytes) {
        rhs = rhs.push(note(format!(
            "预计 {}",
            i.estimate.map(size).unwrap_or("未知".into())
        )));
    }
    rhs = rhs.push(
        button(icon('\u{e8c8}', SUB, 14.))
            .style(style(CLEAR, 6.))
            .padding(5)
            .on_press(Msg::Copy(i.path.clone())),
    );
    row![
        container(check)
            .width(22)
            .padding(iced::Padding::default().top(3)),
        content,
        rhs
    ]
    .spacing(9)
    .padding(iced::Padding::from([12, 6]).left(if indent { 31 } else { 5 }))
    .into()
}

impl App {
    pub fn start(&self, compact: bool, h: f32) -> El<'_> {
        let mut list = column![
            space().height(((h - 690.) * 0.35).clamp(4., 100.)),
            image(self.icon.clone()).width(86).height(86),
            bold("选择要分析的位置", 28.),
            t("扫描只统计占用，核对清单并确认后才会清理。", 14., SUB),
            space().height(6),
            row![
                action("选择文件夹", Some(Msg::Pick), BLUE),
                action("查看演示", Some(Msg::Demo), LINE)
            ]
            .spacing(13),
            space().height(19),
            container(bold("本地磁盘与移动设备", 14.).color(SUB)).width(Fill)
        ]
        .align_x(Center)
        .spacing(13)
        .max_width(674);
        for d in &self.volumes {
            let name = if d.label.is_empty() {
                if d.fixed {
                    "本地磁盘"
                } else {
                    "移动设备"
                }
            } else {
                &d.label
            };
            let used = 1. - d.free as f32 / d.total.max(1) as f32;
            let line = row![
                bold(format!("{name}  ({})", &d.root[..2]), 16.),
                gap(),
                note(format!("{} 可用，共 {}", size(d.free), size(d.total)))
            ]
            .align_y(Center);
            let data = column![line, bar(used, 8., if used > 0.9 { RED } else { BLUE })]
                .spacing(10)
                .width(Fill);
            let content = row![
                icon('\u{eda2}', BLUE, 24.),
                data,
                icon('\u{e76c}', SUB, 13.)
            ]
            .align_y(Center)
            .spacing(20);
            list = list.push(
                button(content)
                    .padding([17, 20])
                    .width(Fill)
                    .style(style(PAPER, 16.))
                    .on_press(Msg::Scan(d.root.clone())),
            );
        }
        list = list
            .push(space().height(5))
            .push(note("也可以将文件夹拖到窗口中"));
        sheet(container(list.width(Fill)).center_x(Fill), compact)
    }
    pub fn about(&self, compact: bool) -> El<'_> {
        sheet(column![image(self.icon.clone()).width(70).height(70),bold(format!("lickmydisk  {VERSION}"),24.),
            note("Windows x64    ·    Rust / Iced"),line(),
            bold("快捷键",17.),t("Ctrl+O  选择文件夹      F5  重新扫描      Esc  返回或取消\nCtrl + / −  缩放      Ctrl+0  还原缩放",15.,INK),
            line(),note(lmd_core::LICENSE)].spacing(18),compact)
    }
    pub fn overview(&self, r: &Report, compact: bool) -> El<'_> {
        let disk = r.root.len() == 3;
        let info = column![
            note(if disk {
                format!("磁盘  {}", size(r.total))
            } else {
                format!("逻辑大小  {}", size(r.logical_bytes))
            }),
            note(if disk {
                format!("已用  {}", size(r.total.saturating_sub(r.free)))
            } else {
                format!("磁盘可用  {}", size(r.free))
            }),
            row![
                badge(GREEN),
                note(format!("扫描于 {}  ·  {}", r.at.format("%H:%M"), r.format))
            ]
            .spacing(6)
            .align_y(Center)
        ]
        .align_x(End)
        .spacing(3);
        let heading = row![
            column![
                t(
                    if disk {
                        "可用空间"
                    } else {
                        "文件夹占用"
                    },
                    16.,
                    SUB
                )
                .font(BOLD),
                metric(
                    if disk { r.free } else { r.allocated_bytes },
                    if compact { 50. } else { 60. }
                )
            ]
            .spacing(2),
            gap(),
            info
        ]
        .align_y(Center);
        let mut segments: Vec<_> = r
            .categories
            .iter()
            .filter(|&(_, &v)| v > 0)
            .map(|(&k, &v)| (k.label(), v, palette(k)))
            .collect();
        if disk {
            let extra = r
                .total
                .saturating_sub(r.free)
                .saturating_sub(r.allocated_bytes);
            if extra > 0 {
                segments.push(("未扫描 / 保留", extra, iced::color!(0xdadce2)));
            }
            segments.push(("可用", r.free, iced::color!(0xeceef1)));
        }
        let total = segments.iter().map(|(_, b, _)| *b).sum::<u64>().max(1);
        let mut stripe = row![].spacing(1).height(19).width(Fill);
        let mut legend = row![].spacing(15);
        for (pos, &(label, bytes, color)) in segments.iter().enumerate() {
            let share = ((bytes as f64 / total as f64 * 30000.) as u16).max(25);
            let radius = iced::border::Radius::default()
                .left(if pos == 0 { 6. } else { 0. })
                .right(if pos + 1 == segments.len() { 6. } else { 0. });
            stripe = stripe.push(
                container(space().height(Fill))
                    .width(Length::FillPortion(share))
                    .style(move |_| container::Style {
                        background: Some(color.into()),
                        border: iced::Border::default().rounded(radius),
                        ..Default::default()
                    }),
            );
            legend = legend.push(
                row![badge(color), note(label), t(size(bytes), 13., INK)]
                    .align_y(Center)
                    .spacing(6),
            );
        }
        let estimate = r.plan(&self.selection);
        let hint = if self.selection.is_empty() {
            "在分类中勾选条目，即可查看释放估算。".into()
        } else {
            format!("已选 {} 项，只计入可确认的释放量。", self.selection.len())
        };
        let call = container(
            row![
                column![
                    t("预计可释放", 15., SUB).font(BOLD),
                    metric(estimate.immediate, 41.),
                    note(hint)
                ]
                .spacing(2)
                .width(Fill),
                action("清理预演", Some(Msg::Page(Page::Preview)), BLUE)
            ]
            .align_y(Center),
        )
        .style(panel(PAPER, 19.))
        .padding([16, 22])
        .width(Fill);
        let mut body = column![
            heading,
            column![stripe, legend.wrap().vertical_spacing(7)].spacing(11),
            call
        ]
        .spacing(15)
        .width(Fill);
        if !disk && r.categories.get(&Kind::Other).copied().unwrap_or(0) > r.allocated_bytes / 2 {
            let mut top = column![
                row![
                    bold("占用最多", 17.),
                    gap(),
                    link("查看方块图", Msg::Drill(0))
                ]
                .align_y(Center)
            ]
            .spacing(3);
            for id in r
                .top(0)
                .into_iter()
                .filter(|&id| r.nodes[id].bytes > 0)
                .take(5)
            {
                let n = &r.nodes[id];
                let line = row![
                    icon(if n.folder { '\u{e8b7}' } else { '\u{e8a5}' }, BLUE, 15.),
                    t(&n.name, 14., INK).width(Fill),
                    bold(size(n.bytes), 14.)
                ]
                .spacing(9)
                .align_y(Center);
                top = top.push(
                    button(
                        column![
                            line,
                            bar(
                                n.bytes as f32 / r.allocated_bytes as f32,
                                5.,
                                palette(n.kind)
                            )
                        ]
                        .spacing(7),
                    )
                    .style(style(CLEAR, 9.))
                    .padding(9)
                    .width(Fill)
                    .on_press(Msg::Drill(if n.children.is_empty() { 0 } else { id })),
                );
            }
            body = body.push(top);
        }
        let mut cards = column![].spacing(12);
        for group in Kind::ALL.chunks(3) {
            let mut line = row![].spacing(12);
            for &k in group {
                let map = k == Kind::Other;
                let page = if map { Page::Map } else { Page::Category(k) };
                let title = if map && !disk {
                    "目录分布"
                } else {
                    page.title()
                };
                let amount = if map {
                    r.allocated_bytes
                } else {
                    r.categories.get(&k).copied().unwrap_or(0)
                };
                let n = r.items.iter().filter(|i| i.kind == k).count();
                let sub = if amount == 0 && n == 0 {
                    "当前范围未发现".into()
                } else {
                    description(k, n)
                };
                let head = row![
                    icon(page.glyph(), if map { BLUE } else { palette(k) }, 17.),
                    bold(title, 15.),
                    gap(),
                    icon('\u{e76c}', SUB, 12.)
                ]
                .align_y(Center)
                .spacing(9);
                let tile = column![
                    head,
                    t(size(amount), if compact { 24. } else { 28. }, INK).font(Font {
                        weight: iced::font::Weight::Semibold,
                        ..Font::with_name("Segoe UI")
                    }),
                    note(sub)
                ]
                .spacing(5);
                line = line.push(
                    button(tile)
                        .style(style(PAPER, 16.))
                        .padding(if compact { 11 } else { 13 })
                        .width(Fill)
                        .on_press(Msg::Page(page)),
                );
            }
            cards = cards.push(line);
        }
        body = body.push(cards);
        if !r.demo {
            body=body.push(note(format!("{} 个文件   ·   {} 个目录   ·   跳过 {} 项   ·   无法访问 {} 个目录   ·   {} 项分配量未知",
                r.files,r.directories,r.skipped,r.denied,r.unknown_sizes)));
        }
        sheet(body, compact)
    }

    pub fn category(&self, r: &Report, kind: Kind, compact: bool) -> El<'_> {
        let bytes = r.categories.get(&kind).copied().unwrap_or_default();
        let mut heading = row![metric(bytes, 43.), note("占用空间"), gap()]
            .spacing(10)
            .align_y(Center);
        if !r.demo && matches!(kind, Kind::App | Kind::System) {
            heading = heading.push(action(
                if kind == Kind::App {
                    "管理已安装的应用"
                } else {
                    "打开存储设置"
                },
                Some(Msg::Settings(kind)),
                PAPER,
            ));
        }
        let mut body = column![
            heading,
            t(category_info(kind), 14., SUB),
            space().height(12)
        ]
        .spacing(7);
        let query = self.query.trim().to_lowercase();
        let has = |s: &str| query.is_empty() || s.to_lowercase().contains(&query);
        let count;
        if matches!(kind, Kind::App | Kind::Data | Kind::System) {
            let mut todo = vec![0];
            let mut ids = vec![];
            while let Some(id) = todo.pop() {
                let n = &r.nodes[id];
                let generic = matches!(
                    n.name.to_ascii_lowercase().as_str(),
                    "program files"
                        | "program files (x86)"
                        | "appdata"
                        | "local"
                        | "locallow"
                        | "roaming"
                        | "windows"
                        | "programdata"
                );
                if n.kind == kind && (n.children.is_empty() || id != 0 && !generic) {
                    if n.bytes > 0 && has(&r.path(id)) {
                        ids.push(id);
                    }
                } else if n.kind == Kind::Other || n.kind == kind {
                    todo.extend_from_slice(&n.children);
                }
            }
            ids.sort_by_key(|&id| std::cmp::Reverse(r.nodes[id].bytes));
            count = ids.len();
            for id in ids.into_iter().take(self.limit) {
                let n = &r.nodes[id];
                let content = row![
                    icon(glyph(kind), palette(kind), 18.),
                    column![bold(&n.name, 16.), note(r.path(id))]
                        .spacing(5)
                        .width(Fill),
                    bold(size(n.bytes), 15.)
                ]
                .spacing(14)
                .align_y(Center);
                body = body
                    .push(
                        button(content)
                            .padding(12)
                            .width(Fill)
                            .style(style(CLEAR, 9.))
                            .on_press(Msg::Drill(id)),
                    )
                    .push(line());
            }
        } else {
            let mut groups: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
            for (id, i) in r.items.iter().enumerate() {
                if i.kind == kind && (has(&i.title) || has(&i.path) || has(&i.group)) {
                    groups.entry(&i.group).or_default().push(id);
                }
            }
            count = groups.values().map(Vec::len).sum();
            let mut groups = groups
                .into_iter()
                .map(|(group, ids)| {
                    let bytes = ids.iter().map(|&id| r.items[id].bytes).sum::<u64>();
                    (group, ids, bytes)
                })
                .collect::<Vec<_>>();
            groups.sort_by_key(|g| std::cmp::Reverse(g.2));
            let mut pos = 0;
            for (group, ids, bytes) in groups {
                if pos >= self.limit {
                    break;
                }
                let project = kind == Kind::Project;
                let grouped = project || ids.len() > 1;
                let closed =
                    grouped && (self.folded.contains(group) ^ (pos >= 10 && query.is_empty()));
                if grouped {
                    let name = group.rsplit('\\').next().unwrap_or(group);
                    let mut left = row![bold(name, 16.)].spacing(9).align_y(Center);
                    if let Some(days) = r.items[ids[0]].idle_days
                        && days >= 30
                    {
                        left = left.push(tag(format!("沉睡 {days} 天"), palette(Kind::App)));
                    }
                    let mut title = column![left].spacing(4).width(Fill);
                    if project {
                        title = title.push(note(group));
                    }
                    let head = row![
                        icon(if closed { '\u{e76c}' } else { '\u{e70d}' }, SUB, 13.),
                        title,
                        bold(size(bytes), 16.)
                    ]
                    .align_y(Center)
                    .spacing(11);
                    let mut group_row = row![
                        button(head)
                            .width(Fill)
                            .on_press(Msg::Fold(group.into()))
                            .padding(9)
                            .style(style(CLEAR, 8.))
                    ]
                    .spacing(8)
                    .align_y(Center);
                    if project && ids.iter().any(|&id| r.items[id].selectable) {
                        group_row = group_row.push(link("休眠…", Msg::Hibernate(group.into())));
                    }
                    body = body.push(group_row);
                }
                if !closed {
                    for &id in ids.iter().take(self.limit - pos) {
                        body = body.push(item_row(
                            id,
                            &r.items[id],
                            self.selection.contains(&id),
                            grouped,
                        ));
                    }
                }
                pos += ids.len();
                body = body.push(line());
            }
        }
        if count == 0 {
            body = body.push(
                container(note(if query.is_empty() {
                    "当前扫描范围内没有此类内容"
                } else {
                    "没有匹配的项目"
                }))
                .center_x(Fill)
                .padding(38),
            );
        } else if count > self.limit {
            body = body.push(link(
                format!("显示更多（剩余 {} 项）", count - self.limit),
                Msg::More,
            ));
        }
        sheet(body, compact)
    }
}

impl App {
    fn groups<'a>(&self, r: &'a Report) -> BTreeMap<&'a str, Vec<usize>> {
        let mut groups: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for &id in &self.selection {
            groups.entry(&r.items[id].action).or_default().push(id);
        }
        groups
    }
    pub fn preview(&self, r: &Report, compact: bool) -> El<'_> {
        let plan = r.plan(&self.selection);
        let mut body=column![t("预计可释放",16.,SUB).font(BOLD),metric(plan.immediate,46.),
            t(if r.demo{"演示模式仅供预览，不会修改文件。"}else{"请核对每项的完整路径和处理方式。项目产物与工具缓存将永久清除，个人文件只进回收站。"},14.,SUB)].spacing(8);
        if plan.additional > 0 {
            body = body.push(t(
                format!("组合选择额外计入 {} 的共享文件。", size(plan.additional)),
                14.,
                BLUE,
            ));
        }
        if plan.unknown > 0 {
            body = body.push(note(format!(
                "有 {} 项无法完整估算，仅计入已确认的空间。",
                plan.unknown
            )));
        }
        if plan.recycled > 0 {
            body = body.push(note(format!(
                "个人文件共 {}，移入回收站后仍会占用磁盘。",
                size(plan.recycled)
            )));
        }
        if self.selection.is_empty() {
            let empty = column![
                bold("还没有选择项目", 19.),
                note("从分类页勾选，或查看全盘方块图。"),
                row![
                    action(
                        "查看项目",
                        Some(Msg::Page(Page::Category(Kind::Project))),
                        BLUE
                    ),
                    link("全盘", Msg::Drill(0))
                ]
                .align_y(Center)
                .spacing(10)
            ]
            .spacing(12);
            body = body.push(space().height(16)).push(
                container(empty)
                    .padding(24)
                    .width(Fill)
                    .style(panel(PAPER, 16.)),
            );
        }
        for (action, ids) in self.groups(r) {
            body = body
                .push(space().height(10))
                .push(
                    row![bold(action, 17.), gap(), note(format!("{} 项", ids.len()))]
                        .align_y(Center),
                )
                .push(line());
            for id in ids {
                body = body.push(item_row(id, &r.items[id], true, false));
            }
        }
        sheet(body, compact)
    }
    pub fn footer(&self, r: &Report) -> El<'_> {
        let plan = r.plan(&self.selection);
        let mut controls = row![
            column![
                bold(format!("已选 {} 项", self.selection.len()), 15.),
                note(format!("预计释放 {}", size(plan.immediate)))
            ]
            .spacing(2),
            gap()
        ]
        .align_y(Center)
        .spacing(10);
        if !self.selection.is_empty() {
            controls = controls.push(link("清空选择", Msg::Clear));
        } else if r.items.iter().any(|i| i.suggested) {
            controls = controls.push(link("恢复建议", Msg::SelectDefault));
        }
        if self.page == Page::Preview {
            controls = controls.push(action("返回", Some(Msg::Back), LINE));
            if !self.selection.is_empty() && !r.demo {
                controls = controls.push(action("清理…", Some(Msg::Review), BLUE));
            }
        } else {
            controls = controls.push(action("清理预演", Some(Msg::Page(Page::Preview)), BLUE));
        }
        container(
            container(controls)
                .style(panel(PAPER, 16.))
                .padding([12, 18])
                .width(Fill),
        )
        .padding([10, 18])
        .into()
    }
    pub fn dialog_view(&self, r: &Report, modal: Modal, h: f32) -> El<'_> {
        if let Modal::Tile(id) = modal {
            let n = &r.nodes[id];
            let mut buttons = row![link("复制路径", Msg::Copy(r.path(id))), gap()]
                .spacing(8)
                .align_y(Center);
            if let Some(i) = n.item
                && r.items[i].selectable
            {
                buttons = buttons.push(action(
                    if self.selection.contains(&i) {
                        "从预演移除"
                    } else {
                        "加入清理预演"
                    },
                    Some(Msg::Toggle(i)),
                    BLUE,
                ));
            }
            if !n.children.is_empty() {
                buttons = buttons.push(action("打开目录", Some(Msg::Drill(id)), BLUE));
            }
            buttons = buttons.push(action("关闭", Some(Msg::Cancel), PAPER));
            return column![
                bold(short(&n.name, 42), 20.),
                scrollable(t(r.path(id), 15., INK)).height(70),
                note(format!(
                    "占用 {}    ·    逻辑大小 {}    ·    {}",
                    size(n.bytes),
                    size(n.logical),
                    n.kind.label()
                )),
                buttons
            ]
            .spacing(14)
            .into();
        }
        let ack = modal == Modal::Confirm(true);
        let mut list = column![].spacing(10);
        for (action, ids) in self.groups(r) {
            list = list.push(row![
                bold(action, 15.),
                gap(),
                note(format!("{} 项", ids.len()))
            ]);
            for id in ids {
                let i = &r.items[id];
                list = list
                    .push(row![t(&i.path, 14., INK).width(Fill), note(size(i.bytes))].spacing(15));
            }
        }
        let mut body = column![
            row![
                bold(format!("清理 {} 项", self.selection.len()), 22.),
                gap(),
                bold(
                    format!("预计释放 {}", size(r.plan(&self.selection).immediate)),
                    15.
                )
                .color(SUB)
            ]
            .align_y(Center),
            note("执行前会重新核对每个目标，跳过已变化或正被占用的项目。"),
            line(),
            scrollable(container(list).padding([4, 9]))
                .height((80. + self.selection.len() as f32 * 49.).min((h - 324.).clamp(65., 344.))),
            line()
        ]
        .spacing(13);
        if self.permanent() {
            body = body.push(
                checkbox(ack)
                    .label("我已了解项目产物和工具缓存清除后不能撤销。")
                    .size(19)
                    .text_size(15)
                    .font(BOLD)
                    .spacing(9)
                    .on_toggle(Msg::Acknowledge),
            );
        }
        if r.picked(&self.selection)
            .any(|i| i.treatment == Treatment::Personal)
        {
            body = body.push(note("个人文件可从 Windows 回收站还原，不会清空回收站。"));
        }
        body.push(
            row![
                gap(),
                action("取消", Some(Msg::Cancel), PAPER),
                action(
                    "确认清理",
                    (ack || !self.permanent()).then_some(Msg::Execute),
                    RED
                )
            ]
            .spacing(12),
        )
        .into()
    }
    pub fn journal_view(&self, compact: bool) -> El<'_> {
        let mut body = column![].spacing(15);
        if let Some(result) = &self.last {
            let summary = column![
                bold(
                    if result.stopped {
                        "清理已停止"
                    } else {
                        "清理结果"
                    },
                    19.
                ),
                t(
                    format!(
                        "完成 {} 项   ·   跳过或未完成 {} 项   ·   磁盘可用空间变化 {}",
                        result.completed,
                        result.entries.len() - result.completed,
                        delta(result.net_bytes)
                    ),
                    14.,
                    SUB
                )
            ]
            .width(Fill)
            .spacing(9);
            let mut banner = row![summary].align_y(Center).spacing(8);
            if self.report.is_some() {
                banner = banner.push(action("查看概览", Some(Msg::Page(Page::Overview)), BLUE));
            }
            body = body.push(container(banner).padding(20).style(panel(PAPER, 16.)));
        }
        body = body.push(bold("操作与恢复", 21.)).push(note(
            "恢复命令仅供复制。请先核实项目来源，再在对应项目中运行。",
        ));
        if self.log.is_empty() {
            body = body.push(
                container(note("暂无清理记录"))
                    .padding(22)
                    .width(Fill)
                    .style(panel(PAPER, 13.)),
            );
        }
        for e in &self.log {
            let heading = row![
                tag(
                    &e.status_text,
                    if e.status == Outcome::Done {
                        GREEN
                    } else {
                        ORANGE
                    }
                ),
                bold(&e.action, 15.),
                gap(),
                note(e.at.format("%Y-%m-%d %H:%M:%S").to_string())
            ]
            .spacing(9)
            .align_y(Center);
            let path = row![
                t(&e.path, 14., INK).width(Fill),
                link("复制路径", Msg::Copy(e.path.clone()))
            ]
            .spacing(9)
            .align_y(Center);
            let mut entry = column![heading, path, note(&e.message)].spacing(5);
            if let Some(cmd) = e.command() {
                let restore = row![
                    column![t(cmd, 14., BLUE).font(BOLD), note(&e.group)]
                        .spacing(3)
                        .width(Fill),
                    link("复制恢复命令", Msg::Copy(cmd.into()))
                ]
                .align_y(Center);
                entry = entry.push(container(restore).style(panel(PAPER, 9.)).padding(11));
            }
            body = body.push(entry).push(line());
        }
        sheet(body, compact)
    }
}
