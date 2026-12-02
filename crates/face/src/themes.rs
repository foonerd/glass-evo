//! Themes from the More sheet: the installed themes as a gallery of the
//! Manager's own previews, three a row, the one on show marked; a theme
//! opened shows its variants the same way. Apply theme sets the theme as
//! the Manager has it; a variant tapped sets the theme to that one alone.
//! Either is the gallery's last word, and the gallery is left with it.
//! Previous and Next on the sheet step the themes without the page.
//! Nothing else is offered: no delete, no cut, no edit. The page asks the
//! plugin for what it shows, as the browser asks for a location, and
//! takes the answer with its serial.
//!
//! A remote display may name, in its answer, the ways it takes its theme:
//! the player's, an own one, a folder's. The gallery's first page then
//! shows them at the header's right end, the one in force lit, and a touch
//! on another sends the remote that way's word. An answer that names none,
//! as every answer of the player's own, shows none.

use crate::browse::{rounded, Covers, Glyphs};
use crate::lists::{blit_clipped, fill_clipped, fitted};
use crate::lists::{Measure, Panel};
use overlay::face::{ui, Command, Fonts, Frame, Input, PointerKind, TextStyle, ThemeMode, Themes};
use std::hash::{Hash, Hasher};

/// What a touch on the page became.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Taken,
    Close,
    Send(Command),
    /// A theme or a variant chosen: its word is sent and the gallery is
    /// left, the choice made. The player's display starts again with it; a
    /// remote display's face lives on, and shows the theme the same way.
    Pick(Command),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Press {
    Tile(usize),
    Leave,
    Back,
    Apply,
    /// One of a remote's ways, by its place in the answer.
    Way(usize),
}

/// A page of the gallery: the themes (`folder` empty) or one theme's
/// variants, with where it is scrolled to.
struct Page {
    folder: String,
    title: String,
    scroll: f32,
}

/// A finger down: where, the scroll then, and whether it dragged.
struct Drag {
    y0: i32,
    scroll0: f32,
    moved: bool,
}

#[derive(Default)]
pub struct ThemesView {
    pub open: bool,
    pages: Vec<Page>,
    serial: u32,
    pressed: Option<Press>,
    drag: Option<Drag>,
    closing: bool,
    covers: Covers,
    glyphs: Glyphs,
}

const COLS: usize = 3;
const DRAG_PX: i32 = 8;

impl ThemesView {
    /// Open on the gallery; the ask for it is the command returned.
    pub fn open(&mut self) -> Command {
        self.open = true;
        self.pages = vec![Page {
            folder: String::new(),
            title: "Themes".to_string(),
            scroll: 0.0,
        }];
        self.pressed = None;
        self.drag = None;
        self.closing = false;
        self.ask(String::new())
    }

    pub fn close(&mut self) {
        self.open = false;
        self.pages.clear();
        self.pressed = None;
        self.drag = None;
        self.closing = false;
    }

    /// The ask for a page, under a new serial: the themes, or a theme's variants.
    fn ask(&mut self, folder: String) -> Command {
        self.serial = self.serial.wrapping_add(1);
        Command::with(
            "themes",
            serde_json::json!({ "folder": folder, "serial": self.serial }),
        )
    }

    fn page(&self) -> Option<&Page> {
        self.pages.last()
    }

    /// Whether a theme's variants are on show, not the gallery.
    fn on_theme(&self) -> bool {
        self.page().is_some_and(|p| !p.folder.is_empty())
    }

    /// The plugin's answer to the page on show, where it has come.
    fn answer<'a>(&self, input: &'a Input) -> Option<&'a Themes> {
        input.themes.as_deref().filter(|t| t.serial == self.serial)
    }

    /// The ways a remote names for the gallery's first page; none on a
    /// theme's page, where Apply theme stands in their place, and none
    /// where the answer names none.
    fn ways<'a>(&self, input: &'a Input) -> &'a [ThemeMode] {
        if self.on_theme() {
            return &[];
        }
        self.answer(input).map_or(&[], |t| t.modes.as_slice())
    }

    /// The ways' boxes at the header's right end, the last at the edge.
    fn way_rects(panel: &Panel, m: &Measure, n: usize) -> Vec<(i32, i32, u32, u32)> {
        let (w, h, gap) = (m.cell * 2 / 3, m.header * 2 / 3, m.pad as i32 / 3);
        let right = panel.x + panel.w as i32 - m.pad as i32 / 2;
        let y = panel.y + (m.header as i32 - h as i32) / 2;
        (0..n)
            .map(|i| {
                let after = (n - 1 - i) as i32;
                (right - (after + 1) * w as i32 - after * gap, y, w, h)
            })
            .collect()
    }

    /// What the gallery draws from, for the face's stamp.
    pub fn stamp(&self, input: &Input, h: &mut impl Hasher) {
        self.open.hash(h);
        if !self.open {
            return;
        }
        self.serial.hash(h);
        self.pressed.hash(h);
        self.pages.len().hash(h);
        if let Some(p) = self.page() {
            (p.scroll as i32).hash(h);
        }
        input
            .themes
            .as_ref()
            .map(|t| (std::sync::Arc::as_ptr(t) as usize, t.serial))
            .hash(h);
        self.covers.ready().hash(h);
    }

    /// The tiles' geometry: three a row under the header, each a preview
    /// with its word and a line under it; the rows run on past the page
    /// and scroll.
    fn tile_box(panel: &Panel, m: &Measure) -> (i32, i32, u32, u32, u32) {
        let pad = m.pad;
        let w = (panel.w.saturating_sub(pad * (COLS as u32 + 1))) / COLS as u32;
        let thumb_h = (w.saturating_sub(pad)) * 9 / 16;
        let h = pad / 2 + thumb_h + m.small / 2 + m.title + m.small + pad / 2;
        let x0 = panel.x + pad as i32;
        let y0 = panel.y + m.header as i32 + pad as i32 / 2;
        (x0, y0, w.max(1), h.max(1), thumb_h.max(1))
    }

    /// Each tile's box on the page as scrolled, in the items' order.
    pub(crate) fn tiles(&self, panel: &Panel, m: &Measure, n: usize) -> Vec<(i32, i32, u32, u32)> {
        let (x0, y0, w, h, _) = Self::tile_box(panel, m);
        let scroll = self.page().map(|p| p.scroll).unwrap_or(0.0) as i32;
        let gap = m.pad;
        (0..n)
            .map(|i| {
                let (col, row) = ((i % COLS) as i32, (i / COLS) as i32);
                (
                    x0 + col * (w + gap) as i32,
                    y0 + row * (h + gap / 2) as i32 - scroll,
                    w,
                    h,
                )
            })
            .collect()
    }

    /// How far the page can scroll, for `n` tiles.
    fn scroll_most(panel: &Panel, m: &Measure, n: usize) -> f32 {
        let (_, y0, _, h, _) = Self::tile_box(panel, m);
        let rows = n.div_ceil(COLS) as i32;
        let all = rows * (h + m.pad / 2) as i32;
        let window = panel.y + panel.h as i32 - y0;
        (all - window).max(0) as f32
    }

    /// The Apply button's box at the header's right end, on a theme's page.
    fn apply_rect(panel: &Panel, m: &Measure) -> (i32, i32, u32, u32) {
        let w = m.cell;
        let h = m.header * 2 / 3;
        (
            panel.x + panel.w as i32 - w as i32 - m.pad as i32 / 2,
            panel.y + (m.header as i32 - h as i32) / 2,
            w,
            h,
        )
    }

    fn within((x0, y0, w, h): (i32, i32, u32, u32), x: i32, y: i32) -> bool {
        x >= x0 && y >= y0 && x < x0 + w as i32 && y < y0 + h as i32
    }

    fn at(&self, x: i32, y: i32, panel: &Panel, m: &Measure, input: &Input) -> Option<Press> {
        let (lx, ly, lw, lh) = panel.leave_rect(m);
        if Self::within((lx, ly, lw, lh), x, y) {
            return Some(Press::Leave);
        }
        if self.on_theme() {
            if Self::within((lx + lw as i32, ly, lw, lh), x, y) {
                return Some(Press::Back);
            }
            if Self::within(Self::apply_rect(panel, m), x, y) {
                return Some(Press::Apply);
            }
        }
        // A way that can be chosen and is not the one in force; a touch on
        // any other is taken and does nothing.
        let ways = self.ways(input);
        if let Some(i) = Self::way_rects(panel, m, ways.len())
            .into_iter()
            .position(|rect| Self::within(rect, x, y))
        {
            return (ways[i].open && !ways[i].on).then_some(Press::Way(i));
        }
        if y < panel.y + m.header as i32 {
            return None;
        }
        let n = self.answer(input).map(|t| t.items.len()).unwrap_or(0);
        self.tiles(panel, m, n)
            .into_iter()
            .position(|rect| Self::within(rect, x, y))
            .map(Press::Tile)
    }

    /// A touch on the page.
    pub fn pointer(
        &mut self,
        kind: PointerKind,
        x: i32,
        y: i32,
        panel: &Panel,
        m: &Measure,
        input: &Input,
    ) -> Action {
        if !panel.contains(x, y) {
            match kind {
                PointerKind::Down => self.closing = true,
                PointerKind::Up => {
                    if std::mem::take(&mut self.closing) {
                        return Action::Close;
                    }
                }
                PointerKind::Move => {}
            }
            return Action::Taken;
        }
        match kind {
            PointerKind::Down => {
                self.closing = false;
                self.pressed = self.at(x, y, panel, m, input);
                let scroll0 = self.page().map(|p| p.scroll).unwrap_or(0.0);
                self.drag = Some(Drag {
                    y0: y,
                    scroll0,
                    moved: false,
                });
                Action::Taken
            }
            PointerKind::Move => {
                let n = self.answer(input).map(|t| t.items.len()).unwrap_or(0);
                let most = Self::scroll_most(panel, m, n);
                if let Some(drag) = self.drag.as_mut() {
                    if !drag.moved && (y - drag.y0).abs() >= DRAG_PX {
                        drag.moved = true;
                        self.pressed = None;
                    }
                    if drag.moved {
                        let scroll = (drag.scroll0 - (y - drag.y0) as f32).clamp(0.0, most);
                        if let Some(page) = self.pages.last_mut() {
                            page.scroll = scroll;
                        }
                    }
                }
                Action::Taken
            }
            PointerKind::Up => {
                let was = self.pressed.take();
                let dragged = self.drag.take().is_some_and(|d| d.moved);
                if dragged || was.is_none() || was != self.at(x, y, panel, m, input) {
                    return Action::Taken;
                }
                match was {
                    Some(Press::Leave) => Action::Close,
                    Some(Press::Back) => {
                        self.pages.pop();
                        if self.pages.is_empty() {
                            return Action::Close;
                        }
                        Action::Send(self.ask(String::new()))
                    }
                    Some(Press::Apply) => {
                        let folder = self.page().map(|p| p.folder.clone()).unwrap_or_default();
                        Action::Pick(Command::with(
                            "theme",
                            serde_json::json!({ "folder": folder }),
                        ))
                    }
                    Some(Press::Way(i)) => match self.ways(input).get(i) {
                        Some(way) => Action::Send(Command::with(
                            "theme",
                            serde_json::json!({ "mode": way.id }),
                        )),
                        None => Action::Taken,
                    },
                    Some(Press::Tile(i)) => {
                        let Some(item) = self.answer(input).and_then(|t| t.items.get(i)).cloned()
                        else {
                            return Action::Taken;
                        };
                        if item.meter.is_empty() {
                            // A theme: its variants, on a page of their own.
                            self.pages.push(Page {
                                folder: item.folder.clone(),
                                title: item.title.clone(),
                                scroll: 0.0,
                            });
                            Action::Send(self.ask(item.folder))
                        } else {
                            Action::Pick(Command::with(
                                "theme",
                                serde_json::json!({ "folder": item.folder, "meter": item.meter }),
                            ))
                        }
                    }
                    None => Action::Taken,
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        frame: &mut Frame,
        fonts: &Fonts,
        input: &Input,
        panel: &Panel,
        m: &Measure,
        ink: [u8; 3],
        accent: [u8; 3],
        leave: Option<&Frame>,
        alpha: u8,
    ) {
        let dim = [ink[0] / 2 + 48, ink[1] / 2 + 48, ink[2] / 2 + 48];
        let clip = (panel.x, panel.y, panel.w, panel.h);
        // The header: the way out, the way back on a theme's page, the
        // title, and Apply theme at the right end on a theme's page.
        let (lx, ly, lw, lh) = panel.leave_rect(m);
        let mut title_x = panel.x + m.pad as i32;
        if let Some(leave) = leave {
            let x = lx + (lw as i32 - leave.width as i32) / 2;
            let y = ly + (lh as i32 - leave.height as i32) / 2;
            ui::blit(frame, leave, x, y, alpha);
            title_x = lx + lw as i32 + m.pad as i32 / 4;
        }
        if self.on_theme() {
            let back = self
                .glyphs
                .get("chevron-left", m.title + m.small / 2, ink)
                .clone();
            let x = lx + lw as i32 + (lw as i32 - back.width as i32) / 2;
            let y = ly + (lh as i32 - back.height as i32) / 2;
            ui::blit(frame, &back, x, y, alpha);
            title_x = lx + 2 * lw as i32 + m.pad as i32 / 4;
            let (ax, ay, aw, ah) = Self::apply_rect(panel, m);
            let wash = if self.pressed == Some(Press::Apply) {
                alpha / 4
            } else {
                alpha / 10
            };
            rounded(
                frame,
                ax,
                ay,
                aw,
                ah,
                m.pad / 3,
                [accent[0], accent[1], accent[2], wash],
                clip,
            );
            if let Some(line) = ui::line(fonts, TextStyle::Bold, m.title, ink, "Apply theme") {
                ui::blit(
                    frame,
                    &line,
                    ax + (aw as i32 - line.width as i32) / 2,
                    ay + (ah as i32 - line.height as i32) / 2,
                    alpha,
                );
            }
        }
        let title = self.page().map(|p| p.title.as_str()).unwrap_or("Themes");
        let hy = panel.y + (m.header as i32 - m.title as i32 * 13 / 10) / 2;
        if let Some(line) = ui::line(fonts, TextStyle::Bold, m.title * 13 / 10, ink, title) {
            ui::blit(frame, &line, title_x, hy, alpha);
        }
        // A remote's ways: the one in force lit and bold, one under a
        // finger washed, one that cannot be chosen dim and bare.
        let ways = self.ways(input);
        for (i, (way, (x, y, w, h))) in ways
            .iter()
            .zip(Self::way_rects(panel, m, ways.len()))
            .enumerate()
        {
            let wash = if way.on {
                alpha / 3
            } else if self.pressed == Some(Press::Way(i)) {
                alpha / 4
            } else if way.open {
                alpha / 10
            } else {
                0
            };
            if wash > 0 {
                rounded(
                    frame,
                    x,
                    y,
                    w,
                    h,
                    m.pad / 3,
                    [accent[0], accent[1], accent[2], wash],
                    clip,
                );
            }
            let (style, colour) = match (way.on, way.open) {
                (true, _) => (TextStyle::Bold, ink),
                (false, true) => (TextStyle::Regular, ink),
                (false, false) => (TextStyle::Regular, dim),
            };
            let room = w.saturating_sub(m.pad / 2);
            if let Some(line) = fitted(fonts, style, m.title, colour, &way.title, room) {
                ui::blit(
                    frame,
                    &line,
                    x + (w as i32 - line.width as i32) / 2,
                    y + (h as i32 - line.height as i32) / 2,
                    alpha,
                );
            }
        }
        // The body: the tiles, clipped under the header.
        let body = (
            panel.x,
            panel.y + m.header as i32,
            panel.w,
            panel.h.saturating_sub(m.header),
        );
        let Some(answer) = self.answer(input) else {
            if let Some(line) = ui::line(
                fonts,
                TextStyle::Regular,
                m.small,
                dim,
                "Asking the player…",
            ) {
                ui::blit(
                    frame,
                    &line,
                    panel.x + m.pad as i32,
                    body.1 + m.pad as i32,
                    alpha,
                );
            }
            return;
        };
        if answer.items.is_empty() {
            if let Some(line) = ui::line(
                fonts,
                TextStyle::Regular,
                m.small,
                dim,
                "Nothing installed to show.",
            ) {
                ui::blit(
                    frame,
                    &line,
                    panel.x + m.pad as i32,
                    body.1 + m.pad as i32,
                    alpha,
                );
            }
            return;
        }
        let (_, _, _, _, thumb_h) = Self::tile_box(panel, m);
        let rects = self.tiles(panel, m, answer.items.len());
        for (i, (item, rect)) in answer.items.iter().zip(rects).enumerate() {
            let (x, y, w, h) = rect;
            if y + h as i32 <= body.1 || y >= body.1 + body.3 as i32 {
                continue;
            }
            let lit = self.pressed == Some(Press::Tile(i));
            let wash = if lit { alpha / 5 } else { alpha / 12 };
            rounded(frame, x, y, w, h, m.pad / 2, [255, 255, 255, wash], body);
            let inner = (m.pad / 2) as i32;
            let (px, py) = (x + inner, y + inner);
            let side = w.saturating_sub(2 * inner as u32);
            // The preview in the theme's own shape, in the middle of its box.
            match self.covers.get_within(&item.art_file, side, thumb_h) {
                Some(cover) => {
                    let cx = px + (side as i32 - cover.width as i32) / 2;
                    let cy = py + (thumb_h as i32 - cover.height as i32) / 2;
                    blit_clipped(frame, cover, cx, cy, alpha, body);
                }
                None => {
                    fill_clipped(
                        frame,
                        px,
                        py,
                        side,
                        thumb_h,
                        [255, 255, 255, alpha / 16],
                        body,
                    );
                }
            }
            if item.on_show {
                // The accent around the one on show.
                let t = (m.small / 5).max(2);
                let c = [accent[0], accent[1], accent[2], alpha];
                fill_clipped(
                    frame,
                    px - t as i32,
                    py - t as i32,
                    side + 2 * t,
                    t,
                    c,
                    body,
                );
                fill_clipped(
                    frame,
                    px - t as i32,
                    py + thumb_h as i32,
                    side + 2 * t,
                    t,
                    c,
                    body,
                );
                fill_clipped(frame, px - t as i32, py, t, thumb_h, c, body);
                fill_clipped(frame, px + side as i32, py, t, thumb_h, c, body);
            }
            let ty = py + thumb_h as i32 + (m.small / 2) as i32;
            if let Some(line) = fitted(fonts, TextStyle::Regular, m.title, ink, &item.title, side) {
                blit_clipped(frame, &line, px, ty, alpha, body);
            }
            let sub = if item.on_show && item.subtitle.is_empty() {
                "on show"
            } else {
                item.subtitle.as_str()
            };
            if !sub.is_empty() {
                if let Some(line) = fitted(fonts, TextStyle::Regular, m.small, dim, sub, side) {
                    blit_clipped(
                        frame,
                        &line,
                        px,
                        ty + m.title as i32 + (m.small / 4) as i32,
                        alpha,
                        body,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ListShape;
    use overlay::face::{ThemeItem, Themes};

    fn page() -> (Panel, Measure) {
        (
            Panel::place(ListShape::Screen, 1280, 720, 96, 1.0),
            Measure::at(1.0),
        )
    }

    fn answer(serial: u32, folder: &str, n: usize) -> Input {
        let items = (0..n)
            .map(|i| ThemeItem {
                title: format!("theme {i}"),
                subtitle: if folder.is_empty() {
                    "2 variants".into()
                } else {
                    String::new()
                },
                art: String::new(),
                art_file: String::new(),
                folder: if folder.is_empty() {
                    format!("f{i}")
                } else {
                    folder.to_string()
                },
                meter: if folder.is_empty() {
                    String::new()
                } else {
                    format!("m{i}")
                },
                on_show: i == 1,
            })
            .collect();
        Input {
            themes: Some(std::sync::Arc::new(Themes {
                title: if folder.is_empty() {
                    "Themes".into()
                } else {
                    folder.into()
                },
                folder: folder.to_string(),
                items,
                serial,
                modes: Vec::new(),
            })),
            ..Default::default()
        }
    }

    /// The gallery's answer of a remote that names its ways: the player's
    /// in force, an own one to choose, no folder to take a theme from.
    fn with_ways(mut input: Input) -> Input {
        let way = |id: &str, title: &str, on: bool, open: bool| ThemeMode {
            id: id.into(),
            title: title.into(),
            on,
            open,
        };
        std::sync::Arc::get_mut(input.themes.as_mut().unwrap())
            .unwrap()
            .modes = vec![
            way("follow", "Player", true, true),
            way("own", "Own", false, true),
            way("local", "Folder", false, false),
        ];
        input
    }

    fn tap(
        view: &mut ThemesView,
        (x, y): (i32, i32),
        panel: &Panel,
        m: &Measure,
        input: &Input,
    ) -> Action {
        view.pointer(PointerKind::Down, x, y, panel, m, input);
        view.pointer(PointerKind::Up, x, y, panel, m, input)
    }

    fn val(c: &Command) -> &serde_json::Value {
        c.value.as_ref().expect("a command with a value")
    }

    fn centre((x, y, w, h): (i32, i32, u32, u32)) -> (i32, i32) {
        (x + w as i32 / 2, y + h as i32 / 2)
    }

    #[test]
    fn the_gallery_asks_opens_a_theme_applies_a_variant_or_the_theme_and_goes_back() {
        let (panel, m) = page();
        let mut view = ThemesView::default();
        let ask = view.open();
        assert_eq!(ask.name, "themes");
        assert_eq!(val(&ask)["folder"], "");
        let serial = val(&ask)["serial"].as_u64().unwrap() as u32;
        let none = Input::default();
        assert!(view.answer(&none).is_none(), "nothing yet");
        let stale = answer(serial.wrapping_sub(1), "", 3);
        assert!(
            view.answer(&stale).is_none(),
            "another serial's answer is not this ask's"
        );
        let gallery = answer(serial, "", 9);
        assert_eq!(view.answer(&gallery).map(|t| t.items.len()), Some(9));
        // A theme tapped: its variants asked under a new serial.
        let third = centre(view.tiles(&panel, &m, 9)[2]);
        let Action::Send(ask2) = tap(&mut view, third, &panel, &m, &gallery) else {
            panic!("a theme tapped asks for its variants");
        };
        assert_eq!(val(&ask2)["folder"], "f2");
        assert!(view.on_theme());
        let serial2 = val(&ask2)["serial"].as_u64().unwrap() as u32;
        let variants = answer(serial2, "f2", 4);
        // A variant tapped applies that one alone.
        let second = centre(view.tiles(&panel, &m, 4)[1]);
        let Action::Pick(apply) = tap(&mut view, second, &panel, &m, &variants) else {
            panic!("a variant tapped applies it");
        };
        assert_eq!(
            (
                apply.name.as_str(),
                &val(&apply)["folder"],
                &val(&apply)["meter"]
            ),
            ("theme", &serde_json::json!("f2"), &serde_json::json!("m1"))
        );
        // Apply theme at the header's right end applies the theme as set.
        let Action::Pick(whole) = tap(
            &mut view,
            centre(ThemesView::apply_rect(&panel, &m)),
            &panel,
            &m,
            &variants,
        ) else {
            panic!("apply theme");
        };
        assert_eq!(val(&whole), &serde_json::json!({ "folder": "f2" }));
        // Back asks the gallery again; the way out shuts.
        let (lx, ly, lw, lh) = panel.leave_rect(&m);
        let Action::Send(again) = tap(
            &mut view,
            (lx + lw as i32 + lw as i32 / 2, ly + lh as i32 / 2),
            &panel,
            &m,
            &variants,
        ) else {
            panic!("back asks the gallery");
        };
        assert_eq!(val(&again)["folder"], "");
        assert!(!view.on_theme());
        assert_eq!(
            tap(
                &mut view,
                (lx + lw as i32 / 2, ly + lh as i32 / 2),
                &panel,
                &m,
                &gallery
            ),
            Action::Close
        );
    }

    #[test]
    fn a_drag_scrolls_the_rows_and_is_no_tap_and_a_tap_beside_a_sheet_shuts() {
        let (panel, m) = page();
        let mut view = ThemesView::default();
        let ask = view.open();
        let serial = val(&ask)["serial"].as_u64().unwrap() as u32;
        let gallery = answer(serial, "", 24);
        let most = ThemesView::scroll_most(&panel, &m, 24);
        assert!(most > 0.0, "eight rows run past the page");
        let (x, y) = centre(view.tiles(&panel, &m, 24)[0]);
        view.pointer(PointerKind::Down, x, y, &panel, &m, &gallery);
        view.pointer(PointerKind::Move, x, y - 120, &panel, &m, &gallery);
        assert_eq!(
            view.pointer(PointerKind::Up, x, y - 120, &panel, &m, &gallery),
            Action::Taken,
            "a drag is no tap"
        );
        assert_eq!(view.page().unwrap().scroll, 120.0_f32.min(most));
        assert!(view.tiles(&panel, &m, 24)[0].1 < y, "the rows moved up");
        let sheet = Panel::place(ListShape::Sheet, 1280, 720, 96, 1.0);
        assert_eq!(
            tap(&mut view, (10, 10), &sheet, &m, &gallery),
            Action::Close
        );
    }

    #[test]
    fn the_gallery_draws_its_tiles_and_marks_the_one_on_show() {
        let (panel, m) = page();
        let mut view = ThemesView::default();
        let ask = view.open();
        let serial = val(&ask)["serial"].as_u64().unwrap() as u32;
        let gallery = answer(serial, "", 6);
        let fonts = Fonts::default();
        let mut frame = Frame {
            blend: Default::default(),
            width: 1280,
            height: 720,
            rgba: vec![0; 1280 * 720 * 4],
        };
        view.draw(
            &mut frame,
            &fonts,
            &gallery,
            &panel,
            &m,
            [235, 235, 240],
            [120, 170, 255],
            None,
            255,
        );
        let inked = frame.rgba.chunks(4).filter(|p| p[3] > 0).count();
        assert!(inked > 20_000, "six tiles are drawn: {inked}");
        let accent = frame
            .rgba
            .chunks(4)
            .filter(|p| p[3] > 0 && p[2] as u32 > p[0] as u32 + 60)
            .count();
        assert!(accent > 500, "the accent frames the one on show: {accent}");
        let mut asking = Frame {
            blend: Default::default(),
            width: 1280,
            height: 720,
            rgba: vec![0; 1280 * 720 * 4],
        };
        view.draw(
            &mut asking,
            &fonts,
            &Input::default(),
            &panel,
            &m,
            [235, 235, 240],
            [120, 170, 255],
            None,
            255,
        );
        let few = asking.rgba.chunks(4).filter(|p| p[3] > 0).count();
        assert!(
            few < inked,
            "without an answer only the header and a word: {few}"
        );
    }

    #[test]
    fn a_remotes_ways_stand_in_the_gallerys_header_and_a_touch_names_one() {
        let (panel, m) = page();
        let mut view = ThemesView::default();
        let ask = view.open();
        let serial = val(&ask)["serial"].as_u64().unwrap() as u32;
        let boxes = ThemesView::way_rects(&panel, &m, 3);
        assert!(
            boxes.windows(2).all(|w| w[0].0 + w[0].2 as i32 <= w[1].0)
                && boxes[2].0 + boxes[2].2 as i32 <= panel.x + panel.w as i32,
            "side by side, the last within the header's right end: {boxes:?}"
        );
        // An answer that names no way, as the player's own: the header's
        // right end takes a touch and nothing is sent.
        let plain = answer(serial, "", 6);
        for rect in &boxes {
            assert_eq!(
                tap(&mut view, centre(*rect), &panel, &m, &plain),
                Action::Taken
            );
        }
        // A remote's answer: a touch on a way that can be chosen names it.
        let remote = with_ways(answer(serial, "", 6));
        let Action::Send(word) = tap(&mut view, centre(boxes[1]), &panel, &m, &remote) else {
            panic!("a touch on Own sends its word");
        };
        assert_eq!(word.name, "theme");
        assert_eq!(val(&word), &serde_json::json!({ "mode": "own" }));
        assert!(view.open && !view.on_theme(), "the gallery stays as it is");
        // The one in force, and one that cannot be chosen, do nothing.
        assert_eq!(
            tap(&mut view, centre(boxes[0]), &panel, &m, &remote),
            Action::Taken
        );
        assert_eq!(
            tap(&mut view, centre(boxes[2]), &panel, &m, &remote),
            Action::Taken
        );
        // Drawn: the header's right end is bare without ways, and with
        // them the one in force is washed in the accent, the others not.
        let fonts = Fonts::default();
        let drawn = |view: &mut ThemesView, input: &Input| {
            let mut frame = Frame {
                blend: Default::default(),
                width: 1280,
                height: 720,
                rgba: vec![0; 1280 * 720 * 4],
            };
            view.draw(
                &mut frame,
                &fonts,
                input,
                &panel,
                &m,
                [235, 235, 240],
                [120, 170, 255],
                None,
                255,
            );
            frame
        };
        let inked = |frame: &Frame, (x, y, w, h): (i32, i32, u32, u32)| {
            let mut n = 0;
            for row in y..y + h as i32 {
                for col in x..x + w as i32 {
                    if frame.rgba[(row as usize * 1280 + col as usize) * 4 + 3] > 0 {
                        n += 1;
                    }
                }
            }
            n
        };
        let bare = drawn(&mut view, &plain);
        assert!(
            boxes.iter().all(|r| inked(&bare, *r) == 0),
            "no way, no label"
        );
        let shown = drawn(&mut view, &remote);
        let (lit, open, shut) = (
            inked(&shown, boxes[0]),
            inked(&shown, boxes[1]),
            inked(&shown, boxes[2]),
        );
        let whole = (boxes[0].2 * boxes[0].3) as usize;
        assert!(
            lit > whole * 9 / 10 && open > whole * 9 / 10,
            "{lit} {open} of {whole}"
        );
        // The test's fonts draw no word: a way that cannot be chosen has
        // its word alone, so nothing of a box is there.
        assert!(shut < whole / 2, "no box: {shut} of {whole}");
        let alpha_at = |frame: &Frame, (x, y, _, _): (i32, i32, u32, u32)| {
            frame.rgba[((y + 3) as usize * 1280 + (x + 12) as usize) * 4 + 3]
        };
        assert!(
            alpha_at(&shown, boxes[0]) > alpha_at(&shown, boxes[1]),
            "the one in force is lit beside the others"
        );
        // On a theme's page Apply theme stands there and no way is offered.
        let third = centre(view.tiles(&panel, &m, 6)[2]);
        let Action::Send(ask2) = tap(&mut view, third, &panel, &m, &remote) else {
            panic!("a theme tapped asks for its variants");
        };
        let serial2 = val(&ask2)["serial"].as_u64().unwrap() as u32;
        let variants = with_ways(answer(serial2, "f2", 4));
        let Action::Pick(whole) = tap(
            &mut view,
            centre(ThemesView::apply_rect(&panel, &m)),
            &panel,
            &m,
            &variants,
        ) else {
            panic!("apply theme");
        };
        assert_eq!(val(&whole), &serde_json::json!({ "folder": "f2" }));
    }

    #[test]
    fn a_preview_lies_on_its_card_in_the_themes_own_shape() {
        let (panel, m) = page();
        let dir = std::env::temp_dir().join(format!("glass-evo-preview-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        // The preview of a theme of 1480 by 320, one colour all over.
        let file = dir.join("wide.thumb.png");
        image::RgbaImage::from_pixel(148, 32, image::Rgba([255, 0, 255, 255]))
            .save(&file)
            .unwrap();
        let mut view = ThemesView::default();
        let ask = view.open();
        let serial = val(&ask)["serial"].as_u64().unwrap() as u32;
        let mut gallery = answer(serial, "", 1);
        std::sync::Arc::get_mut(gallery.themes.as_mut().unwrap())
            .unwrap()
            .items[0]
            .art_file = file.to_string_lossy().into_owned();
        let fonts = Fonts::default();
        let drawn = |view: &mut ThemesView| {
            let mut frame = Frame {
                blend: Default::default(),
                width: 1280,
                height: 720,
                rgba: vec![0; 1280 * 720 * 4],
            };
            view.draw(
                &mut frame,
                &fonts,
                &gallery,
                &panel,
                &m,
                [235, 235, 240],
                [120, 170, 255],
                None,
                255,
            );
            frame
        };
        // The picture is read beside the drawing; drawn again once in hand.
        for _ in 0..500 {
            drawn(&mut view);
            if view.covers.ready() == 1 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(view.covers.ready(), 1, "the preview was read");
        let frame = drawn(&mut view);
        let _ = std::fs::remove_dir_all(&dir);
        // Where the preview's colour lies on the page.
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for (i, p) in frame.rgba.chunks(4).enumerate() {
            if p == [255, 0, 255, 255] {
                let (x, y) = ((i % 1280) as i32, (i / 1280) as i32);
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
        assert!(x1 >= x0 && y1 >= y0, "the preview is on the page");
        let (wide, high) = ((x1 - x0 + 1) as u32, (y1 - y0 + 1) as u32);
        let (_, _, _, _, thumb_h) = ThemesView::tile_box(&panel, &m);
        let (x, y, w, _) = view.tiles(&panel, &m, 1)[0];
        let inner = m.pad / 2;
        let side = w - 2 * inner;
        // The card's width and the theme's own height, not the card's.
        assert_eq!(wide, side, "as wide as its box");
        assert_eq!(
            high,
            (32 * side + 74) / 148,
            "as high as its own shape says"
        );
        assert!(
            high * 2 < thumb_h,
            "far lower than the box: {high} in {thumb_h}"
        );
        // In the middle of the box, the box's own field above and below.
        assert_eq!(x0, x + inner as i32);
        assert_eq!(y0, y + inner as i32 + (thumb_h - high) as i32 / 2);
    }
}
