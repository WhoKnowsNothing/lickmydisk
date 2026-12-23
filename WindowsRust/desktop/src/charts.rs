use crate::{ui::*, *};
use iced::{
    Alignment::Center,
    Color, Fill, Point as Pos, Rectangle as Rect, Renderer, mouse,
    widget::{
        canvas,
        canvas::{Action, Frame, Geometry, Path, Stroke},
        column, container, row, space, text,
    },
};
use lmd_core::size;
use std::{cell::RefCell, rc::Rc, sync::Weak};

fn label(frame: &mut Frame, x: f32, y: f32, s: impl Into<String>, c: Color, strong: bool) {
    frame.fill_text(canvas::Text {
        content: s.into(),
        position: Pos::new(x, y),
        size: 12.5.into(),
        font: if strong { BOLD } else { FONT },
        color: c,
        shaping: text::Shaping::Advanced,
        ..Default::default()
    });
}
fn stroke(frame: &mut Frame, from: Pos, to: Pos, c: Color, width: f32) {
    frame.stroke(
        &Path::line(from, to),
        Stroke::default().with_color(c).with_width(width),
    );
}

#[derive(Clone, Copy, Debug)]
struct Block {
    node: Option<usize>,
    bytes: u64,
}
#[derive(Clone, Copy, Debug)]
struct Tile {
    block: Block,
    rect: Rect,
    nested: bool,
    kind: Kind,
}
fn tiles(r: &Report, parent: usize, bounds: Rect, level: u8, out: &mut Vec<Tile>) {
    let n = &r.nodes[parent];
    let mut group: Vec<_> = r
        .top(parent)
        .into_iter()
        .filter(|&c| r.nodes[c].bytes > 0)
        .take(170)
        .map(|c| Block {
            node: Some(c),
            bytes: r.nodes[c].bytes,
        })
        .collect();
    let rest = n
        .bytes
        .saturating_sub(group.iter().map(|b| b.bytes).sum::<u64>());
    if rest > 0 {
        group.push(Block {
            node: None,
            bytes: rest,
        });
    }
    let mut work = vec![(group.as_slice(), n.bytes, bounds)];
    while let Some((blocks, total, rect)) = work.pop() {
        if total == 0 || blocks.is_empty() || rect.width < 6. || rect.height < 6. {
            continue;
        }
        if blocks.len() > 1 {
            let mut mid = 1;
            let mut first = blocks[0].bytes;
            while mid < blocks.len() - 1
                && (2 * (first + blocks[mid].bytes)).abs_diff(total) < (2 * first).abs_diff(total)
            {
                first += blocks[mid].bytes;
                mid += 1;
            }
            let fraction = first as f32 / total as f32;
            let (mut a, mut b) = (rect, rect);
            if rect.width >= rect.height {
                a.width *= fraction;
                b.x += a.width;
                b.width -= a.width;
            } else {
                a.height *= fraction;
                b.y += a.height;
                b.height -= a.height;
            }
            work.push((&blocks[mid..], total - first, b));
            work.push((&blocks[..mid], first, a));
        } else {
            let block = blocks[0];
            let node = block.node.map(|id| &r.nodes[id]);
            let nested = level == 0
                && rect.width > 94.
                && rect.height > 87.
                && node.is_some_and(|n| n.children.iter().any(|&c| r.nodes[c].bytes > 0));
            let mut kind = node.map_or(n.kind, |n| n.kind);
            if kind == Kind::Other
                && let Some(node) = node
                && let Some(&a) = node.children.iter().max_by_key(|&&c| r.nodes[c].bytes)
                && r.nodes[a].bytes >= block.bytes / 2
            {
                kind = r.nodes[a].kind;
            }
            out.push(Tile {
                block,
                rect,
                nested,
                kind,
            });
            if nested && let Some(id) = block.node {
                tiles(
                    r,
                    id,
                    Rect {
                        x: rect.x + 4.,
                        y: rect.y + 24.,
                        width: rect.width - 8.,
                        height: rect.height - 28.,
                    },
                    1,
                    out,
                );
            }
        }
    }
}
struct Map<'a> {
    app: &'a App,
    r: &'a Arc<Report>,
}

#[derive(Default)]
struct Layout {
    report: Weak<Report>,
    size: Size,
    parent: usize,
    tiles: Rc<[Tile]>,
}

impl Map<'_> {
    fn layout(&self, state: &RefCell<Layout>, size: Size) -> Rc<[Tile]> {
        let mut saved = state.borrow_mut();
        let parent = self.app.focus;
        let report = Arc::downgrade(self.r);
        if saved.size != size || saved.parent != parent || !saved.report.ptr_eq(&report) {
            let mut out = vec![];
            tiles(self.r, parent, Rect::with_size(size), 0, &mut out);
            *saved = Layout {
                report,
                parent,
                size,
                tiles: out.into(),
            };
        }
        saved.tiles.clone()
    }
}
fn glyph_width(c: char) -> f32 {
    match c {
        ' ' | '.' | 'i' | 'l' | 'j' | '-' | '_' => 4.8,
        'm' | 'M' | 'w' | 'W' => 12.5,
        'A'..='Z' => 9.8,
        c if c.is_ascii() => 7.9,
        _ => 13.5,
    }
}
fn width(s: &str) -> f32 {
    s.chars().map(glyph_width).sum()
}
fn fit(s: &str, mut room: f32) -> String {
    if width(s) <= room {
        return s.to_owned();
    }
    let mut title = String::new();
    for c in s.chars() {
        room -= glyph_width(c);
        if room < 13. {
            break;
        }
        title.push(c);
    }
    title.push('…');
    title
}
impl canvas::Program<Msg> for Map<'_> {
    type State = RefCell<Layout>;
    fn update(
        &self,
        state: &mut Self::State,
        event: &canvas::Event,
        bounds: Rect,
        cursor: mouse::Cursor,
    ) -> Option<Action<Msg>> {
        let iced::Event::Mouse(event) = event else {
            return None;
        };
        if !matches!(
            event,
            mouse::Event::ButtonPressed(_)
                | mouse::Event::CursorMoved { .. }
                | mouse::Event::CursorLeft
        ) {
            return None;
        }
        let id = cursor.position_in(bounds).and_then(|p| {
            self.layout(state, bounds.size())
                .iter()
                .rev()
                .find(|t| t.rect.contains(p))
                .and_then(|t| t.block.node)
        });
        if let (Some(id), mouse::Event::ButtonPressed(btn)) = (id, event)
            && matches!(btn, mouse::Button::Left | mouse::Button::Right)
        {
            return Some(
                Action::publish(Msg::Tile(id, *btn == mouse::Button::Right)).and_capture(),
            );
        }
        if id != self.app.hover {
            return Some(Action::publish(Msg::Hover(id)));
        }
        None
    }
    fn mouse_interaction(
        &self,
        _: &Self::State,
        bounds: Rect,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if cursor.is_over(bounds) && self.app.hover.is_some() {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _: &Theme,
        bounds: Rect,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        for &Tile {
            block,
            rect,
            nested,
            kind,
        } in self.layout(state, bounds.size()).iter()
        {
            let node = block.node.map(|id| &self.r.nodes[id]);
            let selected = node
                .and_then(|n| n.item)
                .is_some_and(|id| self.app.selection.contains(&id));
            let hover = block.node.is_some() && block.node == self.app.hover;
            let c = palette(kind);
            let path = Path::rounded_rectangle(
                Pos::new(rect.x + 1.6, rect.y + 1.6),
                Size::new(rect.width - 3.2, rect.height - 3.2),
                5.into(),
            );
            frame.fill(
                &path,
                tint(
                    c,
                    if nested {
                        0.72
                    } else if hover {
                        0.26
                    } else {
                        0.44
                    },
                ),
            );
            if hover || selected {
                frame.stroke(
                    &path,
                    Stroke::default()
                        .with_color(if selected { BLUE } else { tint(c, -0.08) })
                        .with_width(2.),
                );
            }
            if rect.width > 46. && rect.height > 22. {
                let name = node.map_or("其余文件", |n| &n.name);
                let name = format!("{}{name}", if selected { "✓  " } else { "" });
                let amount = size(block.bytes);
                let room = rect.width - 15.;
                let title = if width(&name) + width(&amount) + 10. <= room {
                    format!("{name}  {amount}")
                } else {
                    if !nested && rect.height >= 44. && width(&amount) <= room {
                        label(&mut frame, rect.x + 7., rect.y + 23., amount, INK, false);
                    }
                    fit(&name, room)
                };
                label(&mut frame, rect.x + 7., rect.y + 5., title, INK, nested);
            }
        }
        vec![frame.into_geometry()]
    }
}
struct Chart<'a> {
    points: &'a [Point],
    active: usize,
    free: bool,
}
impl Chart<'_> {
    fn step(&self, b: Rect) -> f32 {
        (b.width - 87.).max(10.) / self.points.len().max(1) as f32
    }
    fn amount(&self, p: &Point) -> u64 {
        if self.free {
            p.free
        } else {
            p.categories.values().sum()
        }
    }
}
impl canvas::Program<Msg> for Chart<'_> {
    type State = ();
    fn update(
        &self,
        _: &mut (),
        event: &canvas::Event,
        bounds: Rect,
        cursor: mouse::Cursor,
    ) -> Option<Action<Msg>> {
        if let iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event
            && let Some(p) = cursor.position_in(bounds)
        {
            let index = ((p.x - 8.) / self.step(bounds)) as usize;
            if index < self.points.len() {
                return Some(Action::publish(Msg::History(index)).and_capture());
            }
        }
        None
    }
    fn mouse_interaction(&self, _: &(), b: Rect, cursor: mouse::Cursor) -> mouse::Interaction {
        if cursor.is_over(b) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        b: Rect,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, b.size());
        let ceiling = self
            .points
            .iter()
            .map(|p| self.amount(p))
            .max()
            .unwrap_or(0)
            .max(1) as f64
            * 1.07;
        let step = self.step(b);
        let base = b.height - 27.;
        let height = base - 13.;
        let x2 = b.width - 79.;
        let grid = if self.free { 3 } else { 4 };
        for j in 0..=grid {
            let ratio = j as f32 / grid as f32;
            let y = base - height * ratio;
            stroke(&mut frame, Pos::new(8., y), Pos::new(x2, y), LINE, 1.);
            label(
                &mut frame,
                x2 + 7.,
                y - 9.,
                size((ceiling * ratio as f64) as u64),
                SUB,
                false,
            );
        }
        let mut last = None;
        let spacing = (55. / step).ceil().max(1.) as usize;
        let one_day = self.points.first().unwrap().at.date_naive()
            == self.points.last().unwrap().at.date_naive();
        for (j, p) in self.points.iter().enumerate() {
            let x = 8. + (j as f32 + 0.5) * step;
            let active = j == self.active;
            if self.free {
                let pos = Pos::new(x, base - height * (p.free as f64 / ceiling) as f32);
                if let Some(prev) = last {
                    stroke(&mut frame, prev, pos, GREEN, 2.);
                }
                frame.fill(&Path::circle(pos, if active { 5. } else { 3.7 }), GREEN);
                if !active {
                    frame.fill(&Path::circle(pos, 2.), WHITE);
                }
                last = Some(pos);
            } else {
                let mut y = base;
                let w = (step * 0.69).clamp(2., 78.);
                for (&k, &bytes) in &p.categories {
                    let h = height * (bytes as f64 / ceiling) as f32;
                    y -= h;
                    frame.fill_rectangle(
                        Pos::new(x - w / 2., y),
                        Size::new(w, h),
                        tint(palette(k), if active { 0. } else { 0.45 }),
                    );
                }
            }
            if j % spacing == 0 {
                let date = p.at.format(if one_day { "%H:%M" } else { "%m-%d" });
                label(
                    &mut frame,
                    (x - 19.).max(0.),
                    base + 6.,
                    date.to_string(),
                    if active { BLUE } else { SUB },
                    active,
                );
            }
        }
        vec![frame.into_geometry()]
    }
}

impl App {
    pub fn map<'a>(&'a self, r: &'a Arc<Report>) -> El<'a> {
        let node = &r.nodes[self.focus];
        let up = node.parent.unwrap_or(0);
        let header = row![
            tool('\u{e72b}', Msg::Drill(up), "上一级  Esc"),
            link("根目录", Msg::Drill(0)),
            t(short(&r.path(self.focus), 53), 14., SUB).width(Fill),
            bold(size(node.bytes), 16.)
        ]
        .spacing(9)
        .align_y(Center);
        let content: El = if node.children.iter().all(|&c| r.nodes[c].bytes == 0) {
            container(
                column![
                    bold(&node.name, 18.),
                    note("此处只有小文件、折叠目录或未分配的空间。")
                ]
                .spacing(12),
            )
            .center(Fill)
            .into()
        } else {
            canvas(Map { app: self, r }).width(Fill).height(Fill).into()
        };
        let info = if let Some(id) = self.hover {
            let n = &r.nodes[id];
            format!(
                "{}    ·    {}{}",
                short(&r.path(id), 65),
                size(n.bytes),
                if n.partial {
                    "    ·    统计不完整"
                } else if n.item.is_some_and(|i| r.items[i].selectable) {
                    "    ·    点击切换选择"
                } else {
                    ""
                }
            )
        } else {
            "点击目录下钻，右键查看选项，按 Esc 返回上一级。小文件按目录合并。".into()
        };
        column![header, content, note(info)]
            .spacing(10)
            .height(Fill)
            .padding([3, 18])
            .into()
    }
    pub fn timeline(&self, compact: bool) -> El<'_> {
        let Some(point) = self.history.get(self.point) else {
            return sheet(note("暂无扫描历史"), compact);
        };
        let before = self
            .point
            .checked_sub(1)
            .and_then(|idx| self.history.get(idx));
        let mut heading = row![
            bold("谁在吃磁盘", 22.),
            gap(),
            note(format!("第 {} / {} 次", self.point + 1, self.history.len()))
        ]
        .spacing(12)
        .align_y(Center);
        if before.is_some() {
            heading = heading.push(tool('\u{e76b}', Msg::History(self.point - 1), "上一次"));
        }
        if self.point + 1 < self.history.len() {
            heading = heading.push(tool('\u{e76c}', Msg::History(self.point + 1), "下一次"));
        }
        let chart = |free| {
            canvas(Chart {
                points: &self.history,
                active: self.point,
                free,
            })
            .width(Fill)
            .height(if free { 148 } else { 213 })
        };
        let mut legend = row![].spacing(14);
        let mut changes = vec![];
        for k in Kind::ALL {
            if !self.history.iter().any(|p| p.categories.contains_key(&k)) {
                continue;
            }
            legend = legend.push(
                row![badge(palette(k)), note(k.label())]
                    .spacing(6)
                    .align_y(Center),
            );
            let total = point.categories.get(&k).copied().unwrap_or(0);
            let diff =
                before.map(|p| total as i64 - p.categories.get(&k).copied().unwrap_or(0) as i64);
            changes.push((k, total, diff));
        }
        changes.sort_by_key(|(_, _, d)| std::cmp::Reverse(d.unwrap_or(0).unsigned_abs()));
        let mut body = column![
            heading,
            note("点击柱形或折线查看同一位置的扫描明细。"),
            chart(false),
            legend.wrap().vertical_spacing(5),
            space().height(5),
            row![
                bold("可用空间", 16.),
                gap(),
                bold(size(point.free), 16.).color(GREEN)
            ],
            chart(true),
            bold(
                format!("{} 的明细", point.at.format("%Y-%m-%d %H:%M:%S")),
                17.
            ),
            note(if let Some(p) = before {
                format!(
                    "与 {} 相比，按变化量排序。",
                    p.at.format("%Y-%m-%d %H:%M:%S")
                )
            } else {
                "首次扫描，暂无可比较的记录。".into()
            })
        ]
        .spacing(11);
        for (kind, bytes, diff) in changes {
            let v = diff.unwrap_or(0);
            let change = if v > 0 {
                format!("+{}", size(v as u64))
            } else if v < 0 {
                format!("−{}", size(v.unsigned_abs()))
            } else {
                "—".into()
            };
            body = body.push(line()).push(
                row![
                    badge(palette(kind)),
                    bold(kind.label(), 15.),
                    gap(),
                    bold(size(bytes), 15.),
                    t(
                        change,
                        14.,
                        if v > 0 {
                            ORANGE
                        } else if v < 0 {
                            GREEN
                        } else {
                            SUB
                        }
                    )
                    .width(120)
                    .align_x(iced::Alignment::End)
                ]
                .spacing(9)
                .align_y(Center),
            );
        }
        sheet(body, compact)
    }
}
