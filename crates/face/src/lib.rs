//! The face: what glass-evo draws over Glass's display and does with the
//! touches the theme's controls do not take. Playing shows the theme and
//! nothing else; a touch brings the bar of controls (previous, play or
//! pause, next, volume down and up, more), which leaves by itself; stopped
//! or paused shows the clock and the date, where the theme and the user
//! want them and in the patterns they choose, with the bar over them. More opens a sheet above the
//! bar with repeat, random and mute; a long press on volume down mutes,
//! and while the player is muted that button shows it and unmutes.
//! Everything else the display does, the theme, the meters, the artwork,
//! the never-empty screen, it does as before.
//!
//! What the face draws with comes from a face theme, tokens in a text a
//! theme's author writes, with the user's settings over it; the colours a
//! theme leaves to the artwork are read from the cover, once per track.

use overlay::face::{
    blur, fit_art, host_picture_from, is_file, read_art, read_covering, read_frames,
    read_to_string, sky_of, ui, Command, Fonts, Frame, Metadata, PictureLine, PointerKind, Sky,
    TextStyle, Weather, PLAYER_PAGE,
};
use overlay::{Cover, Overlay, View};

/// What a page's module needs of the face's types to load fonts and hand
/// pictures back: the files a set of fonts comes from, the fonts, a picture.
pub use overlay::face::{
    FontFiles, Fonts as FaceFonts, Frame as FaceFrame, Weather as FaceWeather,
};
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

pub mod browse;
pub mod clock;
pub mod icon;
pub mod lists;
pub mod look;
pub mod lucide;
pub mod playhere;
pub mod power;
pub mod theme;
pub mod themes;
pub mod when;
use icon::Icon;
use look::Look;
use theme::{Across, Align, Arrows, Cells, DatePlace, Down, Span, Theme, WeekToday};

pub use overlay::Wall;

/// The clock alone, as a set of the face's keys draws it `size` high at a
/// time of day: for a page that shows a look before it is saved, drawn by
/// what draws it on the screen. The picture of a drawn face; nothing for
/// a clock set in type, which a page sets in its own, or not shown.
pub fn clock_preview<'a>(
    drawn: &'a mut clock::Drawn,
    keys: &BTreeMap<String, String>,
    size: u32,
    wall: &Wall,
    now_ms: u64,
) -> Option<&'a Frame> {
    let theme = Theme::resolve(None, keys);
    if !theme.clock_show || theme.clock_face == clock::ClockKind::Type {
        return None;
    }
    // The second hand of a look that takes its accent from the cover is
    // shown in the accent of no cover.
    let accent = match theme.accent {
        theme::Paint::Fixed(colour) => colour,
        theme::Paint::Artwork => look::NEUTRAL.accent,
    };
    let text = format_time(&theme.clock_format, wall);
    drawn.set(
        &clock::Asked {
            kind: theme.clock_face,
            dial: theme.clock_dial,
            paints: theme.paints(accent),
            text: &text,
            wall,
            seconds: when::shows_seconds(&theme.clock_format),
            now_ms,
        },
        size,
    )?;
    drawn.frame()
}

/// The workspace version, as Cargo knows it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The line the binary prints to say what it is.
/// A line of the idle screen set in type, for a page: the date or the
/// clock in type as a look's keys describe them, `size` pixels high at a
/// moment, in the room its widest shape takes (every digit an 8) with the
/// words in the middle of it, as the face places a line. The fonts are the
/// page's, brought from the player; nothing where they have no bold face,
/// where the piece is not shown, or where the clock is drawn and not set.
pub fn line_preview(
    fonts: &Fonts,
    keys: &BTreeMap<String, String>,
    which: &str,
    size: u32,
    wall: &Wall,
    weather: Option<&Weather>,
) -> Option<Frame> {
    let theme = Theme::resolve(None, keys);
    let (shown, text, ink) = match which {
        "date" => (
            theme.date_show,
            format_time(&theme.date_format, wall),
            date_ink(&theme, weather),
        ),
        "clock" => (
            theme.clock_show && theme.clock_face == clock::ClockKind::Type,
            format_time(&theme.clock_format, wall),
            theme.clock_ink.unwrap_or(theme.ink),
        ),
        _ => return None,
    };
    if !shown || text.is_empty() {
        return None;
    }
    let widest: String = text
        .chars()
        .map(|c| if c.is_ascii_digit() { '8' } else { c })
        .collect();
    let room = ui::line(fonts, TextStyle::Bold, size, ink, &widest)?;
    let words = ui::line(fonts, TextStyle::Bold, size, ink, &text)?;
    let mut frame = Frame {
        blend: Default::default(),
        width: room.width,
        height: room.height,
        rgba: vec![0; (room.width * room.height * 4) as usize],
    };
    ui::blit(
        &mut frame,
        &words,
        (room.width as i32 - words.width as i32) / 2,
        0,
        255,
    );
    Some(frame)
}

pub fn banner() -> String {
    format!("glass-evo {VERSION}")
}

/// The bar's buttons, left to right.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Previous,
    Toggle,
    Next,
    VolumeDown,
    VolumeUp,
    More,
}

const BUTTONS: [Button; 6] = [
    Button::Previous,
    Button::Toggle,
    Button::Next,
    Button::VolumeDown,
    Button::VolumeUp,
    Button::More,
];

/// The sheet's tiles, left to right.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tile {
    Repeat,
    Random,
    Mute,
    /// The playing track among the player's favourites: lit when it is
    /// one, a press adds it or takes it out.
    Favourite,
    /// The player's library, playlists and radios, browsed over the theme.
    Browse,
    /// The queue as a list over the theme.
    Queue,
    /// A search of the player's sources, typed on the face's keyboard.
    Search,
    /// The player's power: off, reboot, standby where the board has it,
    /// on a page that asks before it acts.
    Power,
    /// The arrow back: as the look's `sheet.arrows` says, the meter before
    /// the one on show, stepped as a theme's own `meter.previous` button
    /// steps, or the theme before this one in the Manager's order, applied
    /// at once.
    ArrowPrev,
    /// The arrow on: the meter after the one on show, or the theme after
    /// this one.
    ArrowNext,
    /// The installed themes as a gallery of the Manager's previews.
    Themes,
    /// Play here: the player's sound on the device that draws the face,
    /// with the device's own volume on a page. Only where the host can
    /// play it and the player serves it (`play_here_shown`).
    PlayHere,
    /// The player's own page in the browser of the machine that draws the
    /// face. Only where the host offers it (`player_page_shown`).
    PlayerPage,
}

/// Every tile a sheet can hold: the rows' own in their order, then the one
/// of the column a host adds.
const TILES: [Tile; 13] = [
    Tile::ArrowPrev,
    Tile::ArrowNext,
    Tile::Themes,
    Tile::Power,
    Tile::Repeat,
    Tile::Random,
    Tile::Mute,
    Tile::PlayHere,
    Tile::Favourite,
    Tile::Browse,
    Tile::Queue,
    Tile::Search,
    Tile::PlayerPage,
];
/// The sheet's rows: the arrows (on the theme's meters, or on the themes)
/// and the themes' gallery at the top with the player's power beside them, the player's modes under them with Play here beside mute (its
/// cell empty where the host cannot play), the library below; the columns
/// follow from the longest row.
const TILE_ROWS: [&[Tile]; 3] = [
    &[Tile::ArrowPrev, Tile::ArrowNext, Tile::Themes, Tile::Power],
    &[Tile::Repeat, Tile::Random, Tile::Mute, Tile::PlayHere],
    &[Tile::Favourite, Tile::Browse, Tile::Queue, Tile::Search],
];

/// The column the sheet gains at its left where the host offers the
/// player's own page: the page's tile at its top, beside the row of the
/// screen and the machine (the arrows, the themes, the power), the cells
/// under it empty. Every other tile stands where it stands without the
/// column.
const PAGE_COLUMN: [Option<Tile>; 3] = [Some(Tile::PlayerPage), None, None];

/// Whether the sheet offers the player's own page: the host's word alone
/// (a remote display whose settings turn that extra on; the player's own
/// screen and a page in a browser never say it).
pub fn player_page_shown(view: &View) -> bool {
    view.input.player_page
}

/// Whether the sheet offers Play here: the host can play the sound (a
/// page in a browser, a remote display with an audio output; the player's
/// own screen never: the host's word, `here`) and the player serves it
/// (the plugin's switch, on its config line).
pub fn play_here_shown(view: &View) -> bool {
    view.input.play_here.here && view.input.play_here.served
}

/// How far a volume button moves the volume, in points of a hundred.
pub const VOLUME_STEP: u32 = 5;

/// How long the bar takes to fade in or out.
pub const FADE_MS: u64 = 200;
/// How long the bar stays after the last touch while playing: long enough
/// for a hand reaching out, in a car too.
pub const LINGER_MS: u64 = 6000;
/// How long after playback begins the bar leaves.
pub const AFTER_PLAY_MS: u64 = 2000;
/// How long a finger rests on volume down before it mutes.
pub const HOLD_MS: u64 = 600;
/// How long a stop that still names a track is taken for the gap between
/// two tracks: the player says "stop" there for a moment, and the plugin
/// waits as long before it believes a stop.
pub const TRACK_CHANGE_MS: u64 = 5000;

/// Whether the player plays, the gap between two tracks bridged. A pause is
/// the listener's own and counts at once, as does a stop that names no
/// track, the queue's end; a stop that still names a track, after playing,
/// counts only once it has lasted.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Playing {
    was: bool,
    stopped_at: Option<u64>,
}

impl Playing {
    /// Every frame: the player's word, and whether the face takes it as
    /// playing.
    pub fn settle(&mut self, now: u64, meta: &Metadata) -> bool {
        if meta.status == "play" {
            self.was = true;
            self.stopped_at = None;
            return true;
        }
        let between = self.was && meta.status == "stop" && !meta.title.is_empty();
        if between {
            let at = *self.stopped_at.get_or_insert(now);
            if now.saturating_sub(at) < TRACK_CHANGE_MS {
                return true;
            }
        }
        self.was = false;
        self.stopped_at = None;
        false
    }
}

/// The bar's place on a picture: the foot, a tenth of the height and at
/// least forty pixels, six buttons of equal width across it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bar {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

impl Bar {
    /// `scale` is the face size the display hands over: 1 as designed,
    /// more for a hand at arm's length; the bar never takes more than
    /// a third of the picture.
    pub fn for_picture(width: u32, height: u32, scale: f32) -> Self {
        Self::measured(width, height, scale, 72.0)
    }

    /// The bar at a theme's measure, in units of a 720th of the picture's
    /// height: 72 as designed.
    /// No bar at all, for a look that shows no buttons: nothing high at
    /// the screen's foot, so the lists and the idle screen take the whole.
    pub fn none(width: u32, height: u32) -> Self {
        Self {
            x: 0,
            y: height as i32,
            w: width,
            h: 0,
        }
    }

    pub fn measured(width: u32, height: u32, scale: f32, units: f32) -> Self {
        let h = ((height as f32 / 720.0 * units * scale.max(0.5)).round() as u32)
            .max(40)
            .min(height / 3);
        Self {
            x: 0,
            y: height.saturating_sub(h) as i32,
            w: width,
            h,
        }
    }

    fn slot_width(&self) -> u32 {
        self.w / BUTTONS.len() as u32
    }

    /// The button under a point, if the point is on the bar.
    pub fn button_at(&self, x: i32, y: i32) -> Option<Button> {
        if self.w == 0
            || y < self.y
            || y >= self.y + self.h as i32
            || x < self.x
            || x >= self.x + self.w as i32
        {
            return None;
        }
        let slot = ((x - self.x) as u32 * BUTTONS.len() as u32 / self.w) as usize;
        Some(BUTTONS[slot.min(BUTTONS.len() - 1)])
    }

    /// A button's rectangle: x, y, width, height. The last one runs to
    /// the bar's end.
    pub fn button_rect(&self, index: usize) -> (i32, i32, u32, u32) {
        let bw = self.slot_width();
        let x = index as u32 * bw;
        let w = if index + 1 == BUTTONS.len() {
            self.w - x
        } else {
            bw
        };
        (self.x + x as i32, self.y, w, self.h)
    }

    /// The sheet More opens: a grid of tiles with words, each the width
    /// of a button and a little taller, in rows standing on the bar at its
    /// right end. With `page`, the host's word that it offers the player's
    /// own page, the grid has one column more at its left.
    pub fn sheet(&self, page: bool) -> Sheet {
        let tw = self.slot_width();
        let th = self.h * 11 / 9;
        let lead = usize::from(page);
        let cols = lead + TILE_ROWS.iter().map(|row| row.len()).max().unwrap_or(1);
        let rows = TILE_ROWS.len();
        let w = tw * cols as u32;
        let h = th * rows as u32;
        Sheet {
            x: self.x + self.w as i32 - w as i32,
            y: self.y - h as i32,
            w,
            h,
            cols,
            lead,
            tw,
            th,
        }
    }
}

/// The sheet's place above the bar's right end, and its grid.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sheet {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub cols: usize,
    /// The columns before the rows' own: the one of the player's page
    /// where the host offers it, else none.
    pub lead: usize,
    pub tw: u32,
    pub th: u32,
}

impl Sheet {
    /// The tile a cell holds, if it holds one.
    fn cell(&self, row: usize, col: usize) -> Option<Tile> {
        match col.checked_sub(self.lead) {
            None => PAGE_COLUMN.get(row).copied().flatten(),
            Some(col) => TILE_ROWS.get(row).and_then(|tiles| tiles.get(col)).copied(),
        }
    }

    /// Every tile of the sheet with the number of its cell, row by row.
    pub fn tiles(self) -> impl Iterator<Item = (usize, Tile)> {
        (0..TILE_ROWS.len()).flat_map(move |row| {
            (0..self.cols).filter_map(move |col| {
                self.cell(row, col)
                    .map(|tile| (row * self.cols + col, tile))
            })
        })
    }

    /// Whether a point is on the sheet: on a tile, or on a cell that holds
    /// none.
    pub fn holds(&self, x: i32, y: i32) -> bool {
        self.w > 0
            && self.tw > 0
            && self.th > 0
            && y >= self.y
            && y < self.y + self.h as i32
            && x >= self.x
            && x < self.x + self.w as i32
    }

    /// The tile under a point, if the point is on one.
    pub fn tile_at(&self, x: i32, y: i32) -> Option<Tile> {
        if !self.holds(x, y) {
            return None;
        }
        let col = ((x - self.x) as u32 / self.tw) as usize;
        let row = ((y - self.y) as u32 / self.th) as usize;
        self.cell(row, col.min(self.cols - 1))
    }

    /// A tile's rectangle: x, y, width, height.
    pub fn tile_rect(&self, index: usize) -> (i32, i32, u32, u32) {
        let (col, row) = (index % self.cols, index / self.cols);
        (
            self.x + (col as u32 * self.tw) as i32,
            self.y + (row as u32 * self.th) as i32,
            self.tw,
            self.th,
        )
    }
}

fn plain(name: &str) -> Command {
    Command {
        name: name.to_string(),
        value: None,
    }
}

/// The command a button sends, given the player's state: the volume
/// buttons step from the volume as the player has it, and volume down on
/// a muted player unmutes instead; none for More, which only opens the
/// sheet.
pub fn command_for(button: Button, meta: &Metadata) -> Option<Command> {
    match button {
        Button::Previous => Some(plain("previous")),
        Button::Toggle => Some(plain("toggle")),
        Button::Next => Some(plain("next")),
        Button::VolumeDown if meta.mute => Some(mute_command(true)),
        Button::VolumeDown => Some(Command::with(
            "volume",
            serde_json::json!(meta.volume.saturating_sub(VOLUME_STEP)),
        )),
        Button::VolumeUp => Some(Command::with(
            "volume",
            serde_json::json!((meta.volume + VOLUME_STEP).min(100)),
        )),
        Button::More => None,
    }
}

/// Mute or unmute, as the player stands.
pub fn mute_command(muted: bool) -> Command {
    Command::with(
        "volume",
        serde_json::json!(if muted { "unmute" } else { "mute" }),
    )
}

/// The command a tile sends, given the player's state: repeat walks off,
/// all, single and off again; random, mute and the favourite turn over.
/// The arrows send what the look's `sheet.arrows` has them step: on the
/// meters a theme's own words for its buttons, `meter.previous` and
/// `meter.next`, which the display that draws the face carries out as it
/// does a theme's button (the step, and the player told); on the themes
/// the player's `theme` with `previous` or `next`.
pub fn tile_command(tile: Tile, meta: &Metadata, arrows: Arrows) -> Option<Command> {
    Some(match tile {
        // The places open their views; they send the player nothing. The
        // player's page is the host's to open, on a word of its own.
        Tile::Queue
        | Tile::Browse
        | Tile::Search
        | Tile::Power
        | Tile::Themes
        | Tile::PlayHere
        | Tile::PlayerPage => return None,
        Tile::ArrowPrev => match arrows {
            Arrows::Meters => Command::new("meter.previous"),
            Arrows::Themes => Command::with("theme", serde_json::json!("previous")),
        },
        Tile::ArrowNext => match arrows {
            Arrows::Meters => Command::new("meter.next"),
            Arrows::Themes => Command::with("theme", serde_json::json!("next")),
        },
        Tile::Repeat => {
            let next = match (meta.repeat, meta.repeat_single) {
                (false, _) => "all",
                (true, false) => "single",
                (true, true) => "off",
            };
            Command::with("repeat", serde_json::json!(next))
        }
        Tile::Random => Command::with("random", serde_json::json!(!meta.random)),
        Tile::Mute => mute_command(meta.mute),
        Tile::Favourite => Command::with("favourite", serde_json::json!(!meta.favourite)),
    })
}

/// Whether a tile is lit: its mode is on in the player.
/// Whether a tile wears the accent: a mode that is on, or Play here while
/// the host plays the sound (`play_here_on`, the host's own word).
pub fn tile_lit(tile: Tile, meta: &Metadata, play_here_on: bool) -> bool {
    match tile {
        Tile::Queue
        | Tile::Browse
        | Tile::Search
        | Tile::Power
        | Tile::ArrowPrev
        | Tile::ArrowNext
        | Tile::Themes
        | Tile::PlayerPage => false,
        Tile::Repeat => meta.repeat,
        Tile::Random => meta.random,
        Tile::Mute => meta.mute,
        Tile::Favourite => meta.favourite,
        Tile::PlayHere => play_here_on,
    }
}

/// The icon a button wears: play or pause as the player stands, and the
/// muted speaker on volume down while the player is muted.
pub fn button_icon(button: Button, meta: &Metadata) -> Icon {
    match button {
        Button::Previous => Icon::Previous,
        Button::Toggle if meta.status == "play" => Icon::Pause,
        Button::Toggle => Icon::Play,
        Button::Next => Icon::Next,
        Button::VolumeDown if meta.mute => Icon::Muted,
        Button::VolumeDown => Icon::Minus,
        Button::VolumeUp => Icon::Plus,
        Button::More => Icon::More,
    }
}

/// The icon a tile wears, saying how its mode stands in the player.
pub fn tile_icon(tile: Tile, meta: &Metadata) -> Icon {
    match tile {
        Tile::Queue => Icon::Queue,
        Tile::Repeat if meta.repeat && meta.repeat_single => Icon::RepeatOne,
        Tile::Repeat => Icon::Repeat,
        Tile::Random => Icon::Shuffle,
        Tile::Mute if meta.mute => Icon::Muted,
        Tile::Mute => Icon::Speaker,
        Tile::Favourite => Icon::Heart,
        Tile::Browse => Icon::Browse,
        Tile::Search => Icon::Search,
        Tile::Power => Icon::Power,
        Tile::ArrowPrev => Icon::Back,
        Tile::ArrowNext => Icon::Right,
        Tile::Themes => Icon::Themes,
        Tile::PlayHere => Icon::Headphones,
        Tile::PlayerPage => Icon::Globe,
    }
}

/// The word under a tile, saying what it is and, for a mode, how it stands.
pub fn tile_label(tile: Tile, meta: &Metadata, play_here_on: bool, arrows: Arrows) -> &'static str {
    match tile {
        Tile::PlayHere if play_here_on => "Playing here",
        Tile::PlayHere => "Play here",
        Tile::PlayerPage => "Volumio",
        Tile::Repeat if meta.repeat && meta.repeat_single => "Repeat one",
        Tile::Repeat => "Repeat",
        Tile::Random => "Random",
        Tile::Mute if meta.mute => "Muted",
        Tile::Mute => "Mute",
        Tile::Favourite => "Favourite",
        Tile::Browse => "Browse",
        Tile::Queue => "Queue",
        Tile::Search => "Search",
        Tile::Power => "Power",
        Tile::ArrowPrev => match arrows {
            Arrows::Meters => "Previous meter",
            Arrows::Themes => "Previous theme",
        },
        Tile::ArrowNext => match arrows {
            Arrows::Meters => "Next meter",
            Arrows::Themes => "Next theme",
        },
        Tile::Themes => "Themes",
    }
}

/// Whether the bar is on the glass, and how much of it: playing, it is
/// hidden until a touch and leaves by itself; not playing, it stays,
/// unless the look says the bar leaves the idle screen too, when it goes
/// the same way. Where the host has no link to its player the bar is not
/// to be had at all, by time or by touch, until it has one again. Times
/// are the display's clock in milliseconds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Presence {
    visible: bool,
    /// When the last fade began; none when the bar is settled.
    changed_at: Option<u64>,
    leave_at: Option<u64>,
    playing: bool,
    /// The look's word: the bar leaves while the player stands still too.
    idle_leaves: bool,
    /// The host's word: it has no link to its player.
    away: bool,
    /// Whether a frame was ever counted: a bar never yet shown has nothing
    /// to fade.
    seen: bool,
}

impl Presence {
    /// As the face starts: the bar there, settled, until playback or the
    /// look says otherwise.
    pub fn new() -> Self {
        Self {
            visible: true,
            changed_at: None,
            leave_at: None,
            playing: false,
            idle_leaves: false,
            away: false,
            seen: false,
        }
    }

    /// Every frame, before `tick`: the host's word on its link to the
    /// player. Without one the bar goes, fading where it stood and at once
    /// on a face that starts so, and no touch brings it. With the link
    /// back a bar that stays comes back by itself; one that leaves waits
    /// for a touch, as ever.
    pub fn link(&mut self, away: bool, now: u64) {
        if away == self.away {
            return;
        }
        self.away = away;
        if away {
            self.leave_at = None;
            if self.seen {
                self.set(false, now);
            } else {
                self.visible = false;
                self.changed_at = None;
            }
        } else if !self.leaves() {
            self.set(true, now);
        }
    }

    /// Whether the bar is one that leaves: while music plays, and on the
    /// idle screen when the look says so.
    fn leaves(&self) -> bool {
        self.playing || self.idle_leaves
    }

    fn set(&mut self, visible: bool, now: u64) {
        if self.visible != visible {
            // A fade in the other direction starts where this one stands.
            let done = match self.changed_at {
                Some(at) => now.saturating_sub(at).min(FADE_MS),
                None => FADE_MS,
            };
            self.changed_at = Some(now.saturating_sub(FADE_MS - done));
            self.visible = visible;
        }
    }

    /// Every frame: the bar becoming one that leaves (playback beginning,
    /// or the look saying the idle screen loses it too) sends it away
    /// after a moment; becoming one that stays brings it back; a linger
    /// that ran out sends it away. Without a link to the player none of
    /// that moves the bar: what the player does is noted for when the link
    /// is back.
    pub fn tick(&mut self, now: u64, playing: bool, idle_leaves: bool) {
        self.seen = true;
        let was = self.leaves();
        self.playing = playing;
        self.idle_leaves = idle_leaves;
        if self.away {
            return;
        }
        let leaves = self.leaves();
        if leaves != was {
            if leaves {
                self.leave_at = Some(now + AFTER_PLAY_MS);
            } else {
                self.leave_at = None;
                self.set(true, now);
            }
        }
        if leaves {
            if let Some(at) = self.leave_at {
                if now >= at {
                    self.leave_at = None;
                    self.set(false, now);
                }
            }
        }
    }

    /// A touch on the bar keeps it a while longer.
    pub fn kept(&mut self, now: u64) {
        if self.leaves() && !self.away {
            self.leave_at = Some(now + LINGER_MS);
        }
    }

    /// A touch on the picture away from the bar: brings the bar when it is
    /// away, sends it away when it is there and it is one that leaves.
    /// Nothing without a link to the player.
    pub fn touched(&mut self, now: u64) {
        if !self.leaves() || self.away {
            return;
        }
        if self.visible {
            self.leave_at = None;
            self.set(false, now);
        } else {
            self.set(true, now);
            self.leave_at = Some(now + LINGER_MS);
        }
    }

    /// Whether the bar takes touches now.
    pub fn visible(&self) -> bool {
        self.visible
    }

    /// How much of the bar shows, 0 to 255, through its fade.
    pub fn alpha(&self, now: u64) -> u8 {
        let since = match self.changed_at {
            Some(at) => now.saturating_sub(at).min(FADE_MS),
            None => FADE_MS,
        };
        let up = (since * 255 / FADE_MS) as u8;
        if self.visible {
            up
        } else {
            255 - up
        }
    }
}

impl Default for Presence {
    fn default() -> Self {
        Self::new()
    }
}

/// The face's state between frames: the bar's presence, whether the sheet
/// is open, the commands not yet taken, what a finger is down on and
/// since when, whether that press already acted as a long one, whether it
/// is the press that shuts the sheet, the icons at the size in use; and
/// what it draws with: the tokens, the look of the track, the icons in the
/// accent for what is lit, and the frost as last made.
#[derive(Default)]
pub struct Face {
    presence: Presence,
    playing: Playing,
    sheet_open: bool,
    pending: Vec<Command>,
    pressed: Option<Button>,
    pressed_tile: Option<Tile>,
    down_at: u64,
    held: bool,
    shutting: bool,
    icons: Option<icon::Set>,
    accents: Option<icon::Set>,
    tokens: Option<Tokens>,
    track: TrackLook,
    frost: Frost,
    clock: ClockFace,
    /// The queue as a list over the theme, when it is open.
    queue: lists::QueueView,
    /// The player's library browsed over the theme, and a search.
    browse: browse::BrowseView,
    /// The player's power, on a page that asks before it acts.
    power: power::PowerView,
    /// Play here: the device's own volume on a page, where the host plays.
    play_here: playhere::PlayHereView,
    /// The installed themes as a gallery, and a theme's variants.
    themes: themes::ThemesView,
    /// What was last drawn, as `stamp` puts it; none when nothing was.
    drawn: Option<u64>,
    /// The folders face themes are kept in, where the face was told them;
    /// else the launcher's word, `GLASS_FACES`.
    faces: Option<String>,
    /// The picture for when nothing plays, and the folder such pictures
    /// are kept in, where the face was told it; else the launcher's word,
    /// `GLASS_BACKGROUNDS`.
    idle: IdlePicture,
    backgrounds: Option<String>,
    /// When the player last came to stand still and when the screen was
    /// last touched, for the screen's going black; whether it is black
    /// now, and whether the press that wakes it is still down.
    idle_since: Option<u64>,
    touched_at: Option<u64>,
    dark: bool,
    waking: bool,
    /// When the screen began to go black, and when it began to come back,
    /// for the fade between.
    dark_since: Option<u64>,
    wake_since: Option<u64>,
    /// The face's word on the panel's power, said once per change: off
    /// once the black has come whole, on when it begins to go; whether the
    /// black stood whole last frame; and whether the player held the panel
    /// off last frame, so its coming back counts as a touch.
    screen_wish: Option<bool>,
    dark_whole: bool,
    panel_off: bool,
    fade_ms: u32,
}

/// The tokens in use, read on the first frame, with what they were read
/// for: the theme on show and the face's settings. They stand until a
/// view names another theme or other settings.
struct Tokens {
    theme: Theme,
    frosted: bool,
    theme_dir: String,
    /// The chosen look's folder, where its `face.txt` was read; empty for
    /// the built-in look.
    look_dir: String,
    settings: BTreeMap<String, String>,
}

/// A theme's text by its folder's name in one of the folders face themes
/// are kept in; a name that is not one folder's is no theme.
fn theme_file(base: &Path, name: &str) -> Option<PathBuf> {
    let name = name.trim();
    if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\']) {
        return None;
    }
    Some(base.join(name).join("face.txt"))
}

/// The folders face themes are kept in, the user's before the ones
/// glass-evo ships, parted by a colon. A theme is the first of its name
/// found, read where the display reads its own files: the file system on a
/// player, the page's file table in a browser.
fn theme_text(folders: &str, name: &str) -> Option<String> {
    folders
        .split(':')
        .filter(|folder| !folder.is_empty())
        .filter_map(|folder| theme_file(Path::new(folder), name))
        .find_map(|file| read_to_string(&file))
}

/// A theme's own folder, the first of the folders that holds its `face.txt`.
fn theme_folder(folders: &str, name: &str) -> Option<PathBuf> {
    folders
        .split(':')
        .filter(|folder| !folder.is_empty())
        .filter_map(|folder| theme_file(Path::new(folder), name))
        .find(|file| is_file(file))
        .and_then(|file| file.parent().map(Path::to_path_buf))
}

/// The names a sky's picture may have in a theme's `skies` folder, the
/// most telling first: a hot, heavy or night sky falls back to the plain
/// one, a night sky never to a day's.
fn sky_names(sky: Sky, day: bool, hot: bool, heavy: bool) -> Vec<&'static str> {
    match (sky, day) {
        (Sky::Clear, true) if hot => vec!["clear-hot", "clear-day"],
        (Sky::Clear, true) => vec!["clear-day"],
        (Sky::Clear, false) => vec!["clear-night"],
        (Sky::Partly, true) => vec!["partly-day"],
        (Sky::Partly, false) => vec!["partly-night"],
        (Sky::Cloudy, _) => vec!["cloudy"],
        (Sky::Fog, _) => vec!["fog"],
        (Sky::Drizzle, _) => vec!["drizzle"],
        (Sky::Rain, _) if heavy => vec!["rain-heavy", "rain"],
        (Sky::Rain, _) => vec!["rain"],
        (Sky::Snow, _) if heavy => vec!["snow-heavy", "snow"],
        (Sky::Snow, _) => vec!["snow"],
        (Sky::Thunder, true) => vec!["thunder"],
        (Sky::Thunder, false) => vec!["thunder-night", "thunder"],
    }
}

/// A sky's picture of a theme's own: the first of the names found in the
/// first of the folders that has it, `skies/<name>` with a picture's
/// ending beside a `face.txt`, read where the display reads its files.
/// Its frames with their delays, fitted to the side; none where no theme
/// brings one, and the sky is drawn.
fn theme_sky(sources: &[String], names: &[&str], side: u32) -> Option<Vec<(Frame, u32)>> {
    for dir in sources.iter().filter(|dir| !dir.is_empty()) {
        for name in names {
            for ending in ["gif", "png", "webp", "jpg", "jpeg"] {
                let path = Path::new(dir)
                    .join("skies")
                    .join(format!("{name}.{ending}"));
                if is_file(&path) {
                    if let Some(frames) = read_frames(&path, side) {
                        return Some(frames);
                    }
                }
            }
        }
    }
    None
}

/// The frame of a cycle with its own delays a moment falls on; the first
/// for a cycle of one frame.
fn frame_for(t_ms: u64, delays: &[u32]) -> usize {
    let total: u64 = delays.iter().map(|&d| u64::from(d.max(1))).sum();
    if delays.len() < 2 || total == 0 {
        return 0;
    }
    let mut t = t_ms % total;
    for (i, &d) in delays.iter().enumerate() {
        let d = u64::from(d.max(1));
        if t < d {
            return i;
        }
        t -= d;
    }
    0
}

/// What the theme on show brings for the face: the `face.txt` beside its
/// `meters.txt`, read where the display reads the theme's own files. None
/// where no theme is on show or the theme brings none.
fn brought_text(theme_dir: &str) -> Option<String> {
    if theme_dir.is_empty() {
        return None;
    }
    read_to_string(&Path::new(theme_dir).join("face.txt"))
}

/// The tokens for a view, three texts one over the other: the look its
/// settings name, from the folders the face was told or, on a player, the
/// ones the launcher names in `GLASS_FACES`; over it what the theme on
/// show brings; over both the user's own settings.
fn tokens_for(view: &View, faces: Option<&str>) -> Tokens {
    let chosen = view.settings.get("theme").and_then(|name| {
        let folders = match faces {
            Some(folders) => folders.to_string(),
            None => std::env::var("GLASS_FACES").ok()?,
        };
        theme_text(&folders, name)
    });
    let look_dir = view
        .settings
        .get("theme")
        .and_then(|name| {
            let folders = match faces {
                Some(folders) => folders.to_string(),
                None => std::env::var("GLASS_FACES").ok()?,
            };
            theme_folder(&folders, name)
        })
        .map(|dir| dir.to_string_lossy().into_owned())
        .unwrap_or_default();
    let brought = brought_text(view.theme_dir);
    let theme = Theme::layered(&[chosen.as_deref(), brought.as_deref()], view.settings);
    let frosted = theme.frosted(view.settings);
    Tokens {
        theme,
        frosted,
        theme_dir: view.theme_dir.to_string(),
        look_dir,
        settings: view.settings.clone(),
    }
}

impl Tokens {
    /// Whether these are the tokens for a view: read for the theme it has
    /// on show and from the settings it has.
    fn stand_for(&self, view: &View) -> bool {
        self.theme_dir == view.theme_dir && &self.settings == view.settings
    }
}

/// The picture of the user's own for when nothing plays, read for the
/// screen's size and darkened once: on a player a thread reads it and the
/// frames go on with the theme until it is in; in a browser it is read at
/// the frame that asks.
#[derive(Default)]
struct IdlePicture {
    /// The file, the size and the darkening the picture in hand was read for.
    key: Option<(String, u32, u32, u32)>,
    frame: Option<Frame>,
    pending: Option<PictureReading>,
    /// The picture before, kept while the change to the new one is drawn,
    /// and the moment the new one was asked for.
    prev: Option<Frame>,
    since: u64,
    /// The change as the player's line said: 0 at once, 1 a fade out to the
    /// ground and in, 2 the two crossed; and its length.
    transition: u8,
    ms: u32,
    /// The motion while the picture shows, where the line asks: when it
    /// began, how long the picture has, and which way it drifts. The zoom
    /// comes in sixteen steps, each a read of the picture a little larger.
    motion: Option<(u64, u32, u8)>,
    now: u64,
}

/// How much of the picture before and of the new one show while the change
/// is drawn, `elapsed` into a change of `ms`: a fade takes the old out to
/// the ground over the first half and the new in over the second; a merge
/// lays the new over the old by its share. None once the change is done,
/// or where there is none.
fn change_alphas(transition: u8, ms: u32, elapsed: u64) -> Option<(u8, u8)> {
    if transition == 0 || ms == 0 || elapsed >= u64::from(ms) {
        return None;
    }
    let t = elapsed as f32 / ms as f32;
    Some(match transition {
        1 if t < 0.5 => (((1.0 - 2.0 * t) * 255.0) as u8, 0),
        1 => (0, ((2.0 * t - 1.0) * 255.0) as u8),
        _ => (255, (t * 255.0) as u8),
    })
}

/// The zoom's step, 0 to 15, `elapsed` into a showing of `span`: the
/// picture is read a half per cent larger at each.
fn zoom_step(span: u32, elapsed: u64) -> u8 {
    if span == 0 {
        return 0;
    }
    (elapsed.saturating_mul(16) / u64::from(span)).min(15) as u8
}

/// Where a picture `extra` wider and taller than the screen stands,
/// `elapsed` into a showing of `span`, drifting `dir` (0 to 3) from one
/// corner towards the opposite: the offset to draw it at, never positive.
/// The burn-in guard's shift of the idle pieces at an instant: none while
/// the guard is off; else, every `every` minutes of the display's clock a
/// new pair within `[-px, px]` on each axis, drawn from the step's number
/// through a small integer mix so the positions spread over the whole
/// square. The display's clock is its own (it starts with it), so each
/// face walks its own path; what matters is that no bright pixel stands
/// still for long on any one of them.
fn guard_shift(on: bool, px: u32, every_min: u32, now_ms: u64) -> (i32, i32) {
    if !on || px == 0 {
        return (0, 0);
    }
    let step = now_ms / (every_min.max(1) as u64 * 60_000);
    // splitmix64's mixing, enough to scatter consecutive steps.
    let mut z = step.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    let span = 2 * px as u64 + 1;
    let dx = (z % span) as i32 - px as i32;
    let dy = ((z >> 16) % span) as i32 - px as i32;
    (dx, dy)
}

fn drift(extra: (u32, u32), span: u32, elapsed: u64, dir: u8) -> (i32, i32) {
    if span == 0 {
        return (0, 0);
    }
    let t = (elapsed as f32 / span as f32).clamp(0.0, 1.0);
    let (tx, ty) = match dir & 3 {
        0 => (t, t),
        1 => (1.0 - t, t),
        2 => (t, 1.0 - t),
        _ => (1.0 - t, 1.0 - t),
    };
    (
        -((extra.0 as f32 * tx) as i32),
        -((extra.1 as f32 * ty) as i32),
    )
}

#[cfg(not(target_arch = "wasm32"))]
struct PictureReading(std::sync::mpsc::Receiver<Option<Frame>>);
#[cfg(target_arch = "wasm32")]
struct PictureReading(Option<Frame>);

/// A picture file made to cover `w` by `h` and darkened by `dim`.
fn idle_frame(path: &Path, w: u32, h: u32, dim: f32) -> Option<Frame> {
    let mut frame = read_covering(path, w, h)?;
    let keep = ((1.0 - dim.clamp(0.0, 0.9)) * 256.0) as u32;
    for pixel in frame.rgba.as_chunks_mut::<4>().0 {
        for channel in &mut pixel[..3] {
            *channel = ((u32::from(*channel) * keep) >> 8) as u8;
        }
        pixel[3] = 255;
    }
    Some(frame)
}

impl PictureReading {
    #[cfg(not(target_arch = "wasm32"))]
    fn of(path: PathBuf, w: u32, h: u32, dim: f32) -> Self {
        let (send, receive) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(idle_frame(&path, w, h, dim));
        });
        PictureReading(receive)
    }

    #[cfg(target_arch = "wasm32")]
    fn of(path: PathBuf, w: u32, h: u32, dim: f32) -> Self {
        PictureReading(idle_frame(&path, w, h, dim))
    }

    /// What was read, once it has been; none where the file is no picture.
    #[cfg(not(target_arch = "wasm32"))]
    fn done(&mut self) -> Option<Option<Frame>> {
        match self.0.try_recv() {
            Ok(found) => Some(found),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(None),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn done(&mut self) -> Option<Option<Frame>> {
        Some(self.0.take())
    }
}

/// The file of a picture by its name in the folder such pictures are kept
/// in; a name that is not one file's name there is no picture.
fn idle_file(folder: &str, name: &str) -> Option<PathBuf> {
    let name = name.trim();
    if folder.is_empty() || name.is_empty() || name.starts_with('.') || name.contains(['/', '\\']) {
        return None;
    }
    Some(Path::new(folder).join(name))
}

impl IdlePicture {
    /// Follow what is asked: the picture `file` for a screen of `w` by `h`,
    /// darkened by `dim`, or none; `line` is the player's word while the
    /// pictures show in turn (the change to a new one, the motion while it
    /// shows), `now` the clock in milliseconds. Says whether a picture is in
    /// hand, the one before counting while the change to the new is drawn.
    fn follow(
        &mut self,
        file: Option<PathBuf>,
        w: u32,
        h: u32,
        dim: f32,
        line: Option<&PictureLine>,
        now: u64,
    ) -> bool {
        self.now = now;
        let Some(file) = file else {
            *self = Self::default();
            return false;
        };
        let name = file.to_string_lossy().into_owned();
        let line = line.filter(|l| !l.name.trim().is_empty());
        let other = self.key.as_ref().is_some_and(|k| k.0 != name);
        if other || self.key.is_none() {
            // A new picture: the one in hand stands while the change is drawn.
            self.prev = if other { self.frame.take() } else { None };
            self.since = now;
            self.transition = match line.map(|l| l.transition.as_str()) {
                Some("fade") => 1,
                Some("merge") => 2,
                _ => 0,
            };
            self.ms = line.map(|l| l.ms).unwrap_or(0);
            self.motion = line.filter(|l| l.motion && l.span >= 1000).map(|l| {
                (
                    now,
                    l.span,
                    (name.len() as u8).wrapping_add(name.bytes().last().unwrap_or(0)) & 3,
                )
            });
        }
        if self.prev.is_some()
            && change_alphas(self.transition, self.ms, now.saturating_sub(self.since)).is_none()
        {
            self.prev = None;
        }
        // The size read: the screen's, or a half per cent larger at each of the zoom's steps.
        let step = self
            .motion
            .map(|(from, span, _)| zoom_step(span, now.saturating_sub(from)))
            .unwrap_or(0);
        let (rw, rh) = (
            w.saturating_mul(1000 + 5 * u32::from(step)) / 1000,
            h.saturating_mul(1000 + 5 * u32::from(step)) / 1000,
        );
        let key = (name, rw, rh, (dim * 1000.0) as u32);
        if self.key.as_ref() != Some(&key) {
            self.key = Some(key);
            // Another picture: nothing in hand until it is read; a larger
            // read of the same: the one in hand stands until the new lands.
            if other || self.frame.is_none() {
                self.frame = None;
            }
            self.pending = Some(PictureReading::of(file, rw, rh, dim));
        }
        if let Some(found) = self.pending.as_mut().and_then(PictureReading::done) {
            self.pending = None;
            if found.is_some() || self.frame.is_none() {
                self.frame = found;
            }
        }
        self.frame.is_some() || self.prev.is_some()
    }

    /// Where the picture in hand is drawn: at the screen's corner, or
    /// drifting where the motion carries it.
    fn offset(&self, w: u32, h: u32) -> (i32, i32) {
        let Some((from, span, dir)) = self.motion else {
            return (0, 0);
        };
        let Some(own) = self.frame.as_ref() else {
            return (0, 0);
        };
        drift(
            (own.width.saturating_sub(w), own.height.saturating_sub(h)),
            span,
            self.now.saturating_sub(from),
            dir,
        )
    }

    /// The alphas of the picture before and of the new while the change is drawn.
    fn change(&self) -> Option<(u8, u8)> {
        self.prev.as_ref()?;
        change_alphas(
            self.transition,
            self.ms,
            self.now.saturating_sub(self.since),
        )
    }
}

/// The look of the track on show: read from the cover off the frame's
/// path, the look before it standing until the new one is in.
struct TrackLook {
    /// The cover's file the look in use was read from, or is being read
    /// from; none before the first frame, so the first always resolves.
    cover: Option<String>,
    look: Look,
    pending: Option<Reading>,
}

/// A cover being read for its colours. On a player a thread reads it and
/// the frames go on; in a browser, where there is no thread to hand it to,
/// it is read at the frame that asks, a sixty-fourth of the cover at most.
#[cfg(not(target_arch = "wasm32"))]
struct Reading(std::sync::mpsc::Receiver<Option<Look>>);
#[cfg(target_arch = "wasm32")]
struct Reading(Option<Look>);

impl Reading {
    #[cfg(not(target_arch = "wasm32"))]
    fn of(path: PathBuf) -> Self {
        let (send, receive) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(read_art(&path, 64, 64, None).map(|cover| look::of_cover(&cover)));
        });
        Reading(receive)
    }

    #[cfg(target_arch = "wasm32")]
    fn of(path: PathBuf) -> Self {
        Reading(read_art(&path, 64, 64, None).map(|cover| look::of_cover(&cover)))
    }

    /// What was read, once it has been: the cover's look, or none where
    /// the cover could not be read. Nothing while the reading goes on.
    #[cfg(not(target_arch = "wasm32"))]
    fn done(&mut self) -> Option<Option<Look>> {
        match self.0.try_recv() {
            Ok(found) => Some(found),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(None),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn done(&mut self) -> Option<Option<Look>> {
        Some(self.0.take())
    }
}

impl Default for TrackLook {
    fn default() -> Self {
        Self {
            cover: None,
            look: look::NEUTRAL,
            pending: None,
        }
    }
}

impl TrackLook {
    /// The look for the cover's file as the player has it now. Returns
    /// whether the look changed with this call.
    fn follow(&mut self, theme: &Theme, cover: &str) -> bool {
        let fixed = matches!(
            (theme.tint, theme.accent),
            (theme::Paint::Fixed(_), theme::Paint::Fixed(_))
        );
        if self.cover.as_deref() != Some(cover) {
            self.cover = Some(cover.to_string());
            self.pending = None;
            if cover.is_empty() || fixed {
                let before = self.look;
                self.look = look::resolve(theme, None);
                return self.look != before;
            }
            self.pending = Some(Reading::of(PathBuf::from(cover)));
        }
        if let Some(found) = self.pending.as_mut().and_then(Reading::done) {
            self.pending = None;
            let before = self.look;
            let from_cover = found.unwrap_or(look::NEUTRAL);
            self.look = Look {
                tint: match theme.tint {
                    theme::Paint::Fixed(c) => c,
                    theme::Paint::Artwork => from_cover.tint,
                },
                accent: match theme.accent {
                    theme::Paint::Fixed(c) => c,
                    theme::Paint::Artwork => from_cover.accent,
                },
            };
            return self.look != before;
        }
        false
    }
}

/// Frosted glass over a moving picture: a band of the frame taken at an
/// eighth, blurred there and stretched back. The band as last frosted is
/// kept with a sum of what lay under it, so a picture that stands still
/// under the glass is frosted once.
#[derive(Default)]
struct Frost {
    held: Vec<(Rect, u64, Vec<u8>)>,
}

type Rect = (u32, u32, u32, u32);

fn band_sum(frame: &Frame, (x, y, w, h): Rect) -> u64 {
    let mut sum = 0xcbf29ce484222325u64;
    for row in y..y + h {
        let start = ((row * frame.width + x) * 4) as usize;
        for chunk in frame.rgba[start..start + (w * 4) as usize]
            .as_chunks::<8>()
            .0
        {
            let word = u64::from_le_bytes([
                chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
            ]);
            sum = (sum ^ word).wrapping_mul(0x100000001b3);
        }
    }
    sum
}

impl Frost {
    /// Frost a rectangle of the frame in place, `alpha` of the way.
    fn apply(&mut self, frame: &mut Frame, x: i32, y: i32, w: u32, h: u32, alpha: u8) {
        // The part of the band that lies on the picture.
        let x1 = (x.saturating_add(w as i32)).clamp(0, frame.width as i32) as u32;
        let y1 = (y.saturating_add(h as i32)).clamp(0, frame.height as i32) as u32;
        let x = x.clamp(0, frame.width as i32) as u32;
        let y = y.clamp(0, frame.height as i32) as u32;
        let (w, h) = (x1.saturating_sub(x), y1.saturating_sub(y));
        if w < 8 || h < 4 || alpha == 0 {
            return;
        }
        let rect = (x, y, w, h);
        let sum = band_sum(frame, rect);
        let at = match self.held.iter().position(|(r, _, _)| *r == rect) {
            Some(at) => at,
            None => {
                // The bar's band, the sheet's, the clock's and the date's: four at most are kept.
                if self.held.len() >= 4 {
                    self.held.remove(0);
                }
                self.held.push((rect, !sum, Vec::new()));
                self.held.len() - 1
            }
        };
        if self.held[at].1 != sum {
            let mut band = Vec::with_capacity((w * h * 4) as usize);
            for row in y..y + h {
                let start = ((row * frame.width + x) * 4) as usize;
                band.extend_from_slice(&frame.rgba[start..start + (w * 4) as usize]);
            }
            let band = Frame {
                blend: Default::default(),
                width: w,
                height: h,
                rgba: band,
            };
            let small = blur(&fit_art(&band, (w / 8).max(4), (h / 8).max(2)), 2);
            self.held[at] = (rect, sum, fit_art(&small, w, h).rgba);
        }
        let frosted = &self.held[at].2;
        let a = alpha as u32;
        for row in 0..h {
            let to = (((y + row) * frame.width + x) * 4) as usize;
            let from = (row * w * 4) as usize;
            let (dst, src) = (
                &mut frame.rgba[to..to + (w * 4) as usize],
                &frosted[from..from + (w * 4) as usize],
            );
            if alpha == 255 {
                dst.copy_from_slice(src);
            } else {
                for (d, s) in dst.iter_mut().zip(src) {
                    *d = ((*s as u32 * a + *d as u32 * (255 - a)) / 255) as u8;
                }
            }
        }
    }
}

impl Face {
    pub fn new() -> Self {
        Self::default()
    }

    /// The face told where its themes are kept: folders parted by a colon,
    /// the user's before the ones that ship. In a browser, where no
    /// launcher names them, the page's file table holds them under these.
    pub fn with_faces(folders: &str) -> Self {
        Self {
            faces: Some(folders.to_string()),
            ..Self::default()
        }
    }

    /// The commands queued so far, for a test to look at.
    pub fn pending(&self) -> &[Command] {
        &self.pending
    }

    /// The bar's presence, for a test to look at.
    pub fn presence(&self) -> &Presence {
        &self.presence
    }

    /// Whether the sheet is open, for a test to look at.
    pub fn sheet_open(&self) -> bool {
        self.sheet_open
    }
}

fn share(of: f32, alpha: u8) -> u8 {
    (of.clamp(0.0, 1.0) * alpha as f32).round() as u8
}

/// Whether the face says what it sees: the display's own log level, as the
/// launcher hands it over, at its finest.
fn verbose() -> bool {
    std::env::var("GLASS_LOG")
        .map(|v| v.contains("verbose"))
        .unwrap_or(false)
}

/// How much of the buttons' ink the mark of a player that is away shows
/// in: there to be read, and quieter than a control.
const AWAY_MARK: f32 = 0.6;

/// Where the mark of a player that is away stands: the last of the bar's
/// cells, at the foot's right end, where More stands while the player is
/// there; the same place on a look that shows no bar. Moved with the idle
/// pieces by the look's burn-in guard, since it may stand for a night.
fn away_mark_rect(view: &View, theme: &Theme) -> (i32, i32, u32, u32) {
    let bar = Bar::measured(view.width, view.height, view.scale, theme.measure_bar);
    let (x, y, w, h) = bar.button_rect(BUTTONS.len() - 1);
    let (dx, dy) = guard_shift(
        theme.idle_guard,
        theme.idle_guard_px,
        theme.idle_guard_every,
        view.now_ms,
    );
    (x + dx, y + dy, w, h)
}

/// An icon in the middle of a rectangle.
fn place(frame: &mut Frame, icon: &Frame, rect: (i32, i32, u32, u32), alpha: u8) {
    let (x, y, w, h) = rect;
    ui::blit(
        frame,
        icon,
        x + (w as i32 - icon.width as i32) / 2,
        y + (h as i32 - icon.height as i32) / 2,
        alpha,
    );
}

/// A time set in a pattern, as `strftime` reads it: `%H:%M`, `%-I:%M %p`,
/// `%A %-d %B`. Nothing when the pattern cannot be read or gives nothing.
pub fn format_time(pattern: &str, wall: &Wall) -> String {
    when::format(pattern, wall)
}

/// The size a line is set at so that it fits: the size wanted, or less by
/// as much as its room at that size exceeds the room there is; never
/// under twelve pixels.
fn fitted_size(wanted: u32, room: (u32, u32), most: (u32, u32)) -> u32 {
    if room.0 <= most.0 && room.1 <= most.1 {
        return wanted;
    }
    let by = (most.0 as f32 / room.0.max(1) as f32).min(most.1 as f32 / room.1.max(1) as f32);
    ((wanted as f32 * by).floor() as u32).max(12)
}

/// The least room a glass keeps about its words, in units of a 720th of
/// the picture's height: sideways, and above and below. Words larger than
/// fit beside the margins and the room designed take both, down to this.
const LEAST_PAD: (f32, f32) = (6.0, 4.0);

/// The room a glass keeps about words `words` long in a space `space`
/// long: the room designed while that much is left on either side, and
/// less as the words take more of the space, never under the least.
fn pad_about(space: u32, words: u32, designed: u32, least: u32) -> u32 {
    (space.saturating_sub(words) / 2).clamp(least.min(designed), designed)
}

/// A line set in type: rastered when its words, its size or its ink
/// change, not every frame; with the room the widest words of its shape
/// take, every digit an 8, so the glass behind it stands still while the
/// digits change; and set smaller than wanted where it would not fit.
#[derive(Default)]
struct Line {
    set_for: Option<(String, u32, [u8; 3])>,
    frame: Option<Frame>,
    /// The shape, the size wanted and the room there was, the fit was made for.
    fit_for: Option<(String, u32, (u32, u32))>,
    size: u32,
    room: (u32, u32),
}

impl Line {
    /// Set the words at the size wanted, or the largest that fits in
    /// `most`; the room they take, or nothing when there is nothing to
    /// set or no face to set it in.
    fn set(
        &mut self,
        fonts: &Fonts,
        text: String,
        wanted: u32,
        ink: [u8; 3],
        most: (u32, u32),
    ) -> Option<(u32, u32)> {
        if text.is_empty() {
            return None;
        }
        let widest: String = text
            .chars()
            .map(|c| if c.is_ascii_digit() { '8' } else { c })
            .collect();
        if self.fit_for.as_ref().map(|(w, s, m)| (w.as_str(), *s, *m))
            != Some((widest.as_str(), wanted, most))
        {
            let line = ui::line(fonts, TextStyle::Bold, wanted, ink, &widest)?;
            self.size = fitted_size(wanted, (line.width, line.height), most);
            self.room = (line.width, line.height);
            if self.size != wanted {
                let line = ui::line(fonts, TextStyle::Bold, self.size, ink, &widest)?;
                self.room = (line.width, line.height);
            }
            self.fit_for = Some((widest, wanted, most));
        }
        if self.set_for.as_ref().map(|(t, s, i)| (t.as_str(), *s, *i))
            != Some((text.as_str(), self.size, ink))
        {
            self.frame = ui::line(fonts, TextStyle::Bold, self.size, ink, &text);
            self.set_for = Some((text, self.size, ink));
        }
        self.frame.as_ref().map(|_| self.room)
    }

    /// The line in the middle of a width, at an opacity.
    fn place(&self, frame: &mut Frame, x: i32, y: i32, width: u32, opacity: f32) {
        if let Some(line) = self.frame.as_ref() {
            ui::blit(
                frame,
                line,
                x + (width as i32 - line.width as i32) / 2,
                y,
                share(opacity, 255),
            );
        }
    }
}

/// A temperature as a forecast says it: whole degrees.
fn degrees(value: f32) -> String {
    // Minus nought is nought.
    format!("{}\u{b0}", value.round() as i32)
}

/// The forecast: today in a line, how it is now where the player was told
/// (the sky and the temperature), then the day (its sky, its lowest and
/// its highest); a span's columns; or the week with today's weather set
/// with it. The skies are drawn, the figures set in type; all of it
/// rastered when what it says, its size or its ink change, not every frame.
#[derive(Default)]
struct ForecastLine {
    /// Today's figures: the temperature now, the low, the slash, the high.
    /// Where today leads the week, `now` is the temperature now set large
    /// in today's column.
    now: Line,
    lo: Line,
    slash: Line,
    hi: Line,
    /// The skies' cycles, and which sky stands for now and for the day.
    skies: Skies,
    now_key: Option<SkyKey>,
    day_key: Option<SkyKey>,
    /// Whether the skies move, whether thunder flashes, whether they are
    /// in colour.
    motion: bool,
    flashes: bool,
    colour: bool,
    /// The folders a theme's own skies are looked for in: the meter theme's
    /// on show, then the chosen look's.
    sources: Vec<String>,
    /// NOW, MIN and MAX, set letter by letter with room between, for a
    /// size and an ink; and how far up into the numbers' descent they sit.
    captions: Option<(u32, [u8; 3], [Frame; 3])>,
    caption_up: u32,
    /// What the forecast says, the size wanted and the room there was, the
    /// fit was made for, and the size it came to.
    fit_for: Option<(Said, u32, (u32, u32), u32)>,
    has_now: bool,
    /// The room today's line takes as it stands.
    line_room: (u32, u32),
    /// A span's columns, each a label over a sky over a figure, and their
    /// shape: the skies' side, the width of a column and the heights of
    /// the label and the figure rows.
    columns: Vec<Column>,
    column_side: u32,
    column_width: u32,
    label_height: u32,
    figure_height: u32,
    /// The shape that stands.
    shape: Shape,
}

/// The shape the forecast stands in.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Shape {
    /// Today's line.
    #[default]
    Line,
    /// A span's columns. Today's own column before the week's is one of
    /// them.
    Columns,
    /// The week's columns led by today: the sky now large before them,
    /// the temperature now where today's sky stood.
    Lead,
    /// Today's line above the week's columns.
    Stacked,
}

/// What the forecast says and the shape it says it in: what a fit is made
/// for.
#[derive(Clone, PartialEq, Debug, Default)]
struct Said {
    span: Span,
    shape: Shape,
    /// The temperature now, where the shape sets it outside the columns:
    /// in today's line, and large where today leads the week.
    now: Option<String>,
    /// The day's lowest and highest, where today's line stands.
    day: Option<(String, String)>,
    /// What the columns say.
    entries: Vec<Entry>,
}

impl Said {
    /// What a reading says in a span, with today's place in the week. The
    /// place takes the week alone, and a reading that holds both the
    /// week's days and a temperature now; anywhere else the span stands as
    /// it is.
    fn of(weather: &Weather, span: Span, today: WeekToday, twelve: bool) -> Self {
        let mut entries = ForecastLine::entries(weather, span, twelve);
        let today = match (span, weather.now) {
            (Span::Week, Some(_)) if !entries.is_empty() => today,
            _ => WeekToday::None,
        };
        let shape = match (span, today) {
            (Span::Today, _) => Shape::Line,
            (_, WeekToday::None | WeekToday::Column) => Shape::Columns,
            (_, WeekToday::Lead) => Shape::Lead,
            (_, WeekToday::Line) => Shape::Stacked,
        };
        if let (WeekToday::Column, Some(now)) = (today, weather.now) {
            entries.insert(0, Entry::now(weather, now));
        }
        let line = matches!(shape, Shape::Line | Shape::Stacked);
        Said {
            span,
            shape,
            now: weather
                .now
                .filter(|_| line || shape == Shape::Lead)
                .map(degrees),
            day: line.then(|| (degrees(weather.low), degrees(weather.high))),
            entries,
        }
    }

    /// The room it takes at a size, measured with every digit an 8;
    /// nothing with no face to set it in.
    fn room(&self, fonts: &Fonts, size: u32, ink: [u8; 3]) -> Option<(u32, u32)> {
        let line = || {
            let (low, high) = self.day.as_ref()?;
            ForecastLine::line_measure(fonts, self.now.as_deref(), low, high, size, ink)
        };
        let columns = || {
            let lead = self.now.as_deref().filter(|_| self.shape == Shape::Lead);
            let (width, label, figure) =
                ForecastLine::columns_measure(fonts, &self.entries, lead, size, ink)?;
            Some(ForecastLine::columns_room(
                self.entries.len() as u32,
                size,
                label,
                figure,
                width,
            ))
        };
        match self.shape {
            Shape::Line => line(),
            Shape::Columns => columns(),
            Shape::Lead => Some(ForecastLine::lead_room(columns()?, size)),
            Shape::Stacked => Some(ForecastLine::stacked_room(line()?, columns()?, size)),
        }
    }
}

/// One column of a span: its label (the hour, or the weekday), its sky,
/// and its figure (the temperature, or the low and the high).
#[derive(Default)]
struct Column {
    label: Line,
    /// The figure in parts: one for an hour's temperature; the low, the
    /// slash and the high for a day, so each temperature can take its own
    /// colour.
    parts: Vec<Line>,
    sky: Option<SkyKey>,
}

/// A sky as the cache knows it: its kind (as a number, the kind having no
/// hash of its own), day or night, hot or not, heavy or not, its side, in
/// colour or not, and its ink.
type SkyKey = (u8, bool, bool, bool, u32, bool, [u8; 3]);

/// The skies' frames: each cycle rastered once per key and kept while the
/// sky is on show; thunder's two frames, dark and lit.
#[derive(Default)]
struct Skies {
    frames: HashMap<SkyKey, (Sky, Vec<Frame>, Option<Vec<u32>>)>,
}

impl Skies {
    /// The key of a sky at a temperature (hot from 30 °C) and a code
    /// (heavy by it), a side, in colour or not, in an ink.
    fn key(
        sky: Sky,
        day: bool,
        celsius: f32,
        code: u8,
        side: u32,
        colour: bool,
        ink: [u8; 3],
    ) -> SkyKey {
        (
            sky as u8,
            day,
            celsius >= 30.0,
            icon::heavy(code),
            side.max(1),
            colour,
            ink,
        )
    }

    /// Have the cycle for a key in hand: a theme's own frames with their
    /// delays where the theme brings the sky, else the drawn cycle.
    fn keep(&mut self, key: SkyKey, sky: Sky, theme: impl FnOnce() -> Option<Vec<(Frame, u32)>>) {
        self.frames.entry(key).or_insert_with(|| {
            if let Some(own) = theme() {
                let (frames, delays): (Vec<Frame>, Vec<u32>) = own.into_iter().unzip();
                return (sky, frames, Some(delays));
            }
            let (_, day, hot, heavy, side, colour, ink) = key;
            let palette = if colour {
                icon::Palette::colour(ink)
            } else {
                icon::Palette::ink(ink)
            };
            let frames = if sky == Sky::Thunder {
                vec![
                    icon::sky_frame(sky, day, hot, heavy, side, &palette, 0, false),
                    icon::sky_frame(sky, day, hot, heavy, side, &palette, 0, true),
                ]
            } else {
                let count = icon::cycle(sky, day, hot).map_or(1, |(frames, _)| frames);
                (0..count)
                    .map(|frame| {
                        icon::sky_frame(sky, day, hot, heavy, side, &palette, frame, false)
                    })
                    .collect()
            };
            (sky, frames, None)
        });
    }

    /// Which frame of a key stands at a moment: 0 while the skies do not
    /// move, thunder's lit frame in a flash, else the cycle's.
    fn index(&self, key: SkyKey, t_ms: u64, motion: bool, flashes: bool) -> usize {
        let Some((sky, frames, delays)) = self.frames.get(&key) else {
            return 0;
        };
        if !motion {
            0
        } else if let Some(delays) = delays {
            frame_for(t_ms, delays).min(frames.len().saturating_sub(1))
        } else if *sky == Sky::Thunder {
            usize::from(flashes && icon::flash_at(t_ms))
        } else {
            (icon::frame_at(*sky, key.1, key.2, t_ms) as usize).min(frames.len().saturating_sub(1))
        }
    }

    /// The frame of a key at a moment.
    fn at(&self, key: SkyKey, t_ms: u64, motion: bool, flashes: bool) -> Option<&Frame> {
        let (_, frames, _) = self.frames.get(&key)?;
        frames.get(self.index(key, t_ms, motion, flashes))
    }

    /// Let go of every cycle but those in use.
    fn keep_only(&mut self, used: &[SkyKey]) {
        self.frames.retain(|key, _| used.contains(key));
    }
}

/// A temperature in Celsius, from the reading's unit.
fn celsius(temp: f32, unit: &str) -> f32 {
    if unit.eq_ignore_ascii_case("F") {
        (temp - 32.0) * 5.0 / 9.0
    } else {
        temp
    }
}

/// What a column says: its label, its figure in parts (each its words and
/// the temperature it is, none for the slash), the weather's code and
/// whether it is day; and whether it is the weather now and no hour's or
/// day's, whose temperature takes the heatmap wherever that is on.
#[derive(Clone, PartialEq, Debug)]
struct Entry {
    label: String,
    parts: Vec<(String, Option<f32>)>,
    code: u8,
    day: bool,
    now: bool,
}

impl Entry {
    /// The weather now as a column of its own: NOW, the word today's line
    /// sets under the same temperature, the sky now and the temperature.
    fn now(weather: &Weather, now: f32) -> Self {
        Entry {
            label: "NOW".to_string(),
            parts: vec![(degrees(now), Some(now))],
            code: weather.code,
            day: weather.day,
            now: true,
        }
    }
}

/// The forecast's proportions, Just a Nerd's choices of 2026-10-07 (T21 and C4).
/// Today's size is its numbers' size, as it always was, so the size's
/// slider reaches as far as every other piece's: the skies, the captions
/// under the numbers and how far the captions sit up into the numbers'
/// descent are shares of that. A span's size is its skies'; its figures
/// and labels are shares of that, and so is the temperature now where
/// today leads the week: set in the room of today's sky, a little larger
/// than the sky's side, so its digits stand about four fifths as high.
const TODAY_SKY: f32 = 80.0 / 48.0;
const TODAY_CAPTION: f32 = 18.0 / 48.0;
const TODAY_CAPTION_UP: f32 = 6.0 / 48.0;
const FIGURE: f32 = 0.54;
const LABEL: f32 = 0.4;
const LEAD_FIGURE: f32 = 1.1;

/// The heatmap: the colour of a temperature, from the cold colour at
/// -10 °C through an ink at 12 to the warm colour at 30, straight between
/// the stops and held beyond them; read in Celsius.
fn heat_colour(celsius: f32, cold: [u8; 3], ink: [u8; 3], warm: [u8; 3]) -> [u8; 3] {
    let mix = |a: [u8; 3], b: [u8; 3], t: f32| -> [u8; 3] {
        let t = t.clamp(0.0, 1.0);
        [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
    };
    if celsius <= 12.0 {
        mix(cold, ink, (celsius + 10.0) / 22.0)
    } else {
        mix(ink, warm, (celsius - 12.0) / 18.0)
    }
}

/// The heatmap as the look sets it for a reading: its ends, the ink in the
/// middle, whether the week's days take it, and the reading's unit.
#[derive(Clone, Copy)]
struct Heat {
    cold: [u8; 3],
    ink: [u8; 3],
    warm: [u8; 3],
    days: bool,
    fahrenheit: bool,
}

impl Heat {
    fn from(theme: &Theme, weather: &Weather) -> Option<Heat> {
        theme.weather_heat.then_some(Heat {
            cold: theme.weather_cold,
            ink: theme.weather_ink.unwrap_or(theme.ink),
            warm: theme.weather_warm,
            days: theme.weather_heat_days,
            fahrenheit: weather.unit.eq_ignore_ascii_case("F"),
        })
    }

    /// The colour of a temperature in the reading's unit.
    fn of(&self, temp: f32) -> [u8; 3] {
        let celsius = if self.fahrenheit {
            (temp - 32.0) * 5.0 / 9.0
        } else {
            temp
        };
        heat_colour(celsius, self.cold, self.ink, self.warm)
    }
}

/// The date's ink: its own, or, where the look's `weather.heat.date` is on
/// and the player holds a reading, the heat colour of the temperature now
/// with the date's own ink as the middle of the scale.
fn date_ink(theme: &Theme, weather: Option<&Weather>) -> [u8; 3] {
    let own = theme.date_ink.unwrap_or(theme.ink);
    match weather.and_then(|w| w.now.map(|now| (now, w))) {
        Some((now, w)) if theme.weather_heat_date => {
            Heat::from(theme, w).map_or(own, |heat| Heat { ink: own, ..heat }.of(now))
        }
        _ => own,
    }
}

/// A share of a size, in whole pixels and never under eight: a size of
/// type or of a sky.
fn part(size: u32, share: f32) -> u32 {
    share_of(size, share).max(8)
}

/// A share of a size, in whole pixels: a distance.
fn share_of(size: u32, share: f32) -> u32 {
    (size as f32 * share).round() as u32
}

/// Whether a clock pattern shows twelve hours: it names the hour of
/// twelve or the half of the day.
fn twelve_hour(pattern: &str) -> bool {
    let plain = pattern
        .replace("%-", "%")
        .replace("%_", "%")
        .replace("%0", "%");
    ["%I", "%l", "%p", "%P"].iter().any(|c| plain.contains(c))
}

/// Words set letter by letter with a third of the size between, as a
/// caption is; nothing with no face to set them in.
fn caption(fonts: &Fonts, size: u32, ink: [u8; 3], words: &str) -> Option<Frame> {
    let letters = words
        .chars()
        .map(|c| ui::line(fonts, TextStyle::Bold, size, ink, &c.to_string()))
        .collect::<Option<Vec<Frame>>>()?;
    let track = (size / 3).max(3);
    let width = letters.iter().map(|l| l.width).sum::<u32>()
        + track * letters.len().saturating_sub(1) as u32;
    let height = letters.iter().map(|l| l.height).max()?;
    let mut frame = Frame {
        blend: Default::default(),
        width: width.max(1),
        height,
        rgba: vec![0; (width.max(1) * height * 4) as usize],
    };
    let mut x = 0;
    for letter in &letters {
        ui::blit(&mut frame, letter, x, 0, 255);
        x += (letter.width + track) as i32;
    }
    Some(frame)
}

impl ForecastLine {
    /// The gaps of a line whose skies are `side` high: between a sky and
    /// its figures, and between now and the day.
    fn gaps(side: u32) -> (u32, u32) {
        ((side / 4).max(2), (side * 3 / 4).max(4))
    }

    /// The room today's line takes with skies `side` high, the figure now
    /// `now` wide (or none), the day's figures `day` wide together, and
    /// the numbers and captions `stack` high.
    fn room(side: u32, now: Option<u32>, day: u32, stack: u32) -> (u32, u32) {
        let (near, apart) = Self::gaps(side);
        (
            now.map_or(0, |n| side + near + n + apart) + side + near + day,
            side.max(stack),
        )
    }

    /// The room `count` columns take, each `width` wide, with skies
    /// `side` high and the label and figure rows `label` and `figure`
    /// high: a gap of half a sky between columns, an eighth of a sky
    /// between the rows.
    fn columns_room(count: u32, side: u32, label: u32, figure: u32, width: u32) -> (u32, u32) {
        let gap = (side / 2).max(2);
        let between = (side / 8).max(2);
        (
            count * width + count.saturating_sub(1) * gap,
            label + between + side + between + figure,
        )
    }

    /// The gap between the sky now and the week it leads: a quarter of a
    /// column's sky.
    fn lead_gap(side: u32) -> u32 {
        (side / 4).max(2)
    }

    /// The room the week takes led by today: the sky now, as high as the
    /// columns, before them.
    fn lead_room(columns: (u32, u32), side: u32) -> (u32, u32) {
        (columns.1 + Self::lead_gap(side) + columns.0, columns.1)
    }

    /// The gap between today's line and the week under it: half a column's
    /// sky, as between two columns.
    fn stack_gap(side: u32) -> u32 {
        (side / 2).max(2)
    }

    /// The room today's line and the week's columns take one above the
    /// other, as wide as the wider.
    fn stacked_room(line: (u32, u32), columns: (u32, u32), side: u32) -> (u32, u32) {
        (
            line.0.max(columns.0),
            line.1 + Self::stack_gap(side) + columns.1,
        )
    }

    /// What a span's columns say, from the reading: the next hours every
    /// `step` of them, or the week's days.
    fn entries(weather: &Weather, span: Span, twelve: bool) -> Vec<Entry> {
        match span {
            Span::Today => Vec::new(),
            Span::Hours(step) => weather
                .hours
                .iter()
                .step_by(step.max(1) as usize)
                .take(24 / step.max(1) as usize)
                .map(|h| {
                    let label = if twelve {
                        let hour = h.hour % 12;
                        format!(
                            "{}{}",
                            if hour == 0 { 12 } else { hour },
                            if h.hour < 12 { "am" } else { "pm" }
                        )
                    } else {
                        format!("{:02}", h.hour)
                    };
                    Entry {
                        label,
                        parts: vec![(degrees(h.temp), Some(h.temp))],
                        code: h.code,
                        day: h.day,
                        now: false,
                    }
                })
                .collect(),
            Span::Week => weather
                .days
                .iter()
                .take(7)
                .map(|d| Entry {
                    label: when::day_name(d.weekday, true),
                    parts: vec![
                        (degrees(d.low), Some(d.low)),
                        (" / ".to_string(), None),
                        (degrees(d.high), Some(d.high)),
                    ],
                    code: d.code,
                    day: true,
                    now: false,
                })
                .collect(),
        }
    }

    /// Set the forecast at the size wanted (the skies' height; today's
    /// line's numbers'), or the largest at which it fits in `most`:
    /// today's line, a span's columns, or the week with today where the
    /// look places it; the room it takes, or nothing with no face to set
    /// it in or nothing to say. One size for all that stands, fitted once
    /// for what is said.
    #[allow(clippy::too_many_arguments)]
    fn set(
        &mut self,
        fonts: &Fonts,
        weather: &Weather,
        span: Span,
        today: WeekToday,
        twelve: bool,
        heat: Option<Heat>,
        wanted: u32,
        ink: [u8; 3],
        most: (u32, u32),
    ) -> Option<(u32, u32)> {
        let said = Said::of(weather, span, today, twelve);
        self.shape = said.shape;
        if said.shape != Shape::Line && said.entries.is_empty() {
            return None;
        }
        let size = match &self.fit_for {
            Some((s, w, m, size)) if (s, *w, *m) == (&said, wanted, most) => *size,
            _ => {
                let size = fitted_size(wanted, said.room(fonts, wanted, ink)?, most);
                self.fit_for = Some((said.clone(), wanted, most, size));
                size
            }
        };
        let mut used = Vec::new();
        let room = match said.shape {
            Shape::Line => self.put_line(fonts, weather, heat, size, ink, &mut used)?,
            Shape::Columns | Shape::Lead => {
                self.put_columns(fonts, weather, &said, heat, size, ink, &mut used)?
            }
            Shape::Stacked => {
                let line = self.put_line(fonts, weather, heat, size, ink, &mut used)?;
                let columns =
                    self.put_columns(fonts, weather, &said, heat, size, ink, &mut used)?;
                Self::stacked_room(line, columns, size)
            }
        };
        self.skies.keep_only(&used);
        Some(room)
    }

    /// The numbers of today's line with their captions, as high as they
    /// stack at a size: the numbers `number_h` high, the captions under
    /// them and up into their descent.
    fn line_stack(fonts: &Fonts, size: u32, number_h: u32, ink: [u8; 3]) -> Option<u32> {
        let cap = ui::line(fonts, TextStyle::Bold, part(size, TODAY_CAPTION), ink, "N")?.height;
        Some((number_h + cap).saturating_sub(share_of(size, TODAY_CAPTION_UP)))
    }

    /// The room today's line takes at a size, measured with every digit an
    /// 8 as a line is.
    fn line_measure(
        fonts: &Fonts,
        now: Option<&str>,
        low: &str,
        high: &str,
        size: u32,
        ink: [u8; 3],
    ) -> Option<(u32, u32)> {
        let side = part(size, TODAY_SKY);
        let lo = ui::line(fonts, TextStyle::Bold, size, ink, &widest(low))?;
        let slash = ui::line(fonts, TextStyle::Bold, size, ink, " / ")?;
        let hi = ui::line(fonts, TextStyle::Bold, size, ink, &widest(high))?;
        let now = match now {
            Some(text) => Some(ui::line(fonts, TextStyle::Bold, size, ink, &widest(text))?.width),
            None => None,
        };
        let day = lo.width + slash.width + hi.width;
        Some(Self::room(
            side,
            now,
            day,
            Self::line_stack(fonts, size, lo.height, ink)?,
        ))
    }

    /// A span's columns measured at a size, every digit an 8: the width of
    /// a column, the widest label or figure of them all and never under the
    /// skies' side, and the heights of the label and the figure rows.
    /// `lead` is the temperature now where it stands large in today's
    /// column: the columns are as wide as it at the least.
    fn columns_measure(
        fonts: &Fonts,
        entries: &[Entry],
        lead: Option<&str>,
        size: u32,
        ink: [u8; 3],
    ) -> Option<(u32, u32, u32)> {
        let (mut width, mut label_h, mut figure_h) = (0, 0, 0);
        for entry in entries {
            let l = ui::line(
                fonts,
                TextStyle::Bold,
                part(size, LABEL),
                ink,
                &widest(&entry.label),
            )?;
            let (mut fw, mut fh) = (0, 0);
            for (words, _) in &entry.parts {
                let f = ui::line(
                    fonts,
                    TextStyle::Bold,
                    part(size, FIGURE),
                    ink,
                    &widest(words),
                )?;
                fw += f.width;
                fh = fh.max(f.height);
            }
            width = width.max(l.width).max(fw);
            label_h = label_h.max(l.height);
            figure_h = figure_h.max(fh);
        }
        if let Some(now) = lead {
            let figure = ui::line(
                fonts,
                TextStyle::Bold,
                part(size, LEAD_FIGURE),
                ink,
                &widest(now),
            )?;
            width = width.max(figure.width);
        }
        Some((width.max(size), label_h, figure_h))
    }

    /// Today as a line at a size: a sky and the temperature now with NOW
    /// under it, a sky and the day's low and high with MIN and MAX under
    /// them. The numbers are set at the forecast's size, as the line
    /// always was, so the size reaches as far as it did; the skies and the
    /// captions are their shares of it. The skies it shows go into `used`.
    fn put_line(
        &mut self,
        fonts: &Fonts,
        weather: &Weather,
        heat: Option<Heat>,
        size: u32,
        ink: [u8; 3],
        used: &mut Vec<SkyKey>,
    ) -> Option<(u32, u32)> {
        const ANY: (u32, u32) = (u32::MAX, u32::MAX);
        // Each number in the colour of its degree where the heatmap is on.
        let ink_of = |temp: f32| heat.map_or(ink, |heat| heat.of(temp));
        let (lo_words, hi_words) = (degrees(weather.low), degrees(weather.high));
        let now_words = weather.now.map(degrees);
        let side = part(size, TODAY_SKY);
        let number = size;
        let lo = self
            .lo
            .set(fonts, lo_words, number, ink_of(weather.low), ANY)?;
        let slash = self.slash.set(fonts, " / ".to_string(), number, ink, ANY)?;
        let hi = self
            .hi
            .set(fonts, hi_words, number, ink_of(weather.high), ANY)?;
        let now = match (now_words, weather.now) {
            (Some(text), Some(temp)) => self.now.set(fonts, text, number, ink_of(temp), ANY),
            _ => None,
        };
        self.has_now = now.is_some();
        let cap = part(size, TODAY_CAPTION);
        self.caption_up = share_of(size, TODAY_CAPTION_UP);
        if self.captions.as_ref().map(|(s, i, _)| (*s, *i)) != Some((cap, ink)) {
            self.captions = Some((
                cap,
                ink,
                [
                    caption(fonts, cap, ink, "NOW")?,
                    caption(fonts, cap, ink, "MIN")?,
                    caption(fonts, cap, ink, "MAX")?,
                ],
            ));
        }
        // The skies for now and for the day, hot and heavy by their own reading.
        let now_key = Skies::key(
            sky_of(weather.code),
            weather.day,
            celsius(weather.now.unwrap_or(weather.high), &weather.unit),
            weather.code,
            side,
            self.colour,
            ink,
        );
        let day_key = Skies::key(
            sky_of(weather.today),
            true,
            celsius(weather.high, &weather.unit),
            weather.today,
            side,
            self.colour,
            ink,
        );
        let sources = self.sources.clone();
        self.skies.keep(now_key, sky_of(weather.code), || {
            theme_sky(
                &sources,
                &sky_names(sky_of(weather.code), weather.day, now_key.2, now_key.3),
                side,
            )
        });
        self.skies.keep(day_key, sky_of(weather.today), || {
            theme_sky(
                &sources,
                &sky_names(sky_of(weather.today), true, day_key.2, day_key.3),
                side,
            )
        });
        used.extend([now_key, day_key]);
        self.now_key = Some(now_key);
        self.day_key = Some(day_key);
        let stack = Self::line_stack(fonts, size, lo.1, ink)?;
        self.line_room = Self::room(side, now.map(|n| n.0), lo.0 + slash.0 + hi.0, stack);
        Some(self.line_room)
    }

    /// A span as columns at a size, as wide as the widest of them: the
    /// skies at the size, the figures and the labels their shares of it;
    /// each temperature in the colour of its degree where the heatmap is
    /// on, the week's lows and highs where it is on for the days too, the
    /// weather now wherever it is on. Where today leads the week, today's
    /// column takes the temperature now, large, in the room of its sky,
    /// and the sky now stands before the columns, as high as they are.
    /// The skies it shows go into `used`.
    #[allow(clippy::too_many_arguments)]
    fn put_columns(
        &mut self,
        fonts: &Fonts,
        weather: &Weather,
        said: &Said,
        heat: Option<Heat>,
        size: u32,
        ink: [u8; 3],
        used: &mut Vec<SkyKey>,
    ) -> Option<(u32, u32)> {
        const ANY: (u32, u32) = (u32::MAX, u32::MAX);
        let entries = &said.entries;
        let count = entries.len() as u32;
        let days_heat = heat.filter(|heat| said.span != Span::Week || heat.days);
        let ink_of = |now: bool, temp: Option<f32>| match (if now { heat } else { days_heat }, temp)
        {
            (Some(heat), Some(temp)) => heat.of(temp),
            _ => ink,
        };
        self.columns.resize_with(entries.len(), Column::default);
        let (mut width, mut label_h, mut figure_h) = (0, 0, 0);
        for (column, entry) in self.columns.iter_mut().zip(entries) {
            let l = column
                .label
                .set(fonts, entry.label.clone(), part(size, LABEL), ink, ANY)?;
            column.parts.resize_with(entry.parts.len(), Line::default);
            let (mut fw, mut fh) = (0, 0);
            for (line, (words, temp)) in column.parts.iter_mut().zip(&entry.parts) {
                let f = line.set(
                    fonts,
                    words.clone(),
                    part(size, FIGURE),
                    ink_of(entry.now, *temp),
                    ANY,
                )?;
                fw += f.0;
                fh = fh.max(f.1);
            }
            width = width.max(l.0).max(fw);
            label_h = label_h.max(l.1);
            figure_h = figure_h.max(fh);
        }
        // Where today leads, the temperature now, and no column narrower
        // than it.
        let lead = match (said.shape, said.now.as_ref(), weather.now) {
            (Shape::Lead, Some(text), Some(temp)) => Some((text.clone(), temp)),
            _ => None,
        };
        if let Some((text, temp)) = &lead {
            let figure = self.now.set(
                fonts,
                text.clone(),
                part(size, LEAD_FIGURE),
                ink_of(true, Some(*temp)),
                ANY,
            )?;
            width = width.max(figure.0);
        }
        let width = width.max(size);
        // Each column's sky, hot by its own temperature (an hour's, a day's
        // high) and heavy by its code. Where today leads, its sky is the
        // sky now, before the columns.
        for (index, (column, entry)) in self.columns.iter_mut().zip(entries).enumerate() {
            if lead.is_some() && index == 0 {
                column.sky = None;
                continue;
            }
            let temp = entry
                .parts
                .iter()
                .filter_map(|p| p.1)
                .fold(f32::MIN, f32::max);
            let key = Skies::key(
                sky_of(entry.code),
                entry.day,
                celsius(temp, &weather.unit),
                entry.code,
                size,
                self.colour,
                ink,
            );
            let sources = &self.sources;
            self.skies.keep(key, sky_of(entry.code), || {
                theme_sky(
                    sources,
                    &sky_names(sky_of(entry.code), entry.day, key.2, key.3),
                    size,
                )
            });
            column.sky = Some(key);
            used.push(key);
        }
        self.column_side = size;
        self.column_width = width;
        self.label_height = label_h;
        self.figure_height = figure_h;
        let room = Self::columns_room(count, size, label_h, figure_h, width);
        let Some((_, temp)) = lead else {
            return Some(room);
        };
        let side = room.1;
        let key = Skies::key(
            sky_of(weather.code),
            weather.day,
            celsius(temp, &weather.unit),
            weather.code,
            side,
            self.colour,
            ink,
        );
        let sources = &self.sources;
        self.skies.keep(key, sky_of(weather.code), || {
            theme_sky(
                sources,
                &sky_names(sky_of(weather.code), weather.day, key.2, key.3),
                side,
            )
        });
        self.now_key = Some(key);
        used.push(key);
        Some(Self::lead_room(room, size))
    }

    /// How the skies are drawn from here on: moving or still, thunder
    /// flashing or not, in colour or in the ink.
    fn drama(&mut self, motion: bool, flashes: bool, colour: bool) {
        self.motion = motion;
        self.flashes = flashes;
        self.colour = colour;
    }

    /// Where a theme's own skies are looked for, the most telling folder
    /// first; the skies in hand are let go when the folders change.
    fn sources(&mut self, dirs: &[String]) {
        if self.sources != dirs {
            self.sources = dirs.to_vec();
            self.skies.frames.clear();
        }
    }

    /// The skies on show, by the shape that stands: today's line's two,
    /// the columns', the sky now before the week it leads, or the line's
    /// and the columns' both.
    fn skies_on_show(&self) -> Vec<SkyKey> {
        let line = [self.now_key, self.day_key].into_iter().flatten();
        let columns = self.columns.iter().filter_map(|c| c.sky);
        match self.shape {
            Shape::Line => line.collect(),
            Shape::Columns => columns.collect(),
            Shape::Lead => self.now_key.into_iter().chain(columns).collect(),
            Shape::Stacked => line.chain(columns).collect(),
        }
    }

    /// What the moving skies on show stand at, into a stamp: each sky's
    /// frame at the moment, so a display redraws when a frame changes and
    /// not before; nothing while the skies stand still.
    fn stamp(&self, t_ms: u64, h: &mut impl Hasher) {
        if !self.motion {
            return;
        }
        for key in self.skies_on_show() {
            self.skies.index(key, t_ms, true, self.flashes).hash(h);
        }
    }

    /// The sky a key stands at, at a moment.
    fn sky_at(&self, key: Option<SkyKey>, t_ms: u64) -> Option<&Frame> {
        key.and_then(|k| self.skies.at(k, t_ms, self.motion, self.flashes))
    }

    /// The forecast in the middle of a width, at an opacity, its skies at
    /// the frame a moment falls on.
    fn place(&self, frame: &mut Frame, x: i32, y: i32, width: u32, opacity: f32, t_ms: u64) {
        match self.shape {
            Shape::Line => self.place_line(frame, x, y, width, opacity, t_ms),
            Shape::Columns => self.place_columns(frame, x, y, width, opacity, t_ms),
            Shape::Lead => self.place_lead(frame, x, y, width, opacity, t_ms),
            Shape::Stacked => {
                self.place_line(frame, x, y, width, opacity, t_ms);
                let down = self.line_room.1 + Self::stack_gap(self.column_side);
                self.place_columns(frame, x, y + down as i32, width, opacity, t_ms);
            }
        }
    }

    fn place_line(&self, frame: &mut Frame, x: i32, y: i32, width: u32, opacity: f32, t_ms: u64) {
        let (Some(day_sky), Some((_, _, captions))) =
            (self.sky_at(self.day_key, t_ms), self.captions.as_ref())
        else {
            return;
        };
        let side = day_sky.width;
        let (near, apart) = Self::gaps(side);
        let now = self.has_now.then_some(self.now.room.0);
        let day = self.lo.room.0 + self.slash.room.0 + self.hi.room.0;
        let number_h = self.lo.room.1;
        let stack = (number_h + captions[0].height).saturating_sub(self.caption_up);
        let (total, row_h) = Self::room(side, now, day, stack);
        let mut at = x + (width as i32 - total as i32) / 2;
        let sky_y = y + (row_h as i32 - side as i32) / 2;
        let num_y = y + (row_h as i32 - stack as i32) / 2;
        let cap_y = num_y + number_h as i32 - self.caption_up as i32;
        let alpha = share(opacity, 255);
        let under = |frame: &mut Frame, caption: &Frame, left: i32, over: u32| {
            ui::blit(
                frame,
                caption,
                left + (over as i32 - caption.width as i32) / 2,
                cap_y,
                alpha,
            );
        };
        if let (Some(room), Some(sky)) = (now, self.sky_at(self.now_key, t_ms)) {
            ui::blit(frame, sky, at, sky_y, alpha);
            at += (side + near) as i32;
            self.now.place(frame, at, num_y, room, opacity);
            under(frame, &captions[0], at, room);
            at += (room + apart) as i32;
        }
        ui::blit(frame, day_sky, at, sky_y, alpha);
        at += (side + near) as i32;
        self.lo.place(frame, at, num_y, self.lo.room.0, opacity);
        under(frame, &captions[1], at, self.lo.room.0);
        at += self.lo.room.0 as i32;
        self.slash
            .place(frame, at, num_y, self.slash.room.0, opacity);
        at += self.slash.room.0 as i32;
        self.hi.place(frame, at, num_y, self.hi.room.0, opacity);
        under(frame, &captions[2], at, self.hi.room.0);
    }

    /// The room the columns take as they stand.
    fn columns_stand(&self) -> (u32, u32) {
        Self::columns_room(
            self.columns.len() as u32,
            self.column_side,
            self.label_height,
            self.figure_height,
            self.column_width,
        )
    }

    fn place_columns(
        &self,
        frame: &mut Frame,
        x: i32,
        y: i32,
        width: u32,
        opacity: f32,
        t_ms: u64,
    ) {
        let total = self.columns_stand().0;
        self.place_columns_at(
            frame,
            x + (width as i32 - total as i32) / 2,
            y,
            opacity,
            t_ms,
        );
    }

    /// The week led by today: the sky now before the columns, as high as
    /// they are, then the columns.
    fn place_lead(&self, frame: &mut Frame, x: i32, y: i32, width: u32, opacity: f32, t_ms: u64) {
        let side = self.column_side;
        let columns = self.columns_stand();
        let total = Self::lead_room(columns, side).0;
        let at = x + (width as i32 - total as i32) / 2;
        if let Some(sky) = self.sky_at(self.now_key, t_ms) {
            ui::blit(
                frame,
                sky,
                at + (columns.1 as i32 - sky.width as i32) / 2,
                y + (columns.1 as i32 - sky.height as i32) / 2,
                share(opacity, 255),
            );
        }
        self.place_columns_at(
            frame,
            at + (columns.1 + Self::lead_gap(side)) as i32,
            y,
            opacity,
            t_ms,
        );
    }

    /// The columns side by side from a place on. A column without a sky is
    /// today's where today leads the week: the temperature now stands in
    /// the middle of the room its sky would take.
    fn place_columns_at(&self, frame: &mut Frame, x: i32, y: i32, opacity: f32, t_ms: u64) {
        let side = self.column_side;
        let (label_h, column_width) = (self.label_height, self.column_width);
        let gap = (side / 2).max(2);
        let between = (side / 8).max(2);
        let mut at = x;
        let alpha = share(opacity, 255);
        for (index, column) in self.columns.iter().enumerate() {
            column.label.place(frame, at, y, column_width, opacity);
            let sky_y = y + (label_h + between) as i32;
            if let Some(sky) = self.sky_at(column.sky, t_ms) {
                ui::blit(
                    frame,
                    sky,
                    at + (column_width as i32 - sky.width as i32) / 2,
                    sky_y,
                    alpha,
                );
            } else if index == 0 && self.shape == Shape::Lead {
                self.now.place(
                    frame,
                    at,
                    sky_y + (side as i32 - self.now.room.1 as i32) / 2,
                    column_width,
                    opacity,
                );
            }
            // The figure's parts side by side, the whole in the middle of the column.
            let figure_w: u32 = column.parts.iter().map(|p| p.room.0).sum();
            let mut px = at + (column_width as i32 - figure_w as i32) / 2;
            let fy = y + (label_h + between + side + between) as i32;
            for line in &column.parts {
                line.place(frame, px, fy, line.room.0, opacity);
                px += line.room.0 as i32;
            }
            at += (column_width + gap) as i32;
        }
    }
}

/// A text with every digit an 8, the widest shape words of its kind take.
fn widest(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_ascii_digit() { '8' } else { c })
        .collect()
}

/// The clock and the date of the idle screen, and the forecast with them.
#[derive(Default)]
struct ClockFace {
    clock: Line,
    date: Line,
    forecast: ForecastLine,
    /// The clock where it is drawn and not set in type.
    drawn: clock::Drawn,
}

/// What a glass is drawn with: the look, the hairline, and the frost.
struct Glass<'a> {
    look: Look,
    hairline: f32,
    frost: Option<&'a mut Frost>,
}

impl Glass<'_> {
    /// A glass behind words, with room about them, in the look's tint or a
    /// colour of its own; none at no opacity.
    fn behind(
        &mut self,
        frame: &mut Frame,
        rect: (i32, i32, u32, u32),
        pad: (u32, u32),
        opacity: f32,
        own: Option<[u8; 3]>,
    ) {
        if opacity <= 0.0 {
            return;
        }
        let (x, y, w, h) = (
            rect.0 - pad.0 as i32,
            rect.1 - pad.1 as i32,
            rect.2 + 2 * pad.0,
            rect.3 + 2 * pad.1,
        );
        if let Some(frost) = self.frost.as_deref_mut() {
            frost.apply(frame, x, y, w, h, 255);
        }
        let t = own.unwrap_or(self.look.tint);
        ui::fill(frame, x, y, w, h, [t[0], t[1], t[2], share(opacity, 255)]);
        ui::fill(
            frame,
            x,
            y,
            w,
            1,
            [255, 255, 255, share(self.hairline, 255)],
        );
    }
}

/// Where the idle screen's words go: a date at the top of the screen in
/// a rectangle of its own; and in the middle of what the top date and the
/// bar leave, one rectangle for the clock and a date above or below it,
/// with the height each of the two starts at. A date placed with a clock
/// that is not shown takes the middle alone.
#[derive(Debug, PartialEq, Default)]
struct IdleLayout {
    top: Option<(i32, i32, u32, u32)>,
    middle: Option<(i32, i32, u32, u32)>,
    clock_y: Option<i32>,
    date_y: Option<i32>,
}

/// The measures the idle screen is laid out with, in pixels: the screen's
/// margin, the gap between a clock and a date, and the room a glass keeps
/// about its words.
#[derive(Clone, Copy)]
struct IdleMeasure {
    margin: u32,
    gap: u32,
    pad: (u32, u32),
}

impl IdleMeasure {
    /// What a date at the top takes of the picture's height, its glass
    /// and the margin under it included.
    fn top_takes(&self, date_height: u32) -> u32 {
        self.margin + date_height + 2 * self.pad.1 + self.margin
    }
}

fn idle_layout(
    picture: (u32, u32),
    below: u32,
    m: IdleMeasure,
    clock: Option<(u32, u32)>,
    date: Option<(u32, u32)>,
    place: DatePlace,
) -> IdleLayout {
    let mut layout = IdleLayout::default();
    let mut with_clock = date;
    let mut from = 0;
    if let (Some((w, h)), DatePlace::Top) = (date, place) {
        layout.top = Some((
            (picture.0 as i32 - w as i32) / 2,
            (m.margin + m.pad.1) as i32,
            w,
            h,
        ));
        with_clock = None;
        from = m.top_takes(h);
    }
    let gap = if clock.is_some() && with_clock.is_some() {
        m.gap
    } else {
        0
    };
    let width = clock.map_or(0, |c| c.0).max(with_clock.map_or(0, |d| d.0));
    let height = clock.map_or(0, |c| c.1) + gap + with_clock.map_or(0, |d| d.1);
    if width == 0 {
        return layout;
    }
    // In the middle of what is left, also where it is more than fits: words
    // larger than the picture run over its edges by as much on either side.
    let x = (picture.0 as i32 - width as i32) / 2;
    let space = picture.1 as i32 - below as i32 - from as i32;
    let y = from as i32 + (space - height as i32) / 2;
    layout.middle = Some((x, y, width, height));
    let date_first = place == DatePlace::Above;
    let mut at = y;
    if let (Some((_, h)), true) = (with_clock, date_first) {
        layout.date_y = Some(at);
        at += (h + gap) as i32;
    }
    if let Some((_, h)) = clock {
        layout.clock_y = Some(at);
        at += (h + gap) as i32;
    }
    if let (Some(_), false) = (with_clock, date_first) {
        layout.date_y = Some(at);
    }
    layout
}

/// Today's forecast set for a page, as the face sets it on the screen: the
/// look's keys for the size and the ink, the player's reading, `size`
/// pixels high, at a moment, the look's own skies from the folders face
/// themes are kept in (parted by a colon); nothing where the look hides it
/// or the fonts have no bold face.
pub fn forecast_preview(
    fonts: &Fonts,
    keys: &BTreeMap<String, String>,
    weather: &Weather,
    size: u32,
    _wall: &Wall,
    t_ms: u64,
    faces: &str,
) -> Option<Frame> {
    const ANY: (u32, u32) = (u32::MAX, u32::MAX);
    let theme = Theme::resolve(None, keys);
    if !theme.weather_show {
        return None;
    }
    let ink = theme.weather_ink.unwrap_or(theme.ink);
    let mut line = ForecastLine::default();
    // The look's own skies, where the page keeps the look under the first
    // of the faces folders it names: the folder by the look's name, whether
    // or not its face.txt is in, since a page may put the skies alone. The
    // built-in look has none.
    let look_dir = keys
        .get("theme")
        .map(|name| name.trim())
        .filter(|name| !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\']))
        .and_then(|name| {
            faces
                .split(':')
                .find(|folder| !folder.is_empty())
                .map(|folder| Path::new(folder).join(name).to_string_lossy().into_owned())
        })
        .unwrap_or_default();
    line.sources(&[String::new(), look_dir]);
    line.drama(
        theme.weather_motion,
        theme.weather_thunder,
        theme.weather_colour,
    );
    let twelve = twelve_hour(&theme.clock_format);
    let heat = Heat::from(&theme, weather);
    let (width, height) = line.set(
        fonts,
        weather,
        theme.weather_span,
        theme.weather_week_today,
        twelve,
        heat,
        size,
        ink,
        ANY,
    )?;
    let mut frame = Frame {
        blend: Default::default(),
        width,
        height,
        rgba: vec![0; (width * height * 4) as usize],
    };
    line.place(&mut frame, 0, 0, width, 1.0, t_ms);
    Some(frame)
}

/// One of the idle screen's elements, in the order they stand in when
/// they share cells.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Piece {
    Clock,
    Date,
    Forecast,
}

/// The idle screen's grid: three rows by three columns in equal thirds
/// over the picture above the bar. The lines between the cells and the
/// edges, in pixels.
#[derive(Debug, PartialEq)]
struct Grid {
    xs: [i32; 4],
    ys: [i32; 4],
}

impl Grid {
    fn new(picture: (u32, u32), below: u32) -> Self {
        let lines = |whole: u32| {
            let at = |share: f32| (whole as f32 * share).round() as i32;
            [0, at(1.0 / 3.0), at(2.0 / 3.0), whole as i32]
        };
        Self {
            xs: lines(picture.0),
            ys: lines(picture.1.saturating_sub(below)),
        }
    }

    /// The rectangle a block of cells covers.
    fn area(&self, on: Cells) -> (i32, i32, u32, u32) {
        let (x, y) = (self.xs[on.columns.0 as usize], self.ys[on.rows.0 as usize]);
        let (right, foot) = (
            self.xs[on.columns.1 as usize + 1],
            self.ys[on.rows.1 as usize + 1],
        );
        (x, y, (right - x).max(0) as u32, (foot - y).max(0) as u32)
    }
}

/// Where words `size` large stand in an area by their alignment: `keep`
/// from the side they are aligned to, or in the middle. Words larger than
/// the area run over it, by as much on either side when in the middle.
fn aligned(
    area: (i32, i32, u32, u32),
    size: (u32, u32),
    align: Align,
    keep: (u32, u32),
) -> (i32, i32) {
    let (x, y, w, h) = (area.0, area.1, area.2 as i32, area.3 as i32);
    let (sw, sh, kx, ky) = (size.0 as i32, size.1 as i32, keep.0 as i32, keep.1 as i32);
    // Words that fit stand `keep` from the side they are aligned to. Words
    // larger than the area would then hang off the far side, and "top"
    // would move them down: so they stand `keep` from the far side instead
    // and run over the side they are aligned to, "top" always up and
    // "left" always left.
    let across = match align.across {
        Across::Left => (x + kx).min(x + w - kx - sw),
        Across::Centre => x + (w - sw) / 2,
        Across::Right => (x + w - kx - sw).max(x + kx),
    };
    let down = match align.down {
        Down::Top => (y + ky).min(y + h - ky - sh),
        Down::Middle => y + (h - sh) / 2,
        Down::Bottom => (y + h - ky - sh).max(y + ky),
    };
    (across, down)
}

impl ClockFace {
    /// Draw what the theme shows of the clock and the date, above a bar
    /// `below` high; whether anything was drawn. A clock the look places on
    /// the grid stands in its cells; the date stands as before, and where
    /// it was placed with the clock it has the middle to itself.
    fn draw(
        &mut self,
        frame: &mut Frame,
        view: &View,
        theme: &Theme,
        glass: &mut Glass,
        below: u32,
        wall: &Wall,
        shift: (i32, i32),
    ) -> bool {
        let unit = view.height as f32 / 720.0 * view.scale.max(0.5);
        let px = |units: f32| (unit * units).round() as u32;
        let m = IdleMeasure {
            margin: px(20.0),
            gap: px(8.0),
            pad: (px(28.0), px(12.0)),
        };
        let pad = m.pad;
        let least = (px(LEAST_PAD.0), px(LEAST_PAD.1));
        // A size the user set is the user's: the line is set at it, and what
        // does not fit on the picture runs over its edges. A size the look
        // comes with is fitted: the date no wider than the picture leaves
        // beside its glass and the margins, the clock in the whole width
        // and in what the date and the bar leave of the height, the margin
        // and the glass's room giving way to it down to the least a glass
        // keeps. The date is set first.
        const ANY: (u32, u32) = (u32::MAX, u32::MAX);
        let own = |key: &str| view.settings.contains_key(key);
        let widest = view.width.saturating_sub(2 * (m.margin + pad.0));
        let date = if theme.date_show && theme.date_cells.is_none() {
            let size = px(theme.measure_date).max(13);
            self.date.set(
                view.fonts,
                format_time(&theme.date_format, wall),
                size,
                date_ink(theme, view.input.weather.as_ref()),
                if own("measure.date") {
                    ANY
                } else {
                    (widest, view.height / 4)
                },
            )
        } else {
            None
        };
        let clock = if theme.clock_show && theme.clock_cells.is_none() {
            let taken = match (date, theme.date_place) {
                (Some((_, h)), DatePlace::Top) => m.top_takes(h),
                (Some((_, h)), _) => h + m.gap,
                (None, _) => 0,
            };
            let tallest = view
                .height
                .saturating_sub(below)
                .saturating_sub(taken)
                .saturating_sub(2 * least.1);
            let size = px(theme.measure_clock).max(24);
            let most = if own("measure.clock") {
                ANY
            } else {
                (view.width.saturating_sub(2 * least.0), tallest)
            };
            self.set_clock(view, theme, glass.look.accent, wall, size, most)
        } else {
            None
        };
        let laid = idle_layout(
            (view.width, view.height),
            below,
            m,
            clock,
            date,
            theme.date_place,
        );
        // The burn-in guard's shift moves the words and their glass as one.
        let layout = IdleLayout {
            top: laid
                .top
                .map(|(x, y, w, h)| (x + shift.0, y + shift.1, w, h)),
            middle: laid
                .middle
                .map(|(x, y, w, h)| (x + shift.0, y + shift.1, w, h)),
            clock_y: laid.clock_y.map(|y| y + shift.1),
            date_y: laid.date_y.map(|y| y + shift.1),
        };
        if let Some((x, y, w, h)) = layout.top {
            let about = (pad_about(view.width, w, pad.0, least.0), pad.1);
            glass.behind(
                frame,
                (x, y, w, h),
                about,
                theme.date_glass,
                theme.date_tint,
            );
            self.date.place(frame, x, y, w, theme.date_opacity);
        }
        if let Some((x, y, w, h)) = layout.middle {
            // The glass keeps the room designed where there is that much
            // beside the words, and what there is where they take more.
            let from = match (date, theme.date_place) {
                (Some((_, dh)), DatePlace::Top) => m.top_takes(dh),
                _ => 0,
            };
            let space = view.height.saturating_sub(below).saturating_sub(from);
            let about = (
                pad_about(view.width, w, pad.0, least.0),
                pad_about(space, h, pad.1, least.1),
            );
            glass.behind(
                frame,
                (x, y, w, h),
                about,
                theme.clock_glass,
                theme.clock_tint,
            );
            if let Some(at) = layout.clock_y {
                self.put_clock(frame, x, at, w, theme);
            }
            if let Some(at) = layout.date_y {
                self.date.place(frame, x, at, w, theme.date_opacity);
            }
        }
        let mut drawn = clock.is_some() || date.is_some();
        // On the grid: the clock and the date in the cells each occupies,
        // where each is aligned inside them; the two on the same cells with
        // the same alignment stand one under the other on one glass, the
        // clock first. A size that came with the look is fitted to the
        // cells less the margin and the least a glass keeps; a size the
        // user set is the user's, and runs over the cells and the screen's
        // edges where it is larger, as it does off the grid. The date is
        // set first, the clock in what it leaves of the cells' height.
        let grid = Grid::new((view.width, view.height), below);
        let mut blocks: Vec<(Cells, Align, f32, Vec<Piece>)> = Vec::new();
        let mut on_grid = |piece: Piece, on: Cells, align: Align, margin: f32| match blocks
            .iter_mut()
            .find(|b| b.0 == on && b.1 == align)
        {
            Some(block) => block.3.push(piece),
            None => blocks.push((on, align, margin, vec![piece])),
        };
        if let (true, Some(on)) = (theme.clock_show, theme.clock_cells) {
            on_grid(Piece::Clock, on, theme.clock_align, theme.clock_margin);
        }
        if let (true, Some(on)) = (theme.date_show, theme.date_cells) {
            on_grid(Piece::Date, on, theme.date_align, theme.date_margin);
        }
        // The forecast: on the grid and only, where the player holds one.
        let weather = view.input.weather.as_ref();
        if let (true, Some(on), Some(_)) = (theme.weather_show, theme.weather_cells, weather) {
            on_grid(
                Piece::Forecast,
                on,
                theme.weather_align,
                theme.weather_margin,
            );
        }
        for (on, align, margin, pieces) in blocks {
            let area = grid.area(on);
            let margin = px(margin);
            let room = (
                area.2.saturating_sub(2 * (margin + least.0)),
                area.3.saturating_sub(2 * (margin + least.1)),
            );
            let mut set: Vec<(Piece, (u32, u32))> = Vec::new();
            if pieces.contains(&Piece::Date) {
                let most = if own("measure.date") { ANY } else { room };
                let size = px(theme.measure_date).max(13);
                if let Some(sized) = self.set_date(view, theme, wall, size, most) {
                    set.push((Piece::Date, sized));
                }
            }
            // The forecast after the date, in what it leaves, in its own
            // size, ink and opacity.
            if let (true, Some(weather)) = (pieces.contains(&Piece::Forecast), weather) {
                let taken = set.iter().map(|(_, sized)| sized.1 + m.gap).sum::<u32>();
                let most = if own("measure.weather") {
                    ANY
                } else {
                    (room.0, room.1.saturating_sub(taken))
                };
                let size = px(theme.measure_weather).max(13);
                let ink = theme.weather_ink.unwrap_or(theme.ink);
                let twelve = twelve_hour(&theme.clock_format);
                let heat = Heat::from(theme, weather);
                self.forecast.drama(
                    theme.weather_motion,
                    theme.weather_thunder,
                    theme.weather_colour,
                );
                if let Some(sized) = self.forecast.set(
                    view.fonts,
                    weather,
                    theme.weather_span,
                    theme.weather_week_today,
                    twelve,
                    heat,
                    size,
                    ink,
                    most,
                ) {
                    set.push((Piece::Forecast, sized));
                }
            }
            if pieces.contains(&Piece::Clock) {
                let taken = set.iter().map(|(_, sized)| sized.1 + m.gap).sum::<u32>();
                let most = if own("measure.clock") {
                    ANY
                } else {
                    (room.0, room.1.saturating_sub(taken))
                };
                let size = px(theme.measure_clock).max(24);
                if let Some(sized) =
                    self.set_clock(view, theme, glass.look.accent, wall, size, most)
                {
                    set.insert(0, (Piece::Clock, sized));
                }
            }
            let Some(first) = set.first().map(|(piece, _)| *piece) else {
                continue;
            };
            let width = set.iter().map(|(_, sized)| sized.0).max().unwrap_or(0);
            let height =
                set.iter().map(|(_, sized)| sized.1).sum::<u32>() + m.gap * (set.len() as u32 - 1);
            let about = (
                pad_about(area.2.saturating_sub(2 * margin), width, pad.0, least.0),
                pad_about(area.3.saturating_sub(2 * margin), height, pad.1, least.1),
            );
            let (x, y) = aligned(
                area,
                (width, height),
                align,
                (margin + about.0, margin + about.1),
            );
            // The burn-in guard's shift, the block and its glass as one.
            let (x, y) = (x + shift.0, y + shift.1);
            let (strength, tint) = match first {
                Piece::Clock => (theme.clock_glass, theme.clock_tint),
                Piece::Date => (theme.date_glass, theme.date_tint),
                Piece::Forecast => (theme.weather_glass, theme.weather_tint),
            };
            glass.behind(frame, (x, y, width, height), about, strength, tint);
            let mut at = y;
            for (piece, sized) in &set {
                // Each to the side the block is aligned to.
                let across = match align.across {
                    Across::Left => x,
                    Across::Centre => x + (width as i32 - sized.0 as i32) / 2,
                    Across::Right => x + width as i32 - sized.0 as i32,
                };
                match piece {
                    Piece::Clock => self.put_clock(frame, across, at, sized.0, theme),
                    Piece::Date => self
                        .date
                        .place(frame, across, at, sized.0, theme.date_opacity),
                    Piece::Forecast => self.forecast.place(
                        frame,
                        across,
                        at,
                        sized.0,
                        theme.weather_opacity,
                        view.now_ms,
                    ),
                }
                at += (sized.1 + m.gap) as i32;
            }
            drawn = true;
        }
        drawn
    }

    /// Set the clock, in type or drawn, at a size or the largest that fits
    /// `most`; the room it takes.
    fn set_clock(
        &mut self,
        view: &View,
        theme: &Theme,
        accent: [u8; 3],
        wall: &Wall,
        size: u32,
        most: (u32, u32),
    ) -> Option<(u32, u32)> {
        let text = format_time(&theme.clock_format, wall);
        if theme.clock_face == clock::ClockKind::Type {
            return self.clock.set(
                view.fonts,
                text,
                size,
                theme.clock_ink.unwrap_or(theme.ink),
                most,
            );
        }
        // A drawn face: fitted by the room it takes at the size wanted,
        // every digit an 8 so the room stands still.
        let widest: String = text
            .chars()
            .map(|c| if c.is_ascii_digit() { '8' } else { c })
            .collect();
        let size = fitted_size(size, clock::room(theme.clock_face, &widest, size), most);
        self.drawn.set(
            &clock::Asked {
                kind: theme.clock_face,
                dial: theme.clock_dial,
                paints: theme.paints(accent),
                text: &text,
                wall,
                seconds: when::shows_seconds(&theme.clock_format),
                now_ms: view.now_ms,
            },
            size,
        )
    }

    /// Set the date at a size, or the largest that fits `most`; the room it takes.
    fn set_date(
        &mut self,
        view: &View,
        theme: &Theme,
        wall: &Wall,
        size: u32,
        most: (u32, u32),
    ) -> Option<(u32, u32)> {
        self.date.set(
            view.fonts,
            format_time(&theme.date_format, wall),
            size,
            date_ink(theme, view.input.weather.as_ref()),
            most,
        )
    }

    /// The clock as it was set, in the middle of a width.
    fn put_clock(&self, frame: &mut Frame, x: i32, y: i32, width: u32, theme: &Theme) {
        if theme.clock_face == clock::ClockKind::Type {
            self.clock.place(frame, x, y, width, theme.clock_opacity);
        } else if let Some(drawn) = self.drawn.frame() {
            ui::blit(
                frame,
                drawn,
                x + (width as i32 - drawn.width as i32) / 2,
                y,
                share(theme.clock_opacity, 255),
            );
        }
    }
}

impl Face {
    /// What a frame begins with: the player's word settled, the bar's
    /// presence moved on, a resting finger turned into a mute. Answers with
    /// what there is to draw: how much of the bar shows, and whether the
    /// clock stands. Asked twice for one frame it changes nothing the
    /// second time.
    fn advance(&mut self, view: &View) -> (u8, bool, bool, bool) {
        let meta = &view.input.metadata;
        let now = view.now_ms;
        // A change of track is not the player standing still: the bar does
        // not come up for it, and the clock does not show.
        let playing = self.playing.settle(now, meta);
        let idle_leaves = self.tokens(view).theme.buttons_idle_leaves;
        // The host has no link to its player: nothing that commands the
        // player is offered. Its pages shut at once, a press under way is
        // let go, and the bar goes; the mark says why.
        if view.input.away {
            self.let_go();
        }
        self.presence.link(view.input.away, now);
        // A page that stands open keeps the bar, drawn again or not: over
        // a picture that stands still the face is not drawn again, and the
        // bar would leave from under a page that then stood open unseen
        // and took every touch.
        if self.queue.open
            || self.browse.open
            || self.themes.open
            || self.power.open
            || self.play_here.open
        {
            self.presence.kept(now);
        }
        self.presence.tick(now, playing, idle_leaves);
        // The Power page: how the look asks and what the player offers,
        // and a hold that ran out is the action, once.
        if self.power.open {
            let ask = self.tokens(view).theme.power_ask;
            self.power.set(ask, view.input.standby);
            if let Some(kind) = self.power.tick(now) {
                self.pending
                    .push(Command::with("power", serde_json::json!(kind.word())));
                self.power.close();
            }
        }
        // Play here: what the host says it does with the sound, for the tile
        // and the slider; the page shuts where the player stops serving it.
        self.play_here
            .set(view.input.play_here.on, view.input.play_here.gain);
        if self.play_here.open && (!play_here_shown(view) || self.play_here.tick(now)) {
            self.play_here.close();
        }
        // A finger resting on volume down: mute, once, and no step on its lift.
        if self.pressed == Some(Button::VolumeDown)
            && !self.held
            && now.saturating_sub(self.down_at) >= HOLD_MS
        {
            self.held = true;
            self.pending.push(mute_command(meta.mute));
            self.presence.kept(now);
        }
        let alpha = self.presence.alpha(now);
        if alpha == 0 {
            // The bar is away, and the sheet with it.
            self.sheet_open = false;
        }
        // What the look says of the idle screen, taken before anything else
        // of the face is touched.
        let (clock_show, date_show, off_min, fade_ms, name, dim, waits) = {
            let theme = &self.tokens(view).theme;
            (
                theme.clock_show,
                // A forecast in hand stands where a date does, with one or alone.
                theme.date_show || (theme.weather_show && view.input.weather.is_some()),
                theme.idle_off_min,
                theme.idle_fade_ms,
                theme.idle_picture.clone(),
                theme.idle_dim,
                theme.idle_wait_persist,
            )
        };
        self.fade_ms = fade_ms;
        // By the look's word, the player is not standing still while the
        // plugin keeps the display after a pause or a stop: the theme stays,
        // with its countdown, until that period ends.
        let held = waits && !meta.persist_mode.is_empty() && meta.persist_left > 0;
        let idle = view.ours && !playing && !held;
        let off_ms = u64::from(off_min) * 60_000;
        // The screen goes black after the minutes the look names with
        // nothing playing and no touch; music coming wakes it.
        // The player's own off: nothing is drawn while it holds, and the
        // panel coming back counts as a touch, so the idle minutes run
        // from then and the black does not come back at once.
        if view.screen_off {
            self.panel_off = true;
        } else if std::mem::take(&mut self.panel_off) {
            self.touched_at = Some(now);
            self.idle_since = None;
            self.dark = false;
            self.dark_since = None;
            self.wake_since = None;
        }
        let was_dark = self.dark;
        if idle {
            let since = *self.idle_since.get_or_insert(now);
            let last = since.max(self.touched_at.unwrap_or(0));
            self.dark = off_ms > 0 && now.saturating_sub(last) >= off_ms;
        } else {
            self.idle_since = None;
            self.dark = false;
        }
        // Going black begins now; coming back begins the moment it stops.
        if self.dark && !was_dark {
            self.dark_since = Some(now);
            self.wake_since = None;
        } else if !self.dark && was_dark {
            self.wake_since = Some(now);
            self.dark_since = None;
        }
        // Black that has come whole: nothing under it is drawn. While it
        // fades, in or out, what is under it is.
        let dark = self.black(now) == 255;
        // The panel's power follows the black: off once it has come whole,
        // on when it begins to go. Said once per change.
        if dark != self.dark_whole {
            self.dark_whole = dark;
            self.screen_wish = Some(!dark);
        }
        let clock = idle && !dark && (clock_show || date_show);
        // The picture for when nothing plays, where one is chosen and read:
        // in a browser the page brings it (none until it is in), on a
        // machine it is read from the folder the launcher names.
        // While the pictures show in turn the player's line names the one to
        // show; the look's own choice stands otherwise.
        let line = view
            .input
            .picture
            .as_ref()
            .filter(|p| !p.name.trim().is_empty());
        let name = line.map(|p| p.name.trim().to_string()).unwrap_or(name);
        let file = if idle && !dark && !name.is_empty() {
            host_picture_from(&name, line.map(|p| p.url.as_str()).unwrap_or(""))
                .map(PathBuf::from)
                .or_else(|| {
                    let folder = match self.backgrounds.as_deref() {
                        Some(folder) => Some(folder.to_string()),
                        None => std::env::var("GLASS_BACKGROUNDS").ok(),
                    };
                    folder.and_then(|folder| idle_file(&folder, &name))
                })
        } else {
            None
        };
        let picture = self
            .idle
            .follow(file, view.width, view.height, dim, line, now);
        (alpha, clock, picture, dark)
    }

    /// Everything that commands the player let go of: the sheet and every
    /// page shut, no press under way. For a host that has no link to its
    /// player.
    fn let_go(&mut self) {
        self.queue.close();
        self.browse.close();
        self.themes.close();
        self.power.close();
        self.play_here.close();
        self.sheet_open = false;
        self.pressed = None;
        self.pressed_tile = None;
        self.held = false;
        self.shutting = false;
    }

    /// How black the screen is at `now`, 0 to 255: going black over the
    /// fade from the moment it began, back over the fade from the moment it
    /// stopped, and 0 or 255 outside those.
    fn black(&self, now: u64) -> u8 {
        let fade = u64::from(self.fade_ms);
        let share = |since: u64| {
            (now.saturating_sub(since) * 255)
                .checked_div(fade)
                .map_or(255, |s| s.min(255) as u8)
        };
        if self.dark {
            self.dark_since.map_or(255, share)
        } else {
            self.wake_since.map_or(0, |since| 255 - share(since))
        }
    }

    /// The tokens for a view: read on the first frame, and again when the
    /// view names another theme or other settings, as happens under a face
    /// that goes on while a page or a remote takes the player's new
    /// configuration. What was made with the tokens before is then made
    /// again: the track's look is read anew, the look in use standing until
    /// it is in, and nothing counts as drawn.
    fn tokens(&mut self, view: &View) -> &Tokens {
        if !self.tokens.as_ref().is_some_and(|t| t.stand_for(view)) {
            self.tokens = Some(tokens_for(view, self.faces.as_deref()));
            self.track.cover = None;
            self.track.pending = None;
            self.accents = None;
            self.clock = ClockFace::default();
            self.drawn = None;
        }
        self.tokens.as_ref().expect("the tokens were read above")
    }
}

impl Face {
    /// Everything a drawing depends on, as one number: two frames with the
    /// same stamp are drawn alike on the same picture. How much of the bar
    /// shows, what is pressed, the sheet, what each button and tile wears,
    /// the look of the track, the picture's size, and what the clock and
    /// the date say.
    fn stamp(&self, view: &View, alpha: u8, time: Option<&Wall>) -> u64 {
        let meta = &view.input.metadata;
        let mut h = DefaultHasher::new();
        (alpha, view.width, view.height, view.scale.to_bits()).hash(&mut h);
        (self.track.look.tint, self.track.look.accent).hash(&mut h);
        self.dark.hash(&mut h);
        // The mark of a player that is away, and where the guard has it.
        view.input.away.hash(&mut h);
        if let (true, Some(tokens)) = (view.input.away, self.tokens.as_ref()) {
            away_mark_rect(view, &tokens.theme).hash(&mut h);
        }
        // The picture for when nothing plays, where it is in hand.
        self.idle
            .frame
            .as_ref()
            .and(self.idle.key.as_ref())
            .hash(&mut h);
        // A change from the picture before, or a drift, moves every frame.
        self.idle.change().hash(&mut h);
        self.idle.offset(view.width, view.height).hash(&mut h);
        if alpha > 0 {
            self.pressed.map(|b| b as u8).hash(&mut h);
            self.pressed_tile.map(|t| t as u8).hash(&mut h);
            self.sheet_open.hash(&mut h);
            self.queue.stamp(view.input, &mut h);
            self.browse.stamp(view.input, &mut h);
            self.power.stamp(view.now_ms, &mut h);
            self.play_here.stamp(&mut h);
            play_here_shown(view).hash(&mut h);
            player_page_shown(view).hash(&mut h);
            self.themes.stamp(view.input, &mut h);
            for button in BUTTONS {
                (button_icon(button, meta) as u8).hash(&mut h);
            }
            for tile in TILES {
                (
                    tile_icon(tile, meta) as u8,
                    tile_lit(tile, meta, view.input.play_here.on),
                )
                    .hash(&mut h);
            }
            // The arrows' words follow what the look has them step.
            self.tokens
                .as_ref()
                .map(|t| t.theme.sheet_arrows)
                .hash(&mut h);
        }
        if let (Some(tm), Some(tokens)) = (time, self.tokens.as_ref()) {
            let theme = &tokens.theme;
            // The burn-in guard's shift: a new one is another picture.
            guard_shift(
                theme.idle_guard,
                theme.idle_guard_px,
                theme.idle_guard_every,
                view.now_ms,
            )
            .hash(&mut h);
            if theme.clock_show {
                format_time(&theme.clock_format, tm).hash(&mut h);
                // A card on its way is another picture every frame.
                if self.clock.drawn.moving(view.now_ms) {
                    view.now_ms.hash(&mut h);
                }
            }
            if theme.date_show {
                format_time(&theme.date_format, tm).hash(&mut h);
            }
            // What the forecast says, as it is drawn: the span, today's
            // place in the week, the skies and whole degrees, of today, of
            // the hours and of the days.
            if let (true, Some(w)) = (theme.weather_show, view.input.weather.as_ref()) {
                let whole = |t: f32| t.round() as i32;
                (theme.weather_span, theme.weather_week_today).hash(&mut h);
                (w.code, w.day, w.today, w.now.map(whole)).hash(&mut h);
                (whole(w.low), whole(w.high)).hash(&mut h);
                for hour in &w.hours {
                    (hour.hour, hour.code, hour.day, whole(hour.temp)).hash(&mut h);
                }
                for day in &w.days {
                    (day.weekday, day.code, whole(day.low), whole(day.high)).hash(&mut h);
                }
                // The moving skies' frames at this moment; nothing while they
                // stand still.
                self.clock.forecast.stamp(view.now_ms, &mut h);
            }
        }
        h.finish()
    }
}

impl Overlay for Face {
    /// Nothing to draw while the player plays and the bar is away: the
    /// display is told so, and spares the copy of the picture a face draws
    /// on. And where the face would draw what it drew last, a clock that
    /// says the same minute, a bar nobody touches, the display is told
    /// that too, and leaves the screen as it is.
    fn covers(&mut self, view: &View) -> Cover {
        let (alpha, clock, picture, dark) = self.advance(view);
        // The player holds the panel off: nothing is shown until it is back.
        if view.screen_off {
            self.drawn = None;
            return Cover::Nothing;
        }
        if alpha == 0
            && !clock
            && !picture
            && !dark
            && !view.input.away
            && !self.queue.open
            && !self.browse.open
            && !self.power.open
            && !self.play_here.open
            && !self.themes.open
            && self.black(view.now_ms) == 0
        {
            self.drawn = None;
            return Cover::Nothing;
        }
        // A cover read since the last frame changes what is drawn.
        if let Some(tokens) = self.tokens.as_ref() {
            if self
                .track
                .follow(&tokens.theme, &view.input.metadata.art_file)
            {
                self.accents = None;
            }
        }
        let time = clock.then_some(view.wall);
        // Black is one picture, whatever the bar would be under it; on its
        // way, in or out, it is another picture every frame.
        let black = self.black(view.now_ms);
        let stamp = if dark {
            self.stamp(view, 0, None)
        } else if black > 0 {
            let mut h = DefaultHasher::new();
            (self.stamp(view, alpha, time), view.now_ms).hash(&mut h);
            h.finish()
        } else {
            self.stamp(view, alpha, time)
        };
        if self.drawn.is_some() && self.drawn == Some(stamp) {
            Cover::Same
        } else {
            Cover::New
        }
    }

    fn draw(&mut self, frame: &mut Frame, view: &View) -> bool {
        // The names of the days and the months follow the player's language.
        when::use_language(&view.input.language);
        let meta = &view.input.metadata;
        let (alpha, clock, picture, dark) = self.advance(view);
        if view.screen_off {
            return false;
        }
        let time = clock.then_some(view.wall);
        // Black, and nothing on it: the screen is off as far as its pixels go.
        if dark {
            ui::fill(frame, 0, 0, frame.width, frame.height, [0, 0, 0, 255]);
            self.drawn = Some(self.stamp(view, 0, None));
            return true;
        }
        let black = self.black(view.now_ms);
        // The tokens are this view's: `advance` saw to it.
        let Some(tokens) = self.tokens.as_ref() else {
            return false;
        };
        let theme = &tokens.theme;
        self.clock
            .forecast
            .sources(&[tokens.theme_dir.clone(), tokens.look_dir.clone()]);
        let frosted = tokens.frosted;
        let bar = if theme.buttons_show {
            Bar::measured(view.width, view.height, view.scale, theme.measure_bar)
        } else {
            Bar::none(view.width, view.height)
        };
        if alpha > 0 || clock {
            // The look of the track, asked for only while there is something to draw with it.
            if self.track.follow(theme, &meta.art_file) {
                self.accents = None;
            }
        }
        let look = self.track.look;
        let ink = theme.buttons_ink.unwrap_or(theme.ink);
        let mut drawn = false;
        // Nothing plays and a picture of the user's own is chosen: it stands
        // in the theme's place, under everything the face draws.
        if picture {
            let (ox, oy) = self.idle.offset(view.width, view.height);
            match (self.idle.prev.as_ref(), self.idle.change()) {
                // The change from the picture before: a fade through the
                // ground, or the two crossed, by the line's word.
                (Some(old), Some((of_old, of_new))) => {
                    if of_old > 0 {
                        ui::blit(frame, old, 0, 0, of_old);
                    }
                    if of_new > 0 {
                        if let Some(own) = self.idle.frame.as_ref() {
                            ui::blit(frame, own, ox, oy, of_new);
                        }
                    }
                    drawn = true;
                }
                _ => {
                    if let Some(own) = self.idle.frame.as_ref() {
                        ui::blit(frame, own, ox, oy, 255);
                        drawn = true;
                    }
                }
            }
        }
        // The clock and the date first, when the player stands still on the
        // display's own screen: the controls are drawn after and lie over them.
        if clock {
            if let Some(wall) = time {
                let mut glass = Glass {
                    look,
                    hairline: theme.hairline,
                    frost: frosted.then_some(&mut self.frost),
                };
                let shift = guard_shift(
                    theme.idle_guard,
                    theme.idle_guard_px,
                    theme.idle_guard_every,
                    view.now_ms,
                );
                drawn |= self
                    .clock
                    .draw(frame, view, theme, &mut glass, bar.h, wall, shift);
            }
        }
        if alpha > 0 {
            // The icons at half the bar's height, rastered when the size or the ink changes.
            let size = (bar.h / 2).max(16);
            let icons = match self.icons.take() {
                Some(set) if set.is(size, ink) => set,
                _ => icon::Set::new(size, ink),
            };
            let accents = match self.accents.take() {
                Some(set) if set.is(size, look.accent) => set,
                _ => icon::Set::new(size, look.accent),
            };
            // The bar's and the sheet's glass in the buttons' own colour where
            // the look names one, else the look's tint.
            let bar_tint = theme.buttons_tint.unwrap_or(look.tint);
            let glass = |frame: &mut Frame, x: i32, y: i32, w: u32, h: u32, opacity: f32| {
                ui::fill(
                    frame,
                    x,
                    y,
                    w,
                    h,
                    [bar_tint[0], bar_tint[1], bar_tint[2], share(opacity, alpha)],
                );
                ui::fill(
                    frame,
                    x,
                    y,
                    w,
                    1,
                    [255, 255, 255, share(theme.hairline, alpha)],
                );
            };
            // The themes' gallery, as the browser: over the theme and under
            // the bar, in the shape the look names, its way out by the shape.
            if self.themes.open {
                let panel = lists::Panel::place(
                    theme.lists_shape,
                    view.width,
                    view.height,
                    bar.h,
                    view.scale,
                );
                let m = lists::Measure::at(view.scale);
                if frosted {
                    self.frost
                        .apply(frame, panel.x, panel.y, panel.w, panel.h, alpha);
                }
                glass(frame, panel.x, panel.y, panel.w, panel.h, theme.sheet);
                let leave = Some(icons.get(match panel.shape {
                    theme::ListShape::Sheet => Icon::Down,
                    theme::ListShape::Drawer => Icon::Right,
                    _ => Icon::Back,
                }));
                self.themes.draw(
                    frame,
                    view.fonts,
                    view.input,
                    &panel,
                    &m,
                    theme.ink,
                    look.accent,
                    leave,
                    alpha,
                );
            }
            // The Power page, as the queue: over the theme and under the
            // bar, in the shape the look names, its way out by the shape.
            if self.power.open {
                let panel = lists::Panel::place(
                    theme.lists_shape,
                    view.width,
                    view.height,
                    bar.h,
                    view.scale,
                );
                let m = lists::Measure::at(view.scale);
                if frosted {
                    self.frost
                        .apply(frame, panel.x, panel.y, panel.w, panel.h, alpha);
                }
                glass(frame, panel.x, panel.y, panel.w, panel.h, theme.sheet);
                let leave = Some(icons.get(match panel.shape {
                    theme::ListShape::Sheet => Icon::Down,
                    theme::ListShape::Drawer => Icon::Right,
                    _ => Icon::Back,
                }));
                self.power.draw(
                    frame,
                    view.fonts,
                    &panel,
                    &m,
                    theme.ink,
                    look.accent,
                    leave,
                    alpha,
                    view.now_ms,
                );
            }
            // The Play here page, as the Power page: the device's own volume.
            if self.play_here.open {
                let panel = lists::Panel::place(
                    theme.lists_shape,
                    view.width,
                    view.height,
                    bar.h,
                    view.scale,
                );
                let m = lists::Measure::at(view.scale);
                if frosted {
                    self.frost
                        .apply(frame, panel.x, panel.y, panel.w, panel.h, alpha);
                }
                glass(frame, panel.x, panel.y, panel.w, panel.h, theme.sheet);
                let leave = Some(icons.get(match panel.shape {
                    theme::ListShape::Sheet => Icon::Down,
                    theme::ListShape::Drawer => Icon::Right,
                    _ => Icon::Back,
                }));
                self.play_here.draw(
                    frame,
                    view.fonts,
                    &panel,
                    &m,
                    theme.ink,
                    look.accent,
                    leave,
                    alpha,
                );
            }
            // The queue over the theme and under the bar, in the shape the
            // look names; the bar stays while it is open.
            if self.queue.open {
                let panel = lists::Panel::place(
                    theme.lists_shape,
                    view.width,
                    view.height,
                    bar.h,
                    view.scale,
                );
                let m = lists::Measure::at(view.scale);
                if frosted {
                    self.frost
                        .apply(frame, panel.x, panel.y, panel.w, panel.h, alpha);
                }
                glass(frame, panel.x, panel.y, panel.w, panel.h, theme.sheet);
                // The way out points where the shape leaves.
                let leave = Some(icons.get(match panel.shape {
                    theme::ListShape::Sheet => Icon::Down,
                    theme::ListShape::Drawer => Icon::Right,
                    _ => Icon::Back,
                }));
                self.queue.draw(
                    frame,
                    view.fonts,
                    view.input,
                    &panel,
                    &m,
                    theme.ink,
                    look.accent,
                    leave,
                    alpha,
                );
            }
            // The browser, as the queue: over the theme and under the bar,
            // its way out by the shape, its way back a chevron.
            if self.browse.open {
                let panel = lists::Panel::place(
                    theme.lists_shape,
                    view.width,
                    view.height,
                    bar.h,
                    view.scale,
                );
                let m = lists::Measure::at(view.scale);
                if frosted {
                    self.frost
                        .apply(frame, panel.x, panel.y, panel.w, panel.h, alpha);
                }
                glass(frame, panel.x, panel.y, panel.w, panel.h, theme.sheet);
                let leave = icons.get(match panel.shape {
                    theme::ListShape::Sheet => Icon::Down,
                    theme::ListShape::Drawer => Icon::Right,
                    _ => Icon::Back,
                });
                let back = icons.get(Icon::Back);
                self.browse.draw(
                    frame,
                    view.fonts,
                    view.input,
                    &panel,
                    &m,
                    theme.ink,
                    look.accent,
                    Some(leave),
                    Some(back),
                    alpha,
                );
            }
            let button_alpha = share(theme.buttons_opacity, alpha);
            // The bar: glass over the picture, frosted where that is on.
            if frosted {
                self.frost.apply(frame, bar.x, bar.y, bar.w, bar.h, alpha);
            }
            glass(
                frame,
                bar.x,
                bar.y,
                bar.w,
                bar.h,
                theme.buttons_glass.unwrap_or(theme.bar),
            );
            // No bar: nothing of it drawn, the look showing no buttons.
            let shown = if bar.h > 0 { BUTTONS.len() } else { 0 };
            for (i, button) in BUTTONS.iter().enumerate().take(shown) {
                let rect = bar.button_rect(i);
                if self.pressed == Some(*button) {
                    ui::fill(
                        frame,
                        rect.0,
                        rect.1,
                        rect.2,
                        rect.3,
                        [255, 255, 255, share(0.16, alpha)],
                    );
                }
                let open = *button == Button::More && self.sheet_open;
                if open {
                    ui::fill(
                        frame,
                        rect.0,
                        rect.1,
                        rect.2,
                        rect.3,
                        [
                            look.accent[0],
                            look.accent[1],
                            look.accent[2],
                            share(0.18, alpha),
                        ],
                    );
                }
                let set = if open { &accents } else { &icons };
                place(
                    frame,
                    set.get(button_icon(*button, meta)),
                    rect,
                    button_alpha,
                );
            }
            if self.sheet_open && bar.h > 0 {
                let sheet = bar.sheet(player_page_shown(view));
                if frosted {
                    self.frost
                        .apply(frame, sheet.x, sheet.y, sheet.w, sheet.h, alpha);
                }
                glass(frame, sheet.x, sheet.y, sheet.w, sheet.h, theme.sheet);
                for (i, tile) in sheet.tiles() {
                    // Play here's cell stays empty where the host cannot play.
                    if tile == Tile::PlayHere && !play_here_shown(view) {
                        continue;
                    }
                    let rect = sheet.tile_rect(i);
                    let lit = tile_lit(tile, meta, view.input.play_here.on);
                    if lit {
                        ui::fill(
                            frame,
                            rect.0,
                            rect.1,
                            rect.2,
                            rect.3,
                            [
                                look.accent[0],
                                look.accent[1],
                                look.accent[2],
                                share(0.18, alpha),
                            ],
                        );
                    }
                    if self.pressed_tile == Some(tile) {
                        ui::fill(
                            frame,
                            rect.0,
                            rect.1,
                            rect.2,
                            rect.3,
                            [255, 255, 255, share(0.16, alpha)],
                        );
                    }
                    // A mode that is on wears the accent; one that is off is there, and quieter.
                    let (set, a) = if lit {
                        (&accents, button_alpha)
                    } else {
                        (&icons, share(0.55, button_alpha))
                    };
                    // The icon in the tile's upper part, its word below.
                    let glyph = set.get(tile_icon(tile, meta));
                    let (tx, ty, tw, th) = rect;
                    ui::blit(
                        frame,
                        glyph,
                        tx + (tw as i32 - glyph.width as i32) / 2,
                        ty + th as i32 * 5 / 12 - glyph.height as i32 / 2,
                        a,
                    );
                    let word_h = ((16.0 * view.scale).round() as u32).max(1);
                    if let Some(line) = ui::line(
                        view.fonts,
                        TextStyle::Regular,
                        word_h,
                        theme.ink,
                        tile_label(tile, meta, view.input.play_here.on, theme.sheet_arrows),
                    ) {
                        ui::blit(
                            frame,
                            &line,
                            tx + (tw as i32 - line.width as i32) / 2,
                            ty + th as i32 * 3 / 4 - line.height as i32 / 2,
                            share(0.85, button_alpha),
                        );
                    }
                }
            }
            self.icons = Some(icons);
            self.accents = Some(accents);
            drawn = true;
        }
        // The host has no link to its player: the mark, in the buttons'
        // ink where the bar's last cell stands, coming as the bar goes.
        if view.input.away {
            let rect = away_mark_rect(view, theme);
            let size = (rect.3 / 2).max(16);
            let icons = match self.icons.take() {
                Some(set) if set.is(size, ink) => set,
                _ => icon::Set::new(size, ink),
            };
            place(
                frame,
                icons.get(Icon::Away),
                rect,
                share(AWAY_MARK, 255 - alpha),
            );
            self.icons = Some(icons);
            drawn = true;
        }
        // On its way to black or back from it: black over everything, by
        // how far it has come.
        if black > 0 {
            ui::fill(frame, 0, 0, frame.width, frame.height, [0, 0, 0, black]);
            let mut h = DefaultHasher::new();
            (self.stamp(view, alpha, time), view.now_ms).hash(&mut h);
            self.drawn = Some(h.finish());
            return true;
        }
        self.drawn = drawn.then(|| self.stamp(view, alpha, time));
        drawn
    }

    fn pointer(&mut self, kind: PointerKind, x: i32, y: i32, view: &View) -> bool {
        let now = view.now_ms;
        // A touch keeps the screen on, and the press that wakes a black
        // screen is the wake and nothing else, up to its lift.
        self.touched_at = Some(now);
        if self.dark || self.waking {
            self.waking = kind != PointerKind::Up;
            if self.dark {
                self.dark = false;
                self.wake_since = Some(now);
                self.dark_since = None;
            }
            return true;
        }
        let meta = &view.input.metadata;
        if verbose() {
            let kind_name = match kind {
                PointerKind::Down => "down",
                PointerKind::Move => "move",
                PointerKind::Up => "up",
            };
            println!(
                "glass: face: {kind_name} at {x},{y}: bar {} sheet {} alpha {} playing {} status {}",
                if self.presence.visible() { "there" } else { "away" },
                if self.sheet_open { "open" } else { "shut" },
                self.presence.alpha(now),
                self.presence.playing,
                meta.status
            );
        }
        // The host has no link to its player: nothing here commands it,
        // and the face takes no touch until it has one again.
        if view.input.away {
            self.let_go();
            return false;
        }
        // A look that shows no buttons: the face takes no touch, the theme
        // under it does; the sheet and the lists are not to be had.
        if !self.tokens(view).theme.buttons_show {
            self.sheet_open = false;
            return false;
        }
        let units = self.tokens(view).theme.measure_bar;
        let bar = Bar::measured(view.width, view.height, view.scale, units);
        // The queue open: every touch beside the bar is the list's; a row
        // plays from its place, a touch beside the list shuts it.
        // The browser open: every touch beside the bar is its own.
        if self.browse.open && bar.button_at(x, y).is_none() {
            let shape = self.tokens(view).theme.lists_shape;
            let panel = lists::Panel::place(shape, view.width, view.height, bar.h, view.scale);
            let m = lists::Measure::at(view.scale);
            match self.browse.pointer(kind, x, y, &panel, &m, view.input) {
                browse::Action::Send(command) => self.pending.push(command),
                browse::Action::Close => self.browse.close(),
                browse::Action::Taken => {}
            }
            self.presence.kept(now);
            return true;
        }
        if self.themes.open && bar.button_at(x, y).is_none() {
            let shape = self.tokens(view).theme.lists_shape;
            let panel = lists::Panel::place(shape, view.width, view.height, bar.h, view.scale);
            let m = lists::Measure::at(view.scale);
            match self.themes.pointer(kind, x, y, &panel, &m, view.input) {
                themes::Action::Send(command) => self.pending.push(command),
                themes::Action::Pick(command) => {
                    self.pending.push(command);
                    self.themes.close();
                }
                themes::Action::Close => self.themes.close(),
                themes::Action::Taken => {}
            }
            self.presence.kept(now);
            return true;
        }
        if self.power.open && bar.button_at(x, y).is_none() {
            let shape = self.tokens(view).theme.lists_shape;
            let panel = lists::Panel::place(shape, view.width, view.height, bar.h, view.scale);
            let m = lists::Measure::at(view.scale);
            match self.power.pointer(kind, x, y, &panel, &m, now) {
                power::Action::Do(what) => {
                    self.pending
                        .push(Command::with("power", serde_json::json!(what.word())));
                    self.power.close();
                }
                power::Action::Close => self.power.close(),
                power::Action::Taken => {}
            }
            self.presence.kept(now);
            return true;
        }
        if self.play_here.open && bar.button_at(x, y).is_none() {
            let shape = self.tokens(view).theme.lists_shape;
            let panel = lists::Panel::place(shape, view.width, view.height, bar.h, view.scale);
            let m = lists::Measure::at(view.scale);
            // The page's asks go to the host, never to the player: it plays
            // the sound here and tells the face what it does.
            match self.play_here.pointer(kind, x, y, &panel, &m, now) {
                playhere::Action::Start(gain) => self.pending.push(Command::with(
                    "play-here",
                    serde_json::json!({ "on": true, "gain": gain }),
                )),
                playhere::Action::Gain(gain) => self.pending.push(Command::with(
                    "play-here",
                    serde_json::json!({ "gain": gain }),
                )),
                playhere::Action::Stop => self.pending.push(Command::with(
                    "play-here",
                    serde_json::json!({ "on": false }),
                )),
                playhere::Action::Close => self.play_here.close(),
                playhere::Action::Taken => {}
            }
            self.presence.kept(now);
            return true;
        }
        if self.queue.open && bar.button_at(x, y).is_none() {
            let shape = self.tokens(view).theme.lists_shape;
            let panel = lists::Panel::place(shape, view.width, view.height, bar.h, view.scale);
            let m = lists::Measure::at(view.scale);
            match self.queue.pointer(kind, x, y, &panel, &m, view.input) {
                lists::Action::Play(at) => {
                    self.pending
                        .push(Command::with("play", serde_json::json!(at)));
                }
                lists::Action::Remove(at) => self
                    .pending
                    .push(Command::with("remove", serde_json::json!(at))),
                lists::Action::Clear => self.pending.push(Command::new("clear")),
                lists::Action::Close => self.queue.close(),
                lists::Action::Taken => {}
            }
            self.presence.kept(now);
            return true;
        }
        let on_bar = if self.presence.visible() {
            bar.button_at(x, y)
        } else {
            None
        };
        // On the sheet: on one of its tiles, or on a cell that holds none,
        // which takes the press and does nothing with it.
        let (on_sheet, on_panel) = if self.presence.visible() && self.sheet_open {
            let sheet = bar.sheet(player_page_shown(view));
            (sheet.tile_at(x, y), sheet.holds(x, y))
        } else {
            (None, false)
        };
        match kind {
            PointerKind::Down => {
                self.pressed = on_bar;
                self.pressed_tile = on_sheet;
                self.down_at = now;
                self.held = false;
                // A press beside an open sheet is the one that shuts it, and
                // is the face's own: the theme does not act on it.
                self.shutting = self.sheet_open && on_bar.is_none() && !on_panel;
                if on_bar.is_some() || on_panel || self.shutting {
                    self.presence.kept(now);
                    return true;
                }
                false
            }
            PointerKind::Move => {
                on_bar.is_some()
                    || on_panel
                    || self.pressed.is_some()
                    || self.pressed_tile.is_some()
                    || self.shutting
            }
            PointerKind::Up => {
                let was_tile = self.pressed_tile.take();
                let was = self.pressed.take();
                if std::mem::take(&mut self.shutting) {
                    self.sheet_open = false;
                    self.presence.kept(now);
                    return true;
                }
                if let Some(tile) = was_tile {
                    if on_sheet == Some(tile) {
                        self.play_here.close();
                        if tile == Tile::Power {
                            self.sheet_open = false;
                            self.queue.close();
                            self.browse.close();
                            self.themes.close();
                            self.power.open();
                        } else if tile == Tile::PlayHere {
                            // Only where the host can play; an empty cell takes no tap.
                            if play_here_shown(view) {
                                self.sheet_open = false;
                                self.queue.close();
                                self.browse.close();
                                self.themes.close();
                                self.power.close();
                                // The tap starts the sound as it opens the
                                // page; a page opened while it plays only shows.
                                self.play_here.open(now);
                                if !self.play_here.on {
                                    self.pending.push(Command::with(
                                        "play-here",
                                        serde_json::json!({ "on": true, "gain": self.play_here.gain }),
                                    ));
                                }
                            }
                        } else if tile == Tile::PlayerPage {
                            // A place, as the lists are: the sheet shuts. The
                            // page is the host's to open, in the machine's
                            // own browser, and the player is told nothing.
                            self.sheet_open = false;
                            self.pending.push(Command::new(PLAYER_PAGE));
                        } else if tile == Tile::Themes {
                            self.sheet_open = false;
                            self.queue.close();
                            self.browse.close();
                            self.power.close();
                            let ask = self.themes.open();
                            self.pending.push(ask);
                        } else if tile == Tile::Queue {
                            self.sheet_open = false;
                            self.browse.close();
                            self.power.close();
                            self.queue.open();
                        } else if tile == Tile::Browse {
                            self.sheet_open = false;
                            self.queue.close();
                            let ask = self.browse.open_browse();
                            self.pending.push(ask);
                        } else if tile == Tile::Search {
                            self.sheet_open = false;
                            self.queue.close();
                            self.browse.open_search();
                        } else if let Some(command) =
                            tile_command(tile, meta, self.tokens(view).theme.sheet_arrows)
                        {
                            self.pending.push(command);
                        }
                    }
                    self.presence.kept(now);
                    return true;
                }
                if let Some(button) = was {
                    if on_bar == Some(button) {
                        if button == Button::More {
                            self.sheet_open = !self.sheet_open;
                        } else if !(button == Button::VolumeDown && self.held) {
                            if let Some(command) = command_for(button, meta) {
                                self.pending.push(command);
                            }
                        }
                    }
                    self.held = false;
                    self.presence.kept(now);
                    return true;
                }
                if on_bar.is_some() || on_panel {
                    return true;
                }
                // A tap on the picture: the bar comes or goes; the theme
                // sees the tap too.
                self.presence.touched(now);
                false
            }
        }
    }

    fn screen(&mut self) -> Option<bool> {
        self.screen_wish.take()
    }
    fn name(&self) -> Option<String> {
        Some(banner())
    }

    /// Where the display built with this face is released: a remote that
    /// is the bundle brings itself up to date from glass-evo's releases,
    /// and so stays the bundle.
    fn origin(&self) -> Option<overlay::Origin> {
        Some(overlay::Origin {
            repository: "foonerd/glass-evo".to_string(),
            asset: "glass-evo-".to_string(),
            binary: "glass-evo".to_string(),
            version: VERSION.to_string(),
        })
    }

    fn commands(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.pending)
    }
}

#[cfg(test)]
mod tests {
    /// The burn-in guard's shift: none while off, within the bound on each
    /// axis, the same throughout a step, and moving from step to step, so
    /// no bright pixel stands still for long.
    #[test]
    fn the_guard_shifts_the_idle_pieces_within_the_bound_once_a_step() {
        assert_eq!(guard_shift(false, 8, 3, 1_000_000), (0, 0), "off");
        assert_eq!(guard_shift(true, 0, 3, 1_000_000), (0, 0), "no distance");
        let step = 3 * 60_000u64;
        let at = |ms: u64| guard_shift(true, 6, 3, ms);
        assert_eq!(at(0), at(step - 1), "steady within a step");
        assert_eq!(at(step), at(2 * step - 1));
        let mut seen = std::collections::HashSet::new();
        for i in 0..200u64 {
            let (dx, dy) = at(i * step);
            assert!(
                dx.abs() <= 6 && dy.abs() <= 6,
                "within the bound: {dx}, {dy}"
            );
            seen.insert((dx, dy));
        }
        assert!(
            seen.len() > 60,
            "spread over the square, not a line: {}",
            seen.len()
        );
        assert_ne!(at(0), at(step), "a new shift at the step");
        assert_ne!(
            guard_shift(true, 16, 1, 60_000),
            guard_shift(true, 16, 1, 120_000),
            "every minute at one"
        );
    }

    /// The change from one picture to the next as the line says: a fade
    /// takes the old out over the first half and the new in over the
    /// second, a merge crosses them, none is none, and a change done is
    /// nothing.
    #[test]
    fn the_change_between_pictures_fades_or_merges_and_then_is_done() {
        assert_eq!(change_alphas(0, 800, 100), None, "at once");
        assert_eq!(change_alphas(1, 800, 0), Some((255, 0)));
        assert_eq!(
            change_alphas(1, 800, 200),
            Some((127, 0)),
            "the old half gone"
        );
        assert_eq!(
            change_alphas(1, 800, 400),
            Some((0, 0)),
            "the ground alone between"
        );
        assert_eq!(
            change_alphas(1, 800, 600),
            Some((0, 127)),
            "the new half in"
        );
        assert_eq!(change_alphas(2, 800, 0), Some((255, 0)));
        assert_eq!(
            change_alphas(2, 800, 400),
            Some((255, 127)),
            "crossed half way"
        );
        assert_eq!(change_alphas(2, 800, 800), None, "done");
        assert_eq!(change_alphas(1, 0, 0), None, "no length is at once");
    }

    /// The motion while a picture shows: the zoom in sixteen steps over the
    /// picture's time, the drift from one corner to the opposite, never
    /// past the picture's edge, none without a span.
    #[test]
    fn the_motion_zooms_in_steps_and_drifts_corner_to_corner() {
        assert_eq!(zoom_step(600_000, 0), 0);
        assert_eq!(zoom_step(600_000, 300_000), 8);
        assert_eq!(zoom_step(600_000, 599_999), 15);
        assert_eq!(zoom_step(600_000, 900_000), 15, "held at the last step");
        assert_eq!(zoom_step(0, 5), 0);
        assert_eq!(drift((64, 36), 600_000, 0, 0), (0, 0));
        assert_eq!(drift((64, 36), 600_000, 300_000, 0), (-32, -18));
        assert_eq!(drift((64, 36), 600_000, 600_000, 0), (-64, -36));
        assert_eq!(
            drift((64, 36), 600_000, 0, 3),
            (-64, -36),
            "the other way round"
        );
        assert_eq!(drift((64, 36), 600_000, 300_000, 1), (-32, -18));
        assert_eq!(
            drift((64, 36), 600_000, 900_000, 2),
            (-64, 0),
            "held at the far corner"
        );
        assert_eq!(drift((64, 36), 0, 300_000, 0), (0, 0), "no span, no drift");
    }

    use super::*;
    use overlay::face::Input;

    static NO_SETTINGS: BTreeMap<String, String> = BTreeMap::new();

    fn settings(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn input(status: &str) -> Input {
        Input {
            metadata: Metadata {
                status: status.to_string(),
                volume: 50,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    /// Thursday 1 October 2026, five past one in the afternoon and nine
    /// seconds, an hour east of universal time.
    static A_THURSDAY: std::sync::LazyLock<Wall> =
        std::sync::LazyLock::new(|| Wall::at(1_790_856_309_000, 60, "BST"));

    fn view<'a>(input: &'a Input, fonts: &'a Fonts, now_ms: u64) -> View<'a> {
        View {
            input,
            fonts,
            width: 1280,
            height: 720,
            now_ms,
            wall: &A_THURSDAY,
            ours: true,
            screen_off: false,
            scale: 1.0,
            settings: &NO_SETTINGS,
            theme_dir: "",
        }
    }

    fn blank() -> Frame {
        Frame {
            blend: Default::default(),
            width: 1280,
            height: 720,
            rgba: vec![0; 1280 * 720 * 4],
        }
    }

    #[test]
    fn the_banner_names_the_face_and_its_version() {
        assert_eq!(banner(), format!("glass-evo {}", env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn the_face_says_where_its_display_is_released() {
        let origin = Face::new().origin().expect("an origin");
        assert_eq!(origin.repository, "foonerd/glass-evo");
        // An archive is glass-evo-<version>-<arch>.tar.gz, the display in
        // it bin/<arch>/glass-evo, and what it answers to --version ends in
        // the version a release is tagged with.
        assert_eq!(
            format!("{}{}-x64.tar.gz", origin.asset, origin.version),
            format!("glass-evo-{}-x64.tar.gz", env!("CARGO_PKG_VERSION"))
        );
        assert_eq!(origin.binary, "glass-evo");
        assert_eq!(
            banner().split_whitespace().last(),
            Some(origin.version.as_str())
        );
    }

    #[test]
    fn the_bar_sits_at_the_foot_and_names_the_button_under_a_point() {
        let bar = Bar::for_picture(1280, 720, 1.0);
        assert_eq!(
            bar,
            Bar {
                x: 0,
                y: 648,
                w: 1280,
                h: 72
            }
        );
        assert_eq!(
            Bar::for_picture(1280, 720, 2.0).h,
            144,
            "car: twice the bar"
        );
        assert_eq!(
            Bar::for_picture(1280, 720, 9.0).h,
            240,
            "never more than a third"
        );
        assert_eq!(bar.button_at(10, 700), Some(Button::Previous));
        assert_eq!(bar.button_at(384, 684), Some(Button::Toggle));
        assert_eq!(bar.button_at(500, 700), Some(Button::Next));
        assert_eq!(bar.button_at(700, 700), Some(Button::VolumeDown));
        assert_eq!(bar.button_at(900, 700), Some(Button::VolumeUp));
        assert_eq!(bar.button_at(1279, 700), Some(Button::More));
        assert_eq!(
            bar.button_at(640, 600),
            None,
            "above the bar is the theme's"
        );
        assert_eq!(bar.button_at(-1, 700), None);
        assert_eq!(
            Bar::for_picture(320, 240, 1.0).h,
            40,
            "never thinner than forty pixels"
        );
        assert_eq!(bar.button_rect(2), (426, 648, 213, 72));
        assert_eq!(bar.button_rect(5), (1065, 648, 215, 72), "to the bar's end");
    }

    #[test]
    fn the_sheet_stands_on_the_bar_at_its_right_end() {
        let bar = Bar::for_picture(1280, 720, 1.0);
        let sheet = bar.sheet(false);
        assert_eq!(
            sheet,
            Sheet {
                x: 428,
                y: 384,
                w: 852,
                h: 264,
                cols: 4,
                lead: 0,
                tw: 213,
                th: 88
            }
        );
        assert_eq!(sheet.tile_at(500, 420), Some(Tile::ArrowPrev));
        assert_eq!(sheet.tile_at(960, 420), Some(Tile::Themes));
        assert_eq!(
            sheet.tile_at(1200, 420),
            Some(Tile::Power),
            "the themes row ends with the player's power"
        );
        assert_eq!(sheet.tile_at(500, 500), Some(Tile::Repeat));
        assert_eq!(sheet.tile_at(750, 500), Some(Tile::Random));
        assert_eq!(sheet.tile_at(960, 500), Some(Tile::Mute));
        assert_eq!(
            sheet.tile_at(1200, 500),
            Some(Tile::PlayHere),
            "the modes row ends with Play here, beside mute"
        );
        assert_eq!(sheet.tile_at(500, 600), Some(Tile::Favourite));
        assert_eq!(sheet.tile_at(750, 600), Some(Tile::Browse));
        assert_eq!(sheet.tile_at(960, 600), Some(Tile::Queue));
        assert_eq!(sheet.tile_at(1200, 600), Some(Tile::Search));
        assert_eq!(
            sheet.tile_at(400, 500),
            None,
            "left of the sheet is the theme's"
        );
        assert_eq!(sheet.tile_at(960, 660), None, "below it is the bar");
        assert_eq!(sheet.tile_rect(1), (641, 384, 213, 88));
        assert_eq!(
            sheet.tile_rect(6),
            (854, 472, 213, 88),
            "the second row's third cell is Mute"
        );
        assert_eq!(
            sheet.tile_rect(10),
            (854, 560, 213, 88),
            "the third row's third cell is Queue"
        );
    }

    /// Where the host offers the player's own page the sheet has one
    /// column more, at its left, with the page's tile at its top: every
    /// other tile stands where it stands without the column, and the cells
    /// under the new tile hold none.
    #[test]
    fn the_players_page_has_a_column_of_its_own_and_moves_no_other_tile() {
        let bar = Bar::for_picture(1280, 720, 1.0);
        let (without, with) = (bar.sheet(false), bar.sheet(true));
        assert_eq!(
            with,
            Sheet {
                x: 215,
                y: 384,
                w: 1065,
                h: 264,
                cols: 5,
                lead: 1,
                tw: 213,
                th: 88
            }
        );
        let placed = |sheet: Sheet| -> Vec<(Tile, (i32, i32, u32, u32))> {
            sheet
                .tiles()
                .map(|(i, tile)| (tile, sheet.tile_rect(i)))
                .collect()
        };
        let (before, after) = (placed(without), placed(with));
        assert_eq!(before.len(), 12);
        assert!(
            before.iter().all(|(tile, _)| *tile != Tile::PlayerPage),
            "a sheet without the host's word holds no such tile"
        );
        assert_eq!(after.len(), 13);
        for cell in &before {
            assert!(after.contains(cell), "{:?} stands where it stood", cell.0);
        }
        assert!(
            after.contains(&(Tile::PlayerPage, (215, 384, 213, 88))),
            "at the top of the new column, beside the arrows"
        );
        assert_eq!(with.tile_at(300, 420), Some(Tile::PlayerPage));
        assert_eq!(with.tile_at(500, 420), Some(Tile::ArrowPrev));
        for y in [500, 600] {
            assert_eq!(
                with.tile_at(300, y),
                None,
                "the cells under it hold no tile"
            );
            assert!(with.holds(300, y), "and are the sheet's all the same");
        }
        assert!(
            !with.holds(200, 420) && with.tile_at(200, 420).is_none(),
            "left of the sheet is the theme's"
        );
        assert!(
            !without.holds(300, 420) && without.tile_at(300, 420).is_none(),
            "and without the word, so is the column's place"
        );
        // Every tile a sheet can hold is among those the redraw key reads.
        for (_, tile) in with.tiles() {
            assert!(TILES.contains(&tile), "{tile:?}");
        }
        assert_eq!(TILES.len(), after.len());
    }

    /// The tile of the player's page asks the host for it and shuts the
    /// sheet, and the player is sent nothing; a cell of its column that
    /// holds no tile takes the press and does nothing with it; without the
    /// host's word the same place is beside the sheet, where a press shuts
    /// the sheet as ever.
    #[test]
    fn a_press_on_the_players_page_asks_the_host_and_an_empty_cell_does_nothing() {
        let mut input = input("play");
        input.player_page = true;
        let fonts = Fonts::default();
        let mut face = Face::new();
        let more = |face: &mut Face, input: &Input, at: u64| {
            assert!(face.pointer(PointerKind::Down, 1200, 700, &view(input, &fonts, at)));
            assert!(face.pointer(PointerKind::Up, 1200, 700, &view(input, &fonts, at + 50)));
            assert!(face.sheet_open());
        };
        more(&mut face, &input, 1000);
        for (y, at) in [(500, 1400), (600, 2000)] {
            assert!(face.pointer(PointerKind::Down, 300, y, &view(&input, &fonts, at)));
            assert!(face.pointer(PointerKind::Up, 300, y, &view(&input, &fonts, at + 50)));
            assert!(face.sheet_open(), "a cell that holds no tile shuts nothing");
            assert!(face.commands().is_empty(), "and asks for nothing");
        }
        assert!(face.pointer(PointerKind::Down, 300, 420, &view(&input, &fonts, 3000)));
        assert!(face.pointer(PointerKind::Up, 300, 420, &view(&input, &fonts, 3050)));
        let sent = face.commands();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].name, "player-page", "the host's word");
        assert_eq!(sent[0].name, PLAYER_PAGE);
        assert_eq!(sent[0].value, None);
        assert!(
            !face.sheet_open(),
            "the sheet shuts, as it does for a place"
        );

        input.player_page = false;
        more(&mut face, &input, 4000);
        assert!(face.pointer(PointerKind::Down, 300, 420, &view(&input, &fonts, 5000)));
        assert!(face.pointer(PointerKind::Up, 300, 420, &view(&input, &fonts, 5050)));
        assert!(!face.sheet_open(), "beside the sheet: the press shuts it");
        assert!(face.commands().is_empty(), "and no word is said");
    }

    /// Drawn: with the host's word the sheet is wider by its one column,
    /// with the tile's icon at the column's top, and not a pixel outside
    /// that column differs from the sheet drawn without the word.
    #[test]
    fn the_sheet_drawn_with_the_players_page_differs_only_in_its_new_column() {
        let fonts = Fonts::default();
        let drawn = |page: bool| {
            let mut input = input("play");
            input.player_page = page;
            let mut face = Face::new();
            face.sheet_open = true;
            let mut frame = blank();
            face.draw(&mut frame, &view(&input, &fonts, 0));
            frame
        };
        let (without, with) = (drawn(false), drawn(true));
        let px = |frame: &Frame, x: usize, y: usize| -> [u8; 4] {
            let i = (y * 1280 + x) * 4;
            [
                frame.rgba[i],
                frame.rgba[i + 1],
                frame.rgba[i + 2],
                frame.rgba[i + 3],
            ]
        };
        let mut changed = 0;
        for y in 0..720 {
            for x in 0..1280 {
                if (215..428).contains(&x) && (384..648).contains(&y) {
                    changed += usize::from(px(&without, x, y) != px(&with, x, y));
                } else {
                    assert_eq!(
                        px(&without, x, y),
                        px(&with, x, y),
                        "outside the new column nothing differs: {x},{y}"
                    );
                }
            }
        }
        assert_eq!(changed, 213 * 264, "the whole column is the sheet's");
        // The column's three cells, each less a margin: the two under the
        // tile are glass alike, and the one at the top differs from them by
        // the tile's icon and its name.
        let differs = |a: usize, b: usize| {
            (10..78)
                .flat_map(|y| (225..418).map(move |x| (x, y)))
                .filter(|&(x, y)| px(&with, x, 384 + a * 88 + y) != px(&with, x, 384 + b * 88 + y))
                .count()
        };
        assert_eq!(differs(1, 2), 0, "the cells under the tile are glass alike");
        let icon = differs(0, 1);
        assert!(icon > 100, "the tile's icon is drawn: {icon} pixels");
    }

    #[test]
    fn the_buttons_and_tiles_send_the_players_own_commands() {
        let pair = |c: Command| (c.name, c.value);
        let at = |volume: u32| Metadata {
            volume,
            ..Default::default()
        };
        assert_eq!(
            pair(command_for(Button::Toggle, &at(30)).unwrap()),
            ("toggle".to_string(), None)
        );
        assert_eq!(
            pair(command_for(Button::VolumeDown, &at(3)).unwrap()),
            ("volume".to_string(), Some(serde_json::json!(0))),
            "never below zero"
        );
        assert_eq!(
            pair(command_for(Button::VolumeUp, &at(98)).unwrap()),
            ("volume".to_string(), Some(serde_json::json!(100))),
            "never above a hundred"
        );
        assert_eq!(
            command_for(Button::Previous, &at(50)).unwrap().name,
            "previous"
        );
        assert_eq!(command_for(Button::Next, &at(50)).unwrap().name, "next");
        assert!(
            command_for(Button::More, &at(50)).is_none(),
            "More only opens the sheet"
        );
        let muted = Metadata {
            volume: 50,
            mute: true,
            ..Default::default()
        };
        assert_eq!(
            pair(command_for(Button::VolumeDown, &muted).unwrap()),
            ("volume".to_string(), Some(serde_json::json!("unmute"))),
            "volume down on a muted player unmutes and steps nothing"
        );
        assert_eq!(
            pair(command_for(Button::VolumeUp, &muted).unwrap()),
            ("volume".to_string(), Some(serde_json::json!(55)))
        );
        let mut meta = Metadata::default();
        assert_eq!(
            pair(tile_command(Tile::Repeat, &meta, Arrows::Meters).unwrap()),
            ("repeat".to_string(), Some(serde_json::json!("all")))
        );
        meta.repeat = true;
        assert_eq!(
            pair(tile_command(Tile::Repeat, &meta, Arrows::Meters).unwrap()),
            ("repeat".to_string(), Some(serde_json::json!("single")))
        );
        meta.repeat_single = true;
        assert_eq!(
            pair(tile_command(Tile::Repeat, &meta, Arrows::Meters).unwrap()),
            ("repeat".to_string(), Some(serde_json::json!("off")))
        );
        assert_eq!(
            pair(tile_command(Tile::Random, &meta, Arrows::Meters).unwrap()),
            ("random".to_string(), Some(serde_json::json!(true)))
        );
        assert_eq!(
            pair(tile_command(Tile::Mute, &meta, Arrows::Meters).unwrap()),
            ("volume".to_string(), Some(serde_json::json!("mute")))
        );
        meta.mute = true;
        assert_eq!(
            pair(tile_command(Tile::Mute, &meta, Arrows::Meters).unwrap()),
            ("volume".to_string(), Some(serde_json::json!("unmute")))
        );
        assert_eq!(
            pair(tile_command(Tile::Favourite, &meta, Arrows::Meters).unwrap()),
            ("favourite".to_string(), Some(serde_json::json!(true))),
            "a track that is no favourite is made one"
        );
        meta.favourite = true;
        assert_eq!(
            pair(tile_command(Tile::Favourite, &meta, Arrows::Meters).unwrap()),
            ("favourite".to_string(), Some(serde_json::json!(false))),
            "and one that is, is taken out"
        );
        assert_eq!(tile_icon(Tile::Favourite, &meta), Icon::Heart);
        assert!(
            tile_lit(Tile::Repeat, &meta, false)
                && tile_lit(Tile::Mute, &meta, false)
                && tile_lit(Tile::Favourite, &meta, false)
                && !tile_lit(Tile::Random, &meta, false)
        );
        assert!(
            !tile_lit(Tile::PlayHere, &meta, false) && tile_lit(Tile::PlayHere, &meta, true),
            "Play here wears the host's word, not the player's"
        );
        assert_eq!(
            tile_label(Tile::PlayHere, &meta, false, Arrows::Meters),
            "Play here"
        );
        assert_eq!(
            tile_label(Tile::PlayHere, &meta, true, Arrows::Meters),
            "Playing here"
        );
        assert_eq!(tile_icon(Tile::PlayHere, &meta), Icon::Headphones);
        assert!(
            tile_command(Tile::PlayHere, &meta, Arrows::Meters).is_none(),
            "Play here opens its page and sends the player nothing"
        );
        assert!(
            tile_command(Tile::Queue, &meta, Arrows::Meters).is_none(),
            "the queue tile opens the list and sends nothing"
        );
        assert_eq!(
            tile_label(Tile::PlayerPage, &meta, true, Arrows::Meters),
            "Volumio"
        );
        assert_eq!(tile_icon(Tile::PlayerPage, &meta), Icon::Globe);
        assert!(
            !tile_lit(Tile::PlayerPage, &meta, true),
            "a place is never lit"
        );
        assert!(
            tile_command(Tile::PlayerPage, &meta, Arrows::Meters).is_none(),
            "the player's page is asked of the host; the player is sent nothing"
        );
    }

    /// The sheet's two arrows step what the look says: the meters of the
    /// theme on show, in a theme's own words for its buttons, which the
    /// display carries out; or the installed themes, by the player's
    /// `theme`. Their words say which, their icons stay.
    #[test]
    fn the_arrows_step_the_meters_or_the_themes_as_the_look_says() {
        let meta = Metadata::default();
        let pair = |c: Command| (c.name, c.value);
        assert_eq!(
            pair(tile_command(Tile::ArrowPrev, &meta, Arrows::Meters).unwrap()),
            ("meter.previous".to_string(), None),
            "the display's own step, as a theme's button"
        );
        assert_eq!(
            pair(tile_command(Tile::ArrowNext, &meta, Arrows::Meters).unwrap()),
            ("meter.next".to_string(), None)
        );
        assert_eq!(
            pair(tile_command(Tile::ArrowPrev, &meta, Arrows::Themes).unwrap()),
            ("theme".to_string(), Some(serde_json::json!("previous")))
        );
        assert_eq!(
            pair(tile_command(Tile::ArrowNext, &meta, Arrows::Themes).unwrap()),
            ("theme".to_string(), Some(serde_json::json!("next")))
        );
        assert_eq!(
            (
                tile_label(Tile::ArrowPrev, &meta, false, Arrows::Meters),
                tile_label(Tile::ArrowNext, &meta, false, Arrows::Meters)
            ),
            ("Previous meter", "Next meter")
        );
        assert_eq!(
            (
                tile_label(Tile::ArrowPrev, &meta, false, Arrows::Themes),
                tile_label(Tile::ArrowNext, &meta, false, Arrows::Themes)
            ),
            ("Previous theme", "Next theme")
        );
        assert_eq!(
            (
                tile_icon(Tile::ArrowPrev, &meta),
                tile_icon(Tile::ArrowNext, &meta)
            ),
            (Icon::Back, Icon::Right)
        );
        assert_eq!(
            tile_label(Tile::Themes, &meta, false, Arrows::Meters),
            "Themes",
            "the gallery beside them, whatever they step"
        );
        // As the look comes, the meters; the word read as written, any other left.
        let mut theme = Theme::default();
        assert_eq!(theme.sheet_arrows, Arrows::Meters);
        let said = |word: &str| {
            [("sheet.arrows".to_string(), word.to_string())]
                .into_iter()
                .collect::<BTreeMap<String, String>>()
        };
        theme.apply(&said(" Themes "));
        assert_eq!(theme.sheet_arrows, Arrows::Themes);
        theme.apply(&said("looks"));
        assert_eq!(theme.sheet_arrows, Arrows::Themes, "a word that is none");
        theme.apply(&said("meters"));
        assert_eq!(theme.sheet_arrows, Arrows::Meters);
    }

    #[test]
    fn a_change_of_track_is_not_the_player_standing_still() {
        let track = |status: &str, title: &str| Metadata {
            status: status.to_string(),
            title: title.to_string(),
            ..Default::default()
        };
        let mut playing = Playing::default();
        assert!(playing.settle(0, &track("play", "One")));
        // The player says stop between two tracks, naming the next already.
        assert!(playing.settle(1000, &track("stop", "One")));
        assert!(playing.settle(1200, &track("stop", "Two")));
        assert!(playing.settle(1250, &track("play", "Two")));
        // A stop that lasts is a stop, and stays one.
        assert!(playing.settle(2000, &track("stop", "Two")));
        assert!(playing.settle(2000 + TRACK_CHANGE_MS - 1, &track("stop", "Two")));
        assert!(!playing.settle(2000 + TRACK_CHANGE_MS, &track("stop", "Two")));
        assert!(!playing.settle(2001 + TRACK_CHANGE_MS, &track("stop", "Two")));
        // A pause is the listener's own, and the queue's end names no track.
        assert!(playing.settle(20000, &track("play", "Two")));
        assert!(!playing.settle(20100, &track("pause", "Two")));
        assert!(playing.settle(21000, &track("play", "Two")));
        assert!(!playing.settle(21100, &track("stop", "")));
        // Never having played, a stop is a stop at once.
        assert!(!Playing::default().settle(0, &track("stop", "One")));

        // On the screen: neither the clock nor the bar for the gap.
        let fonts = Fonts::default();
        let mut face = Face::new();
        let mut input = input("play");
        input.metadata.title = "One".to_string();
        let mut frame = blank();
        // Playing: the bar leaves after its moment, and once its fade is
        // done nothing is drawn.
        face.draw(&mut frame, &view(&input, &fonts, 0));
        face.draw(&mut frame, &view(&input, &fonts, AFTER_PLAY_MS));
        let settled = AFTER_PLAY_MS + FADE_MS + 100;
        assert!(!face.draw(&mut frame, &view(&input, &fonts, settled)));
        input.metadata.status = "stop".to_string();
        input.metadata.title = "Two".to_string();
        assert!(
            face.covers(&view(&input, &fonts, settled + 100)) == Cover::Nothing,
            "the gap between two tracks: the display is told there is nothing to draw"
        );
        assert!(
            !face.draw(&mut frame, &view(&input, &fonts, settled + 100)),
            "and nothing is drawn"
        );
        assert!(!face.presence().visible(), "and the bar stays away");
        input.metadata.status = "play".to_string();
        assert!(!face.draw(&mut frame, &view(&input, &fonts, settled + 300)));
        assert!(!face.draw(&mut frame, &view(&input, &fonts, settled + 3000)));
        // A pause brings the bar at once, through its fade; a face on a
        // screen of its own has its clock to draw from the first frame.
        input.metadata.status = "pause".to_string();
        assert!(face.covers(&view(&input, &fonts, settled + 4000)) != Cover::Nothing);
        face.draw(&mut frame, &view(&input, &fonts, settled + 4000));
        assert!(face.presence().visible());
        assert!(face.draw(&mut frame, &view(&input, &fonts, settled + 4000 + FADE_MS)));
    }

    #[test]
    fn the_face_says_when_it_would_draw_what_it_drew() {
        let fonts = Fonts::default();
        let mut face = Face::new();
        let input = input("pause");
        let mut frame = blank();
        // A clock that says the same whatever the hour, so the test does
        // not cross a minute.
        let set = settings(&[("clock.format", "standing"), ("date.show", "off")]);
        let at = |now_ms: u64| {
            let mut v = view(&input, &fonts, now_ms);
            v.settings = &set;
            v
        };
        // The bar is there from the start: something new, drawn.
        assert_eq!(face.covers(&at(0)), Cover::New);
        assert!(face.draw(&mut frame, &at(0)));
        // The next frames would be the same drawing.
        assert_eq!(face.covers(&at(16)), Cover::Same);
        assert_eq!(face.covers(&at(5000)), Cover::Same);
        // Drawn again all the same (the picture under it moved): still the same.
        assert!(face.draw(&mut frame, &at(5016)));
        assert_eq!(face.covers(&at(5032)), Cover::Same);
        // A finger down on a button: a new drawing, and the same again once drawn.
        let bar = Bar::for_picture(1280, 720, 1.0);
        let (x, y, w, h) = bar.button_rect(4);
        face.pointer(
            PointerKind::Down,
            x + w as i32 / 2,
            y + h as i32 / 2,
            &at(6000),
        );
        assert_eq!(face.covers(&at(6016)), Cover::New);
        assert!(face.draw(&mut frame, &at(6016)));
        assert_eq!(face.covers(&at(6032)), Cover::Same);
        face.pointer(
            PointerKind::Up,
            x + w as i32 / 2,
            y + h as i32 / 2,
            &at(6100),
        );
        assert_eq!(face.covers(&at(6116)), Cover::New);
        // A face that has drawn nothing has nothing to repeat.
        assert_eq!(Face::new().covers(&at(0)), Cover::New);
    }

    #[test]
    fn the_bar_leaves_when_playback_begins_and_comes_back_for_a_touch_while_playing() {
        let mut p = Presence::new();
        p.tick(1000, false, false);
        assert!(p.visible(), "stopped: the bar stays");
        assert_eq!(p.alpha(1000), 255);
        p.tick(2000, true, false);
        assert!(p.visible(), "playback began: the bar has a moment yet");
        p.tick(2000 + AFTER_PLAY_MS, true, false);
        assert!(!p.visible(), "then it leaves");
        assert_eq!(p.alpha(2000 + AFTER_PLAY_MS + FADE_MS), 0, "faded out");
        p.touched(10_000);
        assert!(p.visible(), "a touch on the picture brings it");
        assert_eq!(p.alpha(10_000 + FADE_MS / 2), 127, "half way in");
        p.tick(10_000 + LINGER_MS - 1, true, false);
        assert!(p.visible(), "it lingers");
        p.kept(10_000 + LINGER_MS - 1);
        p.tick(10_000 + LINGER_MS + 1, true, false);
        assert!(p.visible(), "a touch on the bar keeps it longer");
        p.tick(10_000 + 2 * LINGER_MS + 1, true, false);
        assert!(!p.visible(), "and it leaves again");
        p.touched(30_000);
        p.touched(30_500);
        assert!(!p.visible(), "a second tap on the picture sends it away");
        p.tick(40_000, false, false);
        assert!(p.visible(), "playback ended: the bar is back and stays");
        p.touched(41_000);
        assert!(p.visible(), "a tap while stopped changes nothing");
    }

    #[test]
    fn with_the_look_saying_so_the_bar_leaves_the_idle_screen_too() {
        let mut p = Presence::new();
        p.tick(1000, false, true);
        assert!(
            p.visible(),
            "stopped, the look says leave: the bar has a moment yet"
        );
        p.tick(1000 + AFTER_PLAY_MS, false, true);
        assert!(!p.visible(), "then it leaves, as it does while playing");
        p.touched(5000);
        assert!(p.visible(), "a touch on the picture brings it");
        p.tick(5000 + LINGER_MS - 1, false, true);
        assert!(p.visible(), "it lingers");
        p.tick(5000 + LINGER_MS + 1, false, true);
        assert!(!p.visible(), "and leaves again after the linger");
        p.tick(9000, true, true);
        assert!(
            !p.visible(),
            "playback beginning changes nothing: it is away already"
        );
        p.tick(12_000, false, true);
        assert!(!p.visible(), "playback ending neither");
        // The look put back to stay: the bar comes back and stays, as before.
        p.tick(13_000, false, false);
        assert!(p.visible(), "stay: the bar is back");
        p.tick(13_000 + 2 * LINGER_MS, false, false);
        assert!(p.visible(), "and stays");
        p.touched(20_000);
        assert!(p.visible(), "a tap while stopped changes nothing");
    }

    #[test]
    fn a_fade_reversed_half_way_starts_where_it_stands() {
        let mut p = Presence::new();
        p.tick(0, true, false);
        p.tick(AFTER_PLAY_MS, true, false); // leaves at AFTER_PLAY_MS
        let mid = AFTER_PLAY_MS + FADE_MS / 2;
        assert_eq!(p.alpha(mid), 128, "half way out");
        p.touched(mid);
        assert_eq!(p.alpha(mid), 127, "back in, from where it stood");
        assert_eq!(p.alpha(mid + FADE_MS / 2), 255);
    }

    /// A player's sequence, frame by frame: playing, the bar away after
    /// two seconds; a tap on the picture passes through and brings the
    /// bar; a tap on the bar within the linger acts.
    #[test]
    fn a_tap_brings_the_bar_and_the_next_tap_on_it_acts() {
        let input = input("play");
        let fonts = Fonts::default();
        let mut frame = blank();
        let mut face = Face::new();
        assert!(
            face.draw(&mut frame, &view(&input, &fonts, 0)),
            "the bar shows as the face starts"
        );
        assert!(
            face.draw(&mut frame, &view(&input, &fonts, 2000)),
            "at two seconds the bar begins to leave"
        );
        assert!(
            !face.draw(&mut frame, &view(&input, &fonts, 8000)),
            "eight seconds into playback nothing is drawn"
        );
        assert!(
            !face.pointer(PointerKind::Down, 384, 684, &view(&input, &fonts, 8000)),
            "a touch on the picture passes through"
        );
        assert!(!face.pointer(PointerKind::Up, 384, 684, &view(&input, &fonts, 8050)));
        assert!(face.presence().visible(), "and brings the bar");
        assert!(face.commands().is_empty(), "nothing acted");
        assert!(
            face.draw(&mut frame, &view(&input, &fonts, 9500)),
            "the bar is drawn"
        );
        assert!(
            face.pointer(PointerKind::Down, 384, 684, &view(&input, &fonts, 9500)),
            "a touch on the bar is the bar's"
        );
        assert!(face.pointer(PointerKind::Up, 384, 684, &view(&input, &fonts, 9550)));
        let sent = face.commands();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].name, "toggle");
        face.draw(&mut frame, &view(&input, &fonts, 9600));
        assert!(face.presence().visible(), "kept by the touch");
    }

    #[test]
    fn a_pick_in_the_gallery_is_sent_and_leaves_the_gallery() {
        let fonts = Fonts::default();
        let mut frame = blank();
        let mut face = Face::new();
        let mut input = input("stop");
        face.draw(&mut frame, &view(&input, &fonts, 0));
        let ask = face.themes.open();
        let serial = ask.value.as_ref().expect("the ask's value")["serial"]
            .as_u64()
            .unwrap() as u32;
        input.themes = Some(std::sync::Arc::new(overlay::face::Themes {
            serial,
            items: vec![overlay::face::ThemeItem {
                title: "One".into(),
                folder: "f1".into(),
                meter: "m1".into(),
                ..Default::default()
            }],
            ..Default::default()
        }));
        let (units, shape) = {
            let theme = &face.tokens(&view(&input, &fonts, 1000)).theme;
            (theme.measure_bar, theme.lists_shape)
        };
        let bar = Bar::measured(1280, 720, 1.0, units);
        let panel = lists::Panel::place(shape, 1280, 720, bar.h, 1.0);
        let m = lists::Measure::at(1.0);
        let (x, y, w, h) = face.themes.tiles(&panel, &m, 1)[0];
        let (cx, cy) = (x + w as i32 / 2, y + h as i32 / 2);
        assert!(face.pointer(PointerKind::Down, cx, cy, &view(&input, &fonts, 1000)));
        assert!(face.pointer(PointerKind::Up, cx, cy, &view(&input, &fonts, 1050)));
        let sent = face.commands();
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert_eq!(sent[0].name, "theme");
        assert_eq!(
            sent[0].value,
            Some(serde_json::json!({ "folder": "f1", "meter": "m1" }))
        );
        assert!(!face.themes.open, "the gallery is left with the pick");
    }

    #[test]
    fn a_page_that_stands_open_keeps_the_bar_while_nothing_is_drawn_again() {
        // Nothing plays, the look's bar leaves on the idle screen and the
        // idle screen shows no clock: nothing on the picture changes, so
        // the display asks what the face covers and has it draw no more.
        let input = input("stop");
        let fonts = Fonts::default();
        let look = settings(&[("buttons.idle", "leave"), ("clock.show", "off")]);
        let at = |now_ms| View {
            settings: &look,
            ..view(&input, &fonts, now_ms)
        };
        let mut frame = blank();
        let mut face = Face::new();
        face.draw(&mut frame, &at(0));
        face.draw(&mut frame, &at(3000));
        assert!(!face.presence().visible(), "the bar left the idle screen");
        face.pointer(PointerKind::Down, 384, 300, &at(3000));
        face.pointer(PointerKind::Up, 384, 300, &at(3050));
        assert!(face.presence().visible(), "a touch brought it");
        // The gallery opened, as the Themes tile opens it, and drawn once.
        let _ = face.themes.open();
        face.draw(&mut frame, &at(3300));
        for now in (3400..23_000).step_by(100) {
            face.covers(&at(now));
        }
        assert!(
            face.presence().visible() && face.presence().alpha(23_000) == 255,
            "twenty seconds on with no touch the gallery stands, and the bar with it"
        );
    }

    /// The same, with the host's word that it has no link to its player.
    fn away(status: &str) -> Input {
        Input {
            away: true,
            ..input(status)
        }
    }

    /// The view of an input under a look's settings.
    fn looked<'a>(
        input: &'a Input,
        fonts: &'a Fonts,
        look: &'a BTreeMap<String, String>,
        now_ms: u64,
    ) -> View<'a> {
        View {
            settings: look,
            ..view(input, fonts, now_ms)
        }
    }

    /// The pixels of two frames that differ, as the box around them.
    fn differing(a: &Frame, b: &Frame) -> Option<(i32, i32, i32, i32)> {
        let mut found: Option<(i32, i32, i32, i32)> = None;
        for y in 0..a.height as i32 {
            for x in 0..a.width as i32 {
                let i = ((y as u32 * a.width + x as u32) * 4) as usize;
                if a.rgba[i..i + 4] != b.rgba[i..i + 4] {
                    let (l, t, r, d) = found.unwrap_or((x, y, x, y));
                    found = Some((l.min(x), t.min(y), r.max(x), d.max(y)));
                }
            }
        }
        found
    }

    #[test]
    fn a_face_that_starts_with_its_player_away_shows_no_bar_and_takes_no_touch() {
        // A remote display started while its player is off: nothing plays
        // as far as it knows, and its host says the player is away.
        let input = away("");
        let fonts = Fonts::default();
        let mut frame = blank();
        let mut face = Face::new();
        // From the first frame no bar, not even one on its way out.
        for now in [0, 16, 100, 1000, 60_000] {
            assert!(
                face.draw(&mut frame, &view(&input, &fonts, now)),
                "the idle screen and the mark are drawn at {now}"
            );
            assert!(!face.presence().visible(), "at {now}");
            assert_eq!(face.presence().alpha(now), 0, "at {now}");
        }
        // No touch is the face's: on every cell a bar would have, where the
        // sheet would stand, and on the picture. Nothing is sent and
        // nothing opens.
        let bar = Bar::for_picture(1280, 720, 1.0);
        let mut now = 61_000;
        let mut spots: Vec<(i32, i32)> = (0..BUTTONS.len())
            .map(|i| {
                let (x, y, w, h) = bar.button_rect(i);
                (x + w as i32 / 2, y + h as i32 / 2)
            })
            .collect();
        spots.extend([(640, 300), (1200, 500), (20, 20)]);
        for (x, y) in spots {
            assert!(
                !face.pointer(PointerKind::Down, x, y, &view(&input, &fonts, now)),
                "down at {x},{y}"
            );
            assert!(
                !face.pointer(PointerKind::Up, x, y, &view(&input, &fonts, now + 50)),
                "up at {x},{y}"
            );
            // A finger resting where volume down would be mutes nothing.
            face.draw(&mut frame, &view(&input, &fonts, now + 50 + HOLD_MS * 2));
            now += 5000;
            assert!(!face.presence().visible(), "no touch brings the bar");
            assert!(!face.sheet_open && !face.queue.open && !face.browse.open);
            assert!(!face.themes.open && !face.power.open && !face.play_here.open);
        }
        assert!(face.commands().is_empty(), "nothing was sent to a player");
    }

    #[test]
    fn a_player_going_away_takes_the_bar_and_its_pages_and_its_return_brings_the_bar_back() {
        let fonts = Fonts::default();
        let mut frame = blank();
        let mut face = Face::new();
        let there = input("stop");
        let gone = away("stop");
        // The player stands still and is there: the bar, and a page open.
        face.draw(&mut frame, &view(&there, &fonts, 0));
        assert!(face.presence().visible());
        let bar = Bar::for_picture(1280, 720, 1.0);
        let (x, y, w, h) = bar.button_rect(BUTTONS.len() - 1);
        let more = (x + w as i32 / 2, y + h as i32 / 2);
        face.pointer(
            PointerKind::Down,
            more.0,
            more.1,
            &view(&there, &fonts, 100),
        );
        face.pointer(PointerKind::Up, more.0, more.1, &view(&there, &fonts, 150));
        assert!(face.sheet_open, "More opened the sheet");
        let _ = face.themes.open();
        face.draw(&mut frame, &view(&there, &fonts, 200));
        let _ = face.commands();
        // The host loses its player. The pages shut at once and the bar
        // fades from where it stood.
        face.draw(&mut frame, &view(&gone, &fonts, 1000));
        assert!(!face.sheet_open && !face.themes.open, "shut at once");
        assert!(!face.presence().visible());
        let half = face.presence().alpha(1000 + FADE_MS / 2);
        assert!(half > 0 && half < 255, "on its way out: {half}");
        assert_eq!(face.presence().alpha(1000 + FADE_MS), 0);
        // Hours on, nothing brought it: not the look, not a touch.
        for now in (2000..30_000).step_by(1000) {
            face.draw(&mut frame, &view(&gone, &fonts, now));
        }
        assert!(!face.pointer(
            PointerKind::Down,
            more.0,
            more.1,
            &view(&gone, &fonts, 30_000)
        ));
        assert!(!face.pointer(
            PointerKind::Up,
            more.0,
            more.1,
            &view(&gone, &fonts, 30_050)
        ));
        assert_eq!(face.presence().alpha(31_000), 0);
        assert!(face.commands().is_empty());
        // The player is back and stands still: the bar comes by itself.
        face.draw(&mut frame, &view(&there, &fonts, 40_000));
        assert!(face.presence().visible());
        assert_eq!(face.presence().alpha(40_000 + FADE_MS), 255);
        // And takes a touch again.
        assert!(face.pointer(
            PointerKind::Down,
            more.0,
            more.1,
            &view(&there, &fonts, 41_000)
        ));
        assert!(face.pointer(
            PointerKind::Up,
            more.0,
            more.1,
            &view(&there, &fonts, 41_050)
        ));
        assert!(face.sheet_open);

        // A player that comes back playing: the bar waits for a touch, as
        // it does while music plays.
        let mut face = Face::new();
        let playing = input("play");
        face.draw(&mut frame, &view(&gone, &fonts, 0));
        face.draw(&mut frame, &view(&gone, &fonts, 5000));
        face.draw(&mut frame, &view(&playing, &fonts, 6000));
        face.draw(&mut frame, &view(&playing, &fonts, 12_000));
        assert!(!face.presence().visible(), "playing: no bar until a touch");
        face.pointer(PointerKind::Down, 384, 300, &view(&playing, &fonts, 12_000));
        face.pointer(PointerKind::Up, 384, 300, &view(&playing, &fonts, 12_050));
        assert!(face.presence().visible(), "a touch brings it, as ever");
    }

    #[test]
    fn the_mark_of_a_player_away_stands_in_the_bars_last_cell_and_nowhere_else() {
        let fonts = Fonts::default();
        // A look whose bar leaves the idle screen, so that with the player
        // there and with it away the bar is gone alike; a clock that says
        // the same whatever the hour.
        let look = settings(&[
            ("buttons.idle", "leave"),
            ("clock.format", "standing"),
            ("date.show", "off"),
        ]);
        let there = input("stop");
        let gone = away("stop");
        let draw = |input: &Input| {
            let mut face = Face::new();
            let mut frame = blank();
            for now in [0, 3000, 6000] {
                frame = blank();
                face.draw(&mut frame, &looked(input, &fonts, &look, now));
            }
            assert_eq!(face.presence().alpha(6000), 0, "the bar is gone");
            frame
        };
        let (with, without) = (draw(&gone), draw(&there));
        let (l, t, r, d) = differing(&with, &without).expect("the mark is drawn");
        let bar = Bar::for_picture(1280, 720, 1.0);
        let (x, y, w, h) = bar.button_rect(BUTTONS.len() - 1);
        assert!(
            l >= x && t >= y && r < x + w as i32 && d < y + h as i32,
            "the mark {l},{t} to {r},{d} lies within the bar's last cell {x},{y} {w}x{h}"
        );
        // In the middle of the cell, at the size of a button's icon: half
        // the bar's height, and a fifth more for a glyph that draws out to
        // the edge of Lucide's grid, as this one does.
        let size = (h / 2) as i32 * 6 / 5;
        assert!(
            r - l < size && d - t < size,
            "no larger than a button's icon of {size}: {l},{t} to {r},{d}"
        );
        assert!(
            r - l > size / 2 && d - t > size / 2,
            "and not a speck: {l},{t} to {r},{d}"
        );
        let (cx, cy) = ((l + r) / 2, (t + d) / 2);
        assert!((cx - (x + w as i32 / 2)).abs() <= 2 && (cy - (y + h as i32 / 2)).abs() <= 2);
    }

    #[test]
    fn the_mark_is_a_drawing_like_any_other_new_once_and_then_the_same() {
        let fonts = Fonts::default();
        // A look with nothing on its idle screen: with the player there
        // the face covers nothing once its bar has left.
        let look = settings(&[
            ("buttons.idle", "leave"),
            ("clock.show", "off"),
            ("date.show", "off"),
        ]);
        let there = input("stop");
        let gone = away("stop");
        let here = |now_ms| looked(&there, &fonts, &look, now_ms);
        let lost = |now_ms| looked(&gone, &fonts, &look, now_ms);
        let mut frame = blank();
        let mut face = Face::new();
        face.draw(&mut frame, &here(0));
        face.draw(&mut frame, &here(3000));
        assert_eq!(face.covers(&here(6000)), Cover::Nothing);
        // The player goes: the mark is something to draw, once.
        assert_eq!(face.covers(&lost(7000)), Cover::New);
        assert!(face.draw(&mut frame, &lost(7000)));
        assert_eq!(face.covers(&lost(7016)), Cover::Same);
        assert_eq!(face.covers(&lost(600_000)), Cover::Same);
        // And back: nothing again.
        assert_eq!(face.covers(&here(601_000)), Cover::Nothing);

        // Where the look's guard moves the idle pieces, the mark moves
        // with them: another place is another drawing.
        let guarded = settings(&[
            ("buttons.idle", "leave"),
            ("clock.show", "off"),
            ("date.show", "off"),
            ("idle.guard", "on"),
            ("idle.guard.px", "8"),
            ("idle.guard.every", "1"),
        ]);
        let at = |now_ms| View {
            settings: &guarded,
            ..view(&gone, &fonts, now_ms)
        };
        let mut face = Face::new();
        face.draw(&mut frame, &at(0));
        let theme = &face.tokens(&at(0)).theme;
        let places: std::collections::BTreeSet<_> = (0..30u64)
            .map(|minute| away_mark_rect(&at(minute * 60_000), theme))
            .collect();
        assert!(
            places.len() > 10,
            "it does not stand still: {}",
            places.len()
        );
        let home = Bar::for_picture(1280, 720, 1.0).button_rect(BUTTONS.len() - 1);
        for (x, y, w, h) in &places {
            assert!((x - home.0).abs() <= 8 && (y - home.1).abs() <= 8);
            assert_eq!((*w, *h), (home.2, home.3));
        }
        let (a, b) = (0, 60_000);
        assert_ne!(
            away_mark_rect(&at(a), theme),
            away_mark_rect(&at(b), theme),
            "the first two steps are two places, for the check below"
        );
        assert!(face.draw(&mut frame, &at(a)));
        assert_eq!(face.covers(&at(a + 16)), Cover::Same);
        assert_eq!(face.covers(&at(b)), Cover::New, "moved by the guard");
    }

    #[test]
    fn a_screen_gone_black_shows_no_mark_and_a_touch_wakes_it_with_the_player_away() {
        let fonts = Fonts::default();
        let look = settings(&[("idle.off", "1")]);
        let gone = away("stop");
        let at = |now_ms| View {
            settings: &look,
            ..view(&gone, &fonts, now_ms)
        };
        let mut frame = blank();
        let mut face = Face::new();
        face.draw(&mut frame, &at(0));
        // Well past the look's minute and its fade: black, all of it.
        for now in [30_000, 61_000, 90_000, 120_000] {
            frame = blank();
            face.draw(&mut frame, &at(now));
        }
        assert!(
            frame.rgba.chunks(4).all(|p| p == [0, 0, 0, 255]),
            "black, and no mark on it"
        );
        // A touch is the wake and nothing else, as with a player.
        assert!(face.pointer(PointerKind::Down, 640, 360, &at(121_000)));
        assert!(face.pointer(PointerKind::Up, 640, 360, &at(121_050)));
        frame = blank();
        face.draw(&mut frame, &at(125_000));
        assert!(
            frame.rgba.chunks(4).any(|p| p != [0, 0, 0, 255]),
            "awake: the idle screen and the mark"
        );
        assert!(face.commands().is_empty());
    }

    #[test]
    fn play_heres_cell_shows_where_the_host_plays_the_sound_here() {
        // A remote display with an audio output says so (`here`), and the
        // player serves the sound: the cell beside Mute is the tile, and a
        // tap starts the sound as it opens the page.
        let mut input = input("play");
        input.play_here.served = true;
        input.play_here.here = true;
        input.play_here.gain = 70;
        let fonts = Fonts::default();
        let mut frame = blank();
        let mut face = Face::new();
        face.draw(&mut frame, &view(&input, &fonts, 0));
        assert!(play_here_shown(&view(&input, &fonts, 0)));
        assert!(face.pointer(PointerKind::Down, 1200, 700, &view(&input, &fonts, 1000)));
        assert!(face.pointer(PointerKind::Up, 1200, 700, &view(&input, &fonts, 1050)));
        assert!(face.sheet_open());
        assert!(face.pointer(PointerKind::Down, 1200, 500, &view(&input, &fonts, 2000)));
        assert!(face.pointer(PointerKind::Up, 1200, 500, &view(&input, &fonts, 2050)));
        assert!(face.play_here.open, "the page opens on a host that plays");
        let sent = face.commands();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].name, "play-here");
        assert_eq!(
            sent[0].value,
            Some(serde_json::json!({ "on": true, "gain": 70 }))
        );
        // The player's switch off takes the cell away and shuts the page.
        input.play_here.served = false;
        face.draw(&mut frame, &view(&input, &fonts, 3000));
        assert!(!play_here_shown(&view(&input, &fonts, 3000)));
        assert!(!face.play_here.open);
    }

    #[test]
    fn play_heres_cell_is_empty_where_the_host_cannot_play_and_takes_no_tap() {
        // A native host (this test): the player may serve the sound, the
        // face still offers nothing, since the display plays it already or
        // a remote has no player for it yet.
        let mut input = input("pause");
        input.play_here.served = true;
        let fonts = Fonts::default();
        let mut frame = blank();
        let mut face = Face::new();
        face.draw(&mut frame, &view(&input, &fonts, 0));
        assert!(!play_here_shown(&view(&input, &fonts, 0)));
        assert!(face.pointer(PointerKind::Down, 1200, 700, &view(&input, &fonts, 1000)));
        assert!(face.pointer(PointerKind::Up, 1200, 700, &view(&input, &fonts, 1050)));
        assert!(face.sheet_open());
        // The cell beside Mute: a press and a lift there open no page and send nothing.
        assert!(face.pointer(PointerKind::Down, 1200, 500, &view(&input, &fonts, 2000)));
        assert!(face.pointer(PointerKind::Up, 1200, 500, &view(&input, &fonts, 2050)));
        assert!(!face.play_here.open, "no page on a host that cannot play");
        assert!(face.commands().is_empty());
        assert!(
            face.sheet_open(),
            "the sheet stays as for any tap that did nothing"
        );
        // The power tile moved up beside Themes: a tap there opens its page.
        assert!(face.pointer(PointerKind::Down, 1200, 420, &view(&input, &fonts, 3000)));
        assert!(face.pointer(PointerKind::Up, 1200, 420, &view(&input, &fonts, 3050)));
        assert!(
            face.power.open,
            "the power page from the themes row's last cell"
        );
        assert!(!face.sheet_open());
        // The page the host would see: opened by hand, its asks are the
        // host's and never the player's, and the host's word lights the tile.
        face.power.close();
        face.play_here.open(4000);
        face.play_here.set(false, 60);
        let shape = face.tokens(&view(&input, &fonts, 4000)).theme.lists_shape;
        let panel = lists::Panel::place(shape, 1280, 720, 72, 1.0);
        let m = lists::Measure::at(1.0);
        let (x, y, w, h) = face.play_here.card(&panel, &m);
        let (cx, cy) = (x + w as i32 / 2, y + h as i32 / 2);
        assert!(face.pointer(PointerKind::Down, cx, cy, &view(&input, &fonts, 4100)));
        assert!(face.pointer(PointerKind::Up, cx, cy, &view(&input, &fonts, 4150)));
        let sent = face.commands();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].name, "play-here");
        assert_eq!(
            sent[0].value,
            Some(serde_json::json!({ "on": true, "gain": 60 }))
        );
        input.play_here.on = true;
        face.draw(&mut frame, &view(&input, &fonts, 5000));
        assert!(face.play_here.on, "the host's word reached the page");
        assert!(tile_lit(
            Tile::PlayHere,
            &input.metadata,
            input.play_here.on
        ));
        // The frame drawn on this host shut the page, since it cannot play
        // (the page's own linger is the page's own test); the sound, the
        // host's, was not touched.
        assert!(
            !face.play_here.open,
            "no page stays on a host that cannot play"
        );
        assert!(input.play_here.on);
    }

    #[test]
    fn more_opens_the_sheet_a_tile_acts_and_a_tap_outside_shuts_it() {
        let input = input("pause");
        let fonts = Fonts::default();
        let mut frame = blank();
        let mut face = Face::new();
        face.draw(&mut frame, &view(&input, &fonts, 0));
        // A tile's place does nothing while the sheet is shut: it is the theme's.
        assert!(!face.pointer(PointerKind::Down, 960, 600, &view(&input, &fonts, 100)));
        assert!(!face.pointer(PointerKind::Up, 960, 600, &view(&input, &fonts, 150)));
        assert!(face.commands().is_empty());
        // More opens it.
        assert!(face.pointer(PointerKind::Down, 1200, 700, &view(&input, &fonts, 1000)));
        assert!(face.pointer(PointerKind::Up, 1200, 700, &view(&input, &fonts, 1050)));
        assert!(face.sheet_open());
        assert!(face.commands().is_empty(), "opening sends nothing");
        // Random, pressed and released in place, turns over.
        assert!(face.pointer(PointerKind::Down, 750, 500, &view(&input, &fonts, 2000)));
        assert!(face.pointer(PointerKind::Up, 750, 500, &view(&input, &fonts, 2050)));
        let sent = face.commands();
        assert_eq!(sent.len(), 1);
        assert_eq!(
            (sent[0].name.as_str(), sent[0].value.clone()),
            ("random", Some(serde_json::json!(true)))
        );
        assert!(face.sheet_open(), "the sheet stays for the next tile");
        // A press that slides off its tile sends nothing.
        assert!(face.pointer(PointerKind::Down, 960, 500, &view(&input, &fonts, 3000)));
        assert!(face.pointer(PointerKind::Up, 700, 500, &view(&input, &fonts, 3050)));
        assert!(face.commands().is_empty());
        // The heart, pressed and released in place, makes the track a favourite.
        assert!(face.pointer(PointerKind::Down, 500, 600, &view(&input, &fonts, 3500)));
        assert!(face.pointer(PointerKind::Up, 500, 600, &view(&input, &fonts, 3550)));
        let sent = face.commands();
        assert_eq!(sent.len(), 1);
        assert_eq!(
            (sent[0].name.as_str(), sent[0].value.clone()),
            ("favourite", Some(serde_json::json!(true)))
        );
        // A tap beside the sheet shuts it and is the face's own: the theme
        // under it does not act.
        assert!(face.pointer(PointerKind::Down, 100, 300, &view(&input, &fonts, 4000)));
        assert!(face.pointer(PointerKind::Move, 102, 300, &view(&input, &fonts, 4020)));
        assert!(face.pointer(PointerKind::Up, 102, 300, &view(&input, &fonts, 4050)));
        assert!(!face.sheet_open());
        assert!(face.presence().visible(), "the bar stays");
        // The next tap there is the theme's again.
        assert!(!face.pointer(PointerKind::Down, 100, 300, &view(&input, &fonts, 5000)));
        assert!(!face.pointer(PointerKind::Up, 100, 300, &view(&input, &fonts, 5050)));
    }

    #[test]
    fn the_sheet_leaves_with_the_bar() {
        let input = input("play");
        let fonts = Fonts::default();
        let mut frame = blank();
        let mut face = Face::new();
        face.draw(&mut frame, &view(&input, &fonts, 0));
        assert!(face.pointer(PointerKind::Down, 1200, 700, &view(&input, &fonts, 500)));
        assert!(face.pointer(PointerKind::Up, 1200, 700, &view(&input, &fonts, 550)));
        assert!(face.sheet_open());
        face.draw(&mut frame, &view(&input, &fonts, 550 + LINGER_MS - 1));
        assert!(face.sheet_open(), "open while the bar lingers");
        face.draw(&mut frame, &view(&input, &fonts, 550 + LINGER_MS));
        face.draw(&mut frame, &view(&input, &fonts, 550 + LINGER_MS + FADE_MS));
        assert!(!face.presence().visible());
        assert!(!face.sheet_open(), "gone with the bar");
        // The bar brought back comes without the sheet.
        face.pointer(PointerKind::Down, 300, 300, &view(&input, &fonts, 20_000));
        face.pointer(PointerKind::Up, 300, 300, &view(&input, &fonts, 20_050));
        assert!(face.presence().visible() && !face.sheet_open());
    }

    #[test]
    fn a_finger_resting_on_volume_down_mutes_once_and_steps_nothing() {
        let input = input("pause");
        let fonts = Fonts::default();
        let mut frame = blank();
        let mut face = Face::new();
        face.draw(&mut frame, &view(&input, &fonts, 0));
        assert!(face.pointer(PointerKind::Down, 700, 700, &view(&input, &fonts, 1000)));
        face.draw(&mut frame, &view(&input, &fonts, 1000 + HOLD_MS - 1));
        assert!(face.pending().is_empty(), "not yet");
        face.draw(&mut frame, &view(&input, &fonts, 1000 + HOLD_MS));
        face.draw(&mut frame, &view(&input, &fonts, 1000 + HOLD_MS + 400));
        assert!(face.pointer(PointerKind::Up, 700, 700, &view(&input, &fonts, 2100)));
        let sent = face.commands();
        assert_eq!(sent.len(), 1, "muted once, and no step on the lift");
        assert_eq!(
            (sent[0].name.as_str(), sent[0].value.clone()),
            ("volume", Some(serde_json::json!("mute")))
        );
        // A short press steps as before.
        assert!(face.pointer(PointerKind::Down, 700, 700, &view(&input, &fonts, 3000)));
        assert!(face.pointer(PointerKind::Up, 700, 700, &view(&input, &fonts, 3100)));
        let sent = face.commands();
        assert_eq!(
            (sent[0].name.as_str(), sent[0].value.clone()),
            ("volume", Some(serde_json::json!(45)))
        );
        // On a muted player the rest unmutes, and so does a short press.
        let mut muted = input.clone();
        muted.metadata.mute = true;
        assert!(face.pointer(PointerKind::Down, 700, 700, &view(&muted, &fonts, 5000)));
        face.draw(&mut frame, &view(&muted, &fonts, 5000 + HOLD_MS));
        assert!(face.pointer(PointerKind::Up, 700, 700, &view(&muted, &fonts, 5900)));
        assert!(face.pointer(PointerKind::Down, 700, 700, &view(&muted, &fonts, 7000)));
        assert!(face.pointer(PointerKind::Up, 700, 700, &view(&muted, &fonts, 7100)));
        let sent = face.commands();
        assert_eq!(sent.len(), 2);
        for command in sent {
            assert_eq!(
                (command.name.as_str(), command.value),
                ("volume", Some(serde_json::json!("unmute")))
            );
        }
    }

    #[test]
    fn the_buttons_and_tiles_wear_the_players_state() {
        let mut meta = Metadata::default();
        assert_eq!(button_icon(Button::Toggle, &meta), Icon::Play);
        assert_eq!(button_icon(Button::VolumeDown, &meta), Icon::Minus);
        assert_eq!(tile_icon(Tile::Repeat, &meta), Icon::Repeat);
        assert_eq!(tile_icon(Tile::Random, &meta), Icon::Shuffle);
        assert_eq!(tile_icon(Tile::Mute, &meta), Icon::Speaker);
        meta.status = "play".to_string();
        meta.mute = true;
        meta.repeat = true;
        assert_eq!(button_icon(Button::Toggle, &meta), Icon::Pause);
        assert_eq!(button_icon(Button::VolumeDown, &meta), Icon::Muted);
        assert_eq!(button_icon(Button::VolumeUp, &meta), Icon::Plus);
        assert_eq!(tile_icon(Tile::Repeat, &meta), Icon::Repeat);
        assert_eq!(tile_icon(Tile::Mute, &meta), Icon::Muted);
        meta.repeat_single = true;
        assert_eq!(tile_icon(Tile::Repeat, &meta), Icon::RepeatOne);
    }

    #[test]
    fn the_bar_and_the_sheet_draw_and_the_icons_are_rastered_once_a_size() {
        let mut input = input("pause");
        input.metadata.mute = true;
        let fonts = Fonts::default();
        let mut frame = blank();
        let mut face = Face::new();
        face.sheet_open = true;
        assert!(face.draw(&mut frame, &view(&input, &fonts, 0)));
        let pixel = |frame: &Frame, x: usize, y: usize| frame.rgba[(y * 1280 + x) * 4 + 3];
        assert_ne!(pixel(&frame, 100, 700), 0, "the bar");
        assert_ne!(pixel(&frame, 960, 600), 0, "the sheet above its right end");
        assert_eq!(pixel(&frame, 100, 600), 0, "nothing beside the sheet");
        assert_eq!(face.icons.as_ref().map(|set| set.size()), Some(36));
        let first = face
            .icons
            .as_ref()
            .map(|set| set.get(Icon::Play).rgba.as_ptr());
        face.draw(&mut frame, &view(&input, &fonts, 16));
        let again = face
            .icons
            .as_ref()
            .map(|set| set.get(Icon::Play).rgba.as_ptr());
        assert_eq!(first, again, "the same raster on the next frame");
        let mut car = view(&input, &fonts, 32);
        car.scale = 2.0;
        face.draw(&mut frame, &car);
        assert_eq!(face.icons.as_ref().map(|set| set.size()), Some(72));
    }

    #[test]
    fn the_users_settings_reach_what_is_drawn_and_what_is_touched() {
        let input = input("pause");
        let fonts = Fonts::default();
        let mut frame = blank();
        let mut face = Face::new();
        // A bar twice as tall, in a red glass, with the buttons in yellow.
        let set = settings(&[
            ("measure.bar", "144"),
            ("colours.tint", "#400000"),
            ("glass.bar", "1"),
            ("buttons.ink", "#ffff00"),
        ]);
        let mut v = view(&input, &fonts, 0);
        v.settings = &set;
        assert!(face.draw(&mut frame, &v));
        let at = |frame: &Frame, x: usize, y: usize| {
            let i = (y * 1280 + x) * 4;
            [
                frame.rgba[i],
                frame.rgba[i + 1],
                frame.rgba[i + 2],
                frame.rgba[i + 3],
            ]
        };
        assert_eq!(
            at(&frame, 5, 600),
            [0x40, 0, 0, 255],
            "the glass is the user's, and reaches up to 576"
        );
        assert_eq!(at(&frame, 5, 570)[3], 0, "and no further");
        // Play's middle is inside its triangle: the buttons' own ink.
        let play = at(&frame, 213 + 106 + 4, 576 + 72);
        assert_eq!(
            [play[0], play[1], play[2]],
            [255, 255, 0],
            "the icon wears the buttons' ink"
        );
        // A touch where the taller bar is, is the bar's.
        assert!(face.pointer(PointerKind::Down, 320, 600, &v));
        assert!(face.pointer(PointerKind::Up, 320, 600, &v));
        assert_eq!(face.commands()[0].name, "toggle");
    }

    #[test]
    fn what_is_lit_wears_the_accent() {
        let mut input = input("pause");
        input.metadata.random = true;
        let fonts = Fonts::default();
        let mut frame = blank();
        let mut face = Face::new();
        face.sheet_open = true;
        let set = settings(&[
            ("colours.accent", "#00ff00"),
            ("colours.tint", "#000000"),
            ("glass.sheet", "1"),
        ]);
        let mut v = view(&input, &fonts, 0);
        v.settings = &set;
        face.draw(&mut frame, &v);
        let at = |x: usize, y: usize| {
            let i = (y * 1280 + x) * 4;
            [frame.rgba[i], frame.rgba[i + 1], frame.rgba[i + 2]]
        };
        // The random tile is lit: an accent wash on the black glass; repeat is not.
        let lit = at(700, 480);
        assert!(
            lit[1] > 30 && lit[0] == 0 && lit[2] == 0,
            "a green wash: {lit:?}"
        );
        assert_eq!(at(450, 480), [0, 0, 0], "an unlit tile is plain glass");
    }

    #[test]
    fn a_theme_is_one_folders_text_and_nothing_else() {
        let base = Path::new("/data/faces");
        assert_eq!(
            theme_file(base, "Midnight"),
            Some(PathBuf::from("/data/faces/Midnight/face.txt"))
        );
        assert_eq!(
            theme_file(base, " Warm Glow "),
            Some(PathBuf::from("/data/faces/Warm Glow/face.txt"))
        );
        for bad in ["", "..", ".hidden", "a/b", "../../etc", "a\\b"] {
            assert_eq!(theme_file(base, bad), None, "{bad:?} is no theme");
        }
    }

    #[test]
    fn a_picture_standing_still_under_the_glass_is_frosted_once() {
        let mut frame = blank();
        for (i, px) in frame.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let v = if (i / 16) % 2 == 0 { 255 } else { 0 };
            px.copy_from_slice(&[v, v, v, 255]);
        }
        let clear = frame.rgba.clone();
        let mut frost = Frost::default();
        frost.apply(&mut frame, 0, 648, 1280, 72, 255);
        let band = |f: &Frame| f.rgba[648 * 1280 * 4..].to_vec();
        let frosted = band(&frame);
        assert_ne!(
            frosted,
            clear[648 * 1280 * 4..].to_vec(),
            "the stripes are blurred"
        );
        assert!(
            frosted
                .as_chunks::<4>()
                .0
                .iter()
                .all(|px| px[0] > 60 && px[0] < 200),
            "into greys"
        );
        assert_eq!(
            frame.rgba[..648 * 1280 * 4],
            clear[..648 * 1280 * 4],
            "and nothing above the band is touched"
        );
        // The same picture again: the band held is used, the same pixels land.
        let held = frost.held[0].2.as_ptr();
        frame.rgba.copy_from_slice(&clear);
        frost.apply(&mut frame, 0, 648, 1280, 72, 255);
        assert_eq!(frost.held[0].2.as_ptr(), held, "not frosted again");
        assert_eq!(band(&frame), frosted);
        // The picture moves under the glass: frosted afresh.
        frame.rgba.copy_from_slice(&clear);
        for px in frame.rgba[700 * 1280 * 4..701 * 1280 * 4]
            .as_chunks_mut::<4>()
            .0
        {
            px.copy_from_slice(&[255, 0, 0, 255]);
        }
        frost.apply(&mut frame, 0, 648, 1280, 72, 255);
        assert_ne!(band(&frame), frosted);
        // Half way through a fade the glass is half frosted.
        frame.rgba.copy_from_slice(&clear);
        frost.apply(&mut frame, 0, 648, 1280, 72, 0);
        assert_eq!(frame.rgba, clear, "none of the way is nothing");
    }

    #[test]
    fn the_look_follows_the_track_and_a_fixed_theme_reads_no_cover() {
        let mut track = TrackLook::default();
        let theme = Theme::default();
        assert!(
            !track.follow(&theme, ""),
            "no cover: the neutral look stands"
        );
        assert_eq!(track.look, look::NEUTRAL);
        // A cover that is not a picture: asked for off the frame's path, and
        // neutral when the answer is in, which may be at once or some frames on.
        assert!(
            !track.follow(&theme, "/nonexistent/cover.jpg"),
            "neutral before, neutral after: no change"
        );
        assert_eq!(track.cover.as_deref(), Some("/nonexistent/cover.jpg"));
        for _ in 0..400 {
            if track.pending.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            assert!(!track.follow(&theme, "/nonexistent/cover.jpg"));
        }
        assert!(track.pending.is_none(), "the answer came");
        assert_eq!(track.look, look::NEUTRAL);
        // A theme that fixes both colours never asks for the cover.
        let mut fixed = Theme::default();
        fixed.apply(&settings(&[
            ("colours.tint", "#102030"),
            ("colours.accent", "#ff8800"),
        ]));
        let mut track = TrackLook::default();
        assert!(
            track.follow(&fixed, "/any/cover.jpg"),
            "the look changed to the theme's"
        );
        assert!(track.pending.is_none());
        assert_eq!(
            track.look,
            Look {
                tint: [16, 32, 48],
                accent: [255, 136, 0]
            }
        );
    }

    #[test]
    fn a_time_and_a_date_are_set_in_the_pattern_given() {
        let tm: &Wall = &A_THURSDAY;
        assert_eq!(format_time("%H:%M", tm), "13:05");
        assert_eq!(format_time("%H:%M:%S", tm), "13:05:09");
        assert_eq!(format_time("%-I:%M %p", tm), "1:05 PM");
        assert_eq!(format_time("%A %-d %B", tm), "Thursday 1 October");
        assert_eq!(format_time("%a %-d %b %Y", tm), "Thu 1 Oct 2026");
        assert_eq!(format_time("%d/%m/%Y", tm), "01/10/2026");
        assert_eq!(format_time("%m/%d/%Y", tm), "10/01/2026");
        assert_eq!(format_time("%Y-%m-%d", tm), "2026-10-01");
        assert_eq!(
            format_time("%B %-d, %A", tm),
            "October 1, Thursday",
            "any order"
        );
        assert_eq!(format_time("", tm), "");
        assert_eq!(
            format_time("a\0b", tm),
            "",
            "a pattern with a nul in it is no pattern"
        );
        let midnight = Wall::at(1_790_856_309_000 - 13 * 3_600_000, 60, "BST");
        assert_eq!(format_time("%-I:%M %p", &midnight), "12:05 AM");
    }

    #[test]
    fn the_frost_takes_the_part_of_a_band_that_lies_on_the_picture() {
        let mut frame = Frame {
            blend: Default::default(),
            width: 64,
            height: 32,
            rgba: vec![128; 64 * 32 * 4],
        };
        let mut frost = Frost::default();
        // A band that starts left of the picture and ends right of it, and
        // one that starts above it: neither reaches past the picture.
        frost.apply(&mut frame, -10, 4, 100, 8, 255);
        frost.apply(&mut frame, -10, -4, 30, 16, 255);
        frost.apply(&mut frame, 60, 28, 30, 30, 255);
        let rects: Vec<(u32, u32, u32, u32)> = frost.held.iter().map(|(r, _, _)| *r).collect();
        assert_eq!(
            rects,
            vec![(0, 4, 64, 8), (0, 0, 20, 12)],
            "the third is too small to frost"
        );
    }

    #[test]
    fn a_glass_gives_its_room_to_words_wanted_larger() {
        // A 1280 wide picture, the room designed 28, the least 6.
        assert_eq!(
            pad_about(1280, 600, 28, 6),
            28,
            "room to spare: as designed"
        );
        assert_eq!(
            pad_about(1280, 1224, 28, 6),
            28,
            "exactly the room designed"
        );
        assert_eq!(
            pad_about(1280, 1240, 28, 6),
            20,
            "the words take some of it"
        );
        assert_eq!(
            pad_about(1280, 1268, 28, 6),
            6,
            "the words fill the width: the least"
        );
        assert_eq!(pad_about(1280, 1280, 28, 6), 6, "never under the least");
        assert_eq!(pad_about(1280, 2000, 28, 6), 6);
        assert_eq!(
            pad_about(100, 10, 4, 6),
            4,
            "a room designed under the least stays as designed"
        );
    }

    #[test]
    fn a_line_is_set_as_large_as_wanted_or_as_fits() {
        assert_eq!(
            fitted_size(288, (700, 340), (1184, 360)),
            288,
            "it fits: as wanted"
        );
        assert_eq!(
            fitted_size(288, (1900, 340), (1184, 360)),
            179,
            "too wide: smaller by as much"
        );
        assert_eq!(
            fitted_size(288, (700, 340), (1184, 170)),
            144,
            "too tall: smaller by as much"
        );
        assert_eq!(
            fitted_size(288, (1900, 340), (1184, 100)),
            84,
            "the tighter of the two decides"
        );
        assert_eq!(
            fitted_size(40, (4000, 40), (100, 100)),
            12,
            "never under twelve pixels"
        );
    }

    #[test]
    fn the_grid_is_three_by_three_above_the_bar_and_the_clock_takes_a_block_of_it() {
        // 1280 by 720 with a bar of 72: thirds of 1280 across, of 648 down.
        let grid = Grid::new((1280, 720), 72);
        assert_eq!(grid.xs, [0, 427, 853, 1280]);
        assert_eq!(grid.ys, [0, 216, 432, 648]);
        let on = |text: &str| grid.area(theme::cells(text).unwrap());
        assert_eq!(on("middle right"), (853, 216, 427, 216), "one cell");
        assert_eq!(
            on("middle left-right"),
            (0, 216, 1280, 216),
            "a row: the flip clock's"
        );
        assert_eq!(
            on("middle-bottom centre-right"),
            (427, 216, 853, 432),
            "four cells: the dial's"
        );
        assert_eq!(
            on("top-bottom left-right"),
            (0, 0, 1280, 648),
            "all nine, the bar left out"
        );
    }

    #[test]
    fn the_clock_is_aligned_inside_what_it_occupies() {
        let area = (400, 200, 600, 300);
        let at = |text: &str| aligned(area, (200, 100), theme::align(text).unwrap(), (20, 10));
        assert_eq!(at(""), (600, 300), "in the middle unless said");
        assert_eq!(
            at("left top"),
            (420, 210),
            "a margin from the sides it is aligned to"
        );
        assert_eq!(at("right bottom"), (780, 390));
        assert_eq!(at("left"), (420, 300));
        assert_eq!(at("bottom"), (600, 390));
        // Larger than its cells and in the middle: over the edges by as
        // much on either side; aligned to a side, past that side, so that
        // "left" moves it left and "top" up.
        assert_eq!(
            aligned(area, (800, 100), Align::default(), (20, 10)),
            (300, 300)
        );
        let big = |text: &str| aligned(area, (800, 400), theme::align(text).unwrap(), (20, 10));
        assert_eq!(
            big("left top"),
            (180, 90),
            "its right edge and its foot the margin from the cells'"
        );
        assert_eq!(
            big("right bottom"),
            (420, 210),
            "its left edge and its top the margin from the cells'"
        );
        assert_eq!(big(""), (300, 150), "in the middle, over both sides alike");
        assert!(
            big("left").0 < big("").0 && big("right").0 > big("").0,
            "left of the middle, right of it"
        );
        assert!(
            big("top").1 < big("").1 && big("bottom").1 > big("").1,
            "above the middle, below it"
        );
    }

    #[test]
    fn a_date_on_the_grid_leaves_the_clock_the_middle_and_shares_a_glass_with_it() {
        let fonts = Fonts::default();
        let stopped = input("stop");
        let ink = |frame: &Frame, (x, y, w, h): (i32, i32, u32, u32)| {
            let mut inked = 0;
            for row in y.max(0) as u32..(y.max(0) as u32 + h).min(frame.height) {
                for column in x.max(0) as u32..(x.max(0) as u32 + w).min(frame.width) {
                    if frame.rgba[((row * frame.width + column) * 4 + 3) as usize] > 0 {
                        inked += 1;
                    }
                }
            }
            inked
        };
        let drawn = |pairs: &[(&str, &str)]| {
            let set = settings(pairs);
            let mut v = view(&stopped, &fonts, 0);
            v.settings = &set;
            let mut frame = blank();
            Face::new().draw(&mut frame, &v);
            frame
        };
        let dial = [
            ("clock.face", "dial"),
            ("glass.frost", "off"),
            ("date.show", "on"),
        ];
        // With no font to set the date in, the clock stands as a clock
        // alone does; a date on the grid leaves it there too.
        let alone = drawn(&[dial[0], dial[1]]);
        let on_grid = drawn(&[dial[0], dial[1], dial[2], ("date.place", "top right")]);
        let upper = (427, 0, 426, 200);
        assert_eq!(
            ink(&on_grid, upper),
            ink(&alone, upper),
            "on the grid the date leaves the clock where a clock alone stands"
        );
        // With no font the date sets no type; the clock on the same cells
        // still stands in them, and nothing is drawn where neither is.
        let shared = drawn(&[
            dial[0],
            dial[1],
            dial[2],
            ("clock.place", "bottom left"),
            ("date.place", "bottom left"),
        ]);
        assert!(
            ink(&shared, (0, 432, 427, 216)) > 2000,
            "the clock in the shared cell"
        );
        assert_eq!(
            ink(&shared, (427, 0, 853, 432)),
            0,
            "and nothing elsewhere above the bar"
        );
    }

    #[test]
    fn a_clock_on_the_grid_stands_in_its_cells_and_off_it_nothing_moves() {
        let fonts = Fonts::default();
        let stopped = input("stop");
        let ink = |frame: &Frame, (x, y, w, h): (i32, i32, u32, u32)| {
            let mut inked = 0;
            for row in y.max(0) as u32..(y.max(0) as u32 + h).min(frame.height) {
                for column in x.max(0) as u32..(x.max(0) as u32 + w).min(frame.width) {
                    if frame.rgba[((row * frame.width + column) * 4 + 3) as usize] > 0 {
                        inked += 1;
                    }
                }
            }
            inked
        };
        let drawn = |pairs: &[(&str, &str)]| {
            let set = settings(pairs);
            let mut v = view(&stopped, &fonts, 0);
            v.settings = &set;
            let mut frame = blank();
            Face::new().draw(&mut frame, &v);
            frame
        };
        // A dial, so there is something to see with no font to set type in.
        let dial = [("clock.face", "dial"), ("glass.frost", "off")];
        let before = drawn(&dial);
        let placed = drawn(&[dial[0], dial[1], ("clock.place", "top left")]);
        assert!(
            ink(&placed, (0, 0, 427, 216)) > 2000,
            "the dial stands in the top left cell"
        );
        assert_eq!(
            ink(&placed, (427, 0, 853, 648)) + ink(&placed, (0, 216, 427, 432)),
            0,
            "and nowhere else above the bar"
        );
        assert!(
            ink(&before, (427, 216, 426, 216)) > 2000,
            "with no place it is in the middle, as before the grid"
        );
        assert_eq!(
            drawn(&[dial[0], dial[1], ("clock.place", "")]).rgba,
            before.rgba,
            "an empty place: as it was, to the pixel"
        );
        // A size the user set is the user's: larger than its cell, the dial
        // runs over the cell's edges, as it would over the screen's.
        let large = drawn(&[
            dial[0],
            dial[1],
            ("clock.place", "top left"),
            ("measure.clock", "400"),
        ]);
        assert!(
            ink(&large, (427, 0, 853, 648)) + ink(&large, (0, 216, 427, 432)) > 2000,
            "ink outside the cell"
        );
        // The date placed with a clock that is on the grid has the middle to itself.
        let with_date = drawn(&[
            dial[0],
            dial[1],
            ("clock.place", "top left"),
            ("date.show", "on"),
            ("date.place", "below"),
        ]);
        assert!(
            ink(&with_date, (0, 0, 427, 216)) > 2000,
            "the dial where it was placed"
        );
        // No margin: the glass stands in the corner of its cell.
        let corner = drawn(&[
            dial[0],
            dial[1],
            ("clock.place", "top right"),
            ("clock.align", "right top"),
            ("clock.margin", "0"),
            ("clock.glass", "1"),
        ]);
        assert!(
            ink(&corner, (1270, 0, 10, 10)) > 50,
            "the glass touches the top right corner"
        );
        let kept = drawn(&[
            dial[0],
            dial[1],
            ("clock.place", "top right"),
            ("clock.align", "right top"),
            ("clock.glass", "1"),
        ]);
        assert_eq!(
            ink(&kept, (1270, 0, 10, 10)),
            0,
            "with the margin of 20 it stops short"
        );
    }

    #[test]
    fn the_date_stands_at_the_top_or_with_the_clock_and_alone_takes_the_middle() {
        let (clock, date) = (Some((400, 150)), Some((300, 40)));
        // 1280 by 720, a bar of 72; a margin of 20, 8 between clock and
        // date, a glass 28 by 12 about its words.
        let m = IdleMeasure {
            margin: 20,
            gap: 8,
            pad: (28, 12),
        };
        let lay = |c, d, place| idle_layout((1280, 720), 72, m, c, d, place);
        let top = lay(clock, date, DatePlace::Top);
        // Words larger than the picture stand in its middle all the same,
        // and run over its edges by as much on either side.
        let huge = lay(Some((1600, 800)), None, DatePlace::Top);
        assert_eq!(huge.middle, Some((-160, -76, 1600, 800)));
        assert_eq!(
            lay(None, Some((1500, 40)), DatePlace::Top).top,
            Some((-110, 32, 1500, 40))
        );
        assert_eq!(
            top.top,
            Some((490, 32, 300, 40)),
            "the date in the middle of the top"
        );
        // The date and its glass take 104 of the height; the clock stands
        // in the middle of what is left, 104 to 648.
        assert_eq!(top.middle, Some((440, 301, 400, 150)));
        assert_eq!((top.clock_y, top.date_y), (Some(301), None));
        assert!(
            top.middle.unwrap().1 - 12 >= 104,
            "the clock's glass starts below the date's"
        );
        let below = lay(clock, date, DatePlace::Below);
        assert_eq!(below.top, None);
        assert_eq!(
            below.middle,
            Some((440, 225, 400, 198)),
            "one glass for both"
        );
        assert_eq!(
            (below.clock_y, below.date_y),
            (Some(225), Some(383)),
            "the clock, then the date"
        );
        let above = lay(clock, date, DatePlace::Above);
        assert_eq!(
            (above.date_y, above.clock_y),
            (Some(225), Some(273)),
            "the date, then the clock"
        );
        // No clock: a date placed with it takes the middle alone; one at the top stays there.
        let alone = lay(None, date, DatePlace::Below);
        assert_eq!(alone.middle, Some((490, 304, 300, 40)));
        assert_eq!((alone.clock_y, alone.date_y), (None, Some(304)));
        assert_eq!(lay(None, date, DatePlace::Top).middle, None);
        // No date: the clock in the middle of what the bar leaves. Neither: nothing.
        assert_eq!(
            lay(clock, None, DatePlace::Top),
            IdleLayout {
                top: None,
                middle: Some((440, 249, 400, 150)),
                clock_y: Some(249),
                date_y: None
            }
        );
        assert_eq!(lay(None, None, DatePlace::Below), IdleLayout::default());
    }

    /// A folder that holds a `face.txt` as a meter theme may: here the
    /// one a shipped look is kept in, a taller bar on black glass.
    const BRINGS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../themes/Night Drive");

    /// A picture one pixel large, red, as a PNG file's bytes.
    const RED_PNG: [u8; 69] = [
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90,
        0x77, 0x53, 0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x08, 0xd7, 0x63, 0xf8,
        0xcf, 0xc0, 0x00, 0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xdd, 0x8d, 0xb0, 0x00, 0x00, 0x00,
        0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];

    /// A forecast as the player hands it on: partly cloudy and 13.6 now,
    /// rain today between 8.9 and 17.2.
    fn forecast() -> Weather {
        Weather {
            hours: Vec::new(),
            days: Vec::new(),
            place: "Krakow".into(),
            unit: "C".into(),
            now: Some(13.6),
            code: 2,
            day: true,
            today: 61,
            low: 8.9,
            high: 17.2,
            rain: Some(64),
            at: 1_760_000_000,
            // What else a reading says is not the face's to draw.
            ..Default::default()
        }
    }

    #[test]
    fn a_forecast_is_said_in_whole_degrees_with_a_sky_before_each_half() {
        assert_eq!(degrees(13.6), "14\u{b0}");
        assert_eq!(degrees(-0.4), "0\u{b0}", "minus nought is nought");
        assert_eq!(degrees(-3.5), "-4\u{b0}");
        // Skies 40 high: 10 to their figures, 30 between now and the day;
        // the line as high as the skies, or as the numbers with their
        // captions where those stand taller.
        assert_eq!(ForecastLine::gaps(40), (10, 30));
        assert_eq!(ForecastLine::room(40, None, 120, 36), (40 + 10 + 120, 40));
        assert_eq!(
            ForecastLine::room(40, Some(60), 120, 44),
            ((40 + 10 + 60 + 30) + (40 + 10 + 120), 44),
            "now, then the day"
        );
    }

    #[test]
    fn a_forecast_in_hand_stands_still_with_the_date_or_alone_unless_the_look_hides_it() {
        let fonts = Fonts::default();
        let without = input("stop");
        let mut with = input("stop");
        with.weather = Some(forecast());
        let bare = settings(&[("clock.show", "off"), ("date.show", "off")]);
        let hidden = settings(&[
            ("clock.show", "off"),
            ("date.show", "off"),
            ("weather.show", "off"),
        ]);
        let stands = |input: &Input, set: &BTreeMap<String, String>| {
            let mut v = view(input, &fonts, 0);
            v.settings = set;
            Face::new().advance(&v).1
        };
        assert!(!stands(&without, &bare), "no clock, no date, no forecast");
        assert!(
            stands(&with, &bare),
            "a forecast alone is something to show"
        );
        assert!(!stands(&with, &hidden), "unless the look hides it");
        // Playing, the idle screen is away with or without one.
        let mut playing = input("play");
        playing.weather = Some(forecast());
        assert!(!stands(&playing, &bare));
    }

    #[test]
    fn a_span_is_so_many_columns_each_its_hour_or_weekday() {
        let mut weather = forecast();
        weather.hours = (0..24)
            .map(|i| overlay::face::Hour {
                hour: (15 + i) % 24,
                temp: 10.0 + i as f32,
                code: 61,
                day: (6..=19).contains(&((15 + i) % 24)),
            })
            .collect();
        weather.days = (0..7)
            .map(|i| overlay::face::Day {
                weekday: (3 + i) % 7,
                code: 3,
                low: 8.0,
                high: 15.0,
            })
            .collect();
        let labels = |span: Span, twelve: bool| -> Vec<String> {
            ForecastLine::entries(&weather, span, twelve)
                .into_iter()
                .map(|e| e.label)
                .collect()
        };
        assert_eq!(
            labels(Span::Today, false),
            Vec::<String>::new(),
            "today is the line"
        );
        assert_eq!(labels(Span::Hours(2), false).len(), 12);
        assert_eq!(labels(Span::Hours(3), false).len(), 8);
        assert_eq!(labels(Span::Hours(4), false).len(), 6);
        assert_eq!(labels(Span::Hours(6), false), ["15", "21", "03", "09"]);
        assert_eq!(labels(Span::Hours(6), true), ["3pm", "9pm", "3am", "9am"]);
        assert_eq!(
            labels(Span::Week, false),
            ["Wed", "Thu", "Fri", "Sat", "Sun", "Mon", "Tue"]
        );
        let figures: Vec<String> = ForecastLine::entries(&weather, Span::Week, false)
            .into_iter()
            .map(|e| e.parts.iter().map(|p| p.0.as_str()).collect::<String>())
            .collect();
        assert_eq!(figures[0], "8° / 15°");
        assert!(twelve_hour("%-I:%M %p") && twelve_hour("%l:%M"));
        assert!(!twelve_hour("%H:%M:%S"));
        // With nothing to say the columns are nothing, as a line with no face.
        let mut empty = forecast();
        empty.hours.clear();
        assert!(ForecastLine::entries(&empty, Span::Hours(2), false).is_empty());
        // The room: columns side by side with half a line between, three rows high.
        assert_eq!(
            ForecastLine::columns_room(4, 40, 16, 22, 50),
            (4 * 50 + 3 * 20, 16 + 5 + 40 + 5 + 22),
            "columns side by side with half a sky between, the rows an eighth apart"
        );
        assert_eq!(
            part(48, TODAY_SKY),
            80,
            "today's skies from its numbers, as T21"
        );
        assert_eq!(
            (part(48, TODAY_CAPTION), share_of(48, TODAY_CAPTION_UP)),
            (18, 6)
        );
        assert_eq!(
            (part(80, FIGURE), part(80, LABEL)),
            (43, 32),
            "a span's figures and labels"
        );
    }

    /// A week of days and a day of hours on the forecast in hand.
    fn forecast_with_a_week() -> Weather {
        let mut weather = forecast();
        weather.hours = (0..24)
            .map(|i| overlay::face::Hour {
                hour: (15 + i) % 24,
                temp: 10.0 + i as f32,
                code: 61,
                day: (6..=19).contains(&((15 + i) % 24)),
            })
            .collect();
        weather.days = (0..7)
            .map(|i| overlay::face::Day {
                weekday: (3 + i) % 7,
                code: 3,
                low: 8.0,
                high: 15.0,
            })
            .collect();
        weather
    }

    #[test]
    fn todays_place_in_the_week_takes_the_week_and_a_reading_with_a_temperature_now() {
        let weather = forecast_with_a_week();
        let said = |span: Span, today: WeekToday| Said::of(&weather, span, today, false);
        let plain = said(Span::Week, WeekToday::None);
        assert_eq!((plain.shape, plain.entries.len()), (Shape::Columns, 7));
        assert_eq!(
            (plain.now.as_deref(), plain.day.as_ref()),
            (None, None),
            "the week alone says nothing of now"
        );
        // A column of its own: NOW before the seven, the sky and the
        // temperature now, the seven as they are.
        let column = said(Span::Week, WeekToday::Column);
        assert_eq!((column.shape, column.entries.len()), (Shape::Columns, 8));
        assert_eq!(
            column.entries[0],
            Entry {
                label: "NOW".to_string(),
                parts: vec![("14\u{b0}".to_string(), Some(13.6))],
                code: 2,
                day: true,
                now: true,
            }
        );
        assert_eq!(column.entries[1..], plain.entries[..]);
        assert!(plain.entries.iter().all(|e| !e.now));
        // Leading: the seven, and the temperature now for today's column.
        let lead = said(Span::Week, WeekToday::Lead);
        assert_eq!(
            (lead.shape, lead.now.as_deref(), lead.day.as_ref()),
            (Shape::Lead, Some("14\u{b0}"), None)
        );
        assert_eq!(lead.entries, plain.entries);
        // A line above: today's line whole, over the seven.
        let line = said(Span::Week, WeekToday::Line);
        assert_eq!(line.shape, Shape::Stacked);
        assert_eq!(
            (line.now.as_deref(), line.day.clone()),
            (
                Some("14\u{b0}"),
                Some(("9\u{b0}".to_string(), "17\u{b0}".to_string()))
            )
        );
        assert_eq!(line.entries, plain.entries);
        let places = [WeekToday::Lead, WeekToday::Column, WeekToday::Line];
        // The place acts on the week alone: today and the hours are as
        // they are, whatever it says.
        for today in places {
            assert_eq!(said(Span::Today, today), said(Span::Today, WeekToday::None));
            assert_eq!(
                said(Span::Hours(3), today),
                said(Span::Hours(3), WeekToday::None)
            );
        }
        assert_eq!(said(Span::Today, WeekToday::Lead).shape, Shape::Line);
        assert_eq!(said(Span::Hours(3), WeekToday::Line).shape, Shape::Columns);
        // With no temperature now the week stands as it is; with no days
        // there is nothing to say, as before.
        let mut no_now = weather.clone();
        no_now.now = None;
        let mut no_days = weather.clone();
        no_days.days.clear();
        let fonts = Fonts::default();
        for today in places {
            assert_eq!(
                Said::of(&no_now, Span::Week, today, false),
                Said::of(&no_now, Span::Week, WeekToday::None, false)
            );
            let none = Said::of(&no_days, Span::Week, today, false);
            assert_eq!((none.shape, none.entries.len()), (Shape::Columns, 0));
            let mut line = ForecastLine::default();
            assert_eq!(
                line.set(
                    &fonts,
                    &no_days,
                    Span::Week,
                    today,
                    false,
                    None,
                    40,
                    [255; 3],
                    (u32::MAX, u32::MAX)
                ),
                None
            );
        }
        // The rooms: the sky now as high as the columns with a quarter of
        // a column's sky after it; the line over the columns with half a
        // sky between, as wide as the wider.
        assert_eq!(
            ForecastLine::lead_room((1000, 96), 40),
            (96 + 10 + 1000, 96)
        );
        assert_eq!(
            ForecastLine::stacked_room((400, 67), (1000, 96), 40),
            (1000, 67 + 20 + 96)
        );
        assert_eq!(
            ForecastLine::stacked_room((1200, 67), (1000, 96), 40).0,
            1200
        );
        assert_eq!(
            part(40, LEAD_FIGURE),
            44,
            "the temperature now where today leads"
        );
    }

    #[test]
    fn the_skies_on_show_are_those_of_the_shape_that_stands() {
        let ink = [242, 242, 245];
        let now = Skies::key(Sky::Rain, true, 12.0, 61, 96, true, ink);
        let day = Skies::key(Sky::Cloudy, true, 12.0, 3, 67, true, ink);
        let friday = Skies::key(Sky::Snow, true, -3.0, 71, 40, true, ink);
        let mut line = ForecastLine {
            now_key: Some(now),
            day_key: Some(day),
            columns: vec![
                Column::default(),
                Column {
                    sky: Some(friday),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        assert_eq!(line.skies_on_show(), [now, day], "today's line");
        line.shape = Shape::Columns;
        assert_eq!(line.skies_on_show(), [friday]);
        line.shape = Shape::Lead;
        assert_eq!(
            line.skies_on_show(),
            [now, friday],
            "the sky now before the week, today's column without one"
        );
        line.shape = Shape::Stacked;
        assert_eq!(line.skies_on_show(), [now, day, friday]);
        // The sky now moves the stamp where today leads the week.
        line.shape = Shape::Lead;
        line.skies.keep(now, Sky::Rain, || None);
        line.drama(true, false, true);
        let (_, ms) = icon::cycle(Sky::Rain, true, false).unwrap();
        let stamp = |line: &ForecastLine, t: u64| {
            let mut h = DefaultHasher::new();
            line.stamp(t, &mut h);
            h.finish()
        };
        assert_ne!(stamp(&line, 0), stamp(&line, u64::from(ms)));
    }

    #[test]
    fn todays_place_in_the_week_is_part_of_what_is_drawn() {
        let fonts = Fonts::default();
        let mut with = input("stop");
        with.weather = Some(forecast_with_a_week());
        let stamp_of = |set: &BTreeMap<String, String>| {
            let mut v = view(&with, &fonts, 0);
            v.settings = set;
            let mut face = Face::new();
            face.advance(&v);
            face.stamp(&v, 0, Some(&A_THURSDAY))
        };
        let week = settings(&[("weather.span", "week")]);
        let none = settings(&[("weather.span", "week"), ("weather.week.today", "none")]);
        let lead = settings(&[("weather.span", "week"), ("weather.week.today", "lead")]);
        let line = settings(&[("weather.span", "week"), ("weather.week.today", "line")]);
        assert_eq!(stamp_of(&week), stamp_of(&none), "unsaid is none");
        assert_ne!(stamp_of(&week), stamp_of(&lead));
        assert_ne!(stamp_of(&lead), stamp_of(&line));
    }

    #[test]
    fn the_heatmap_runs_from_cold_through_the_ink_to_warm_and_the_date_may_take_it() {
        let (cold, ink, warm) = ([0, 0, 255], [100, 100, 100], [255, 0, 0]);
        assert_eq!(heat_colour(-20.0, cold, ink, warm), cold, "held below -10");
        assert_eq!(heat_colour(-10.0, cold, ink, warm), cold);
        assert_eq!(heat_colour(12.0, cold, ink, warm), ink, "the ink at 12");
        assert_eq!(heat_colour(30.0, cold, ink, warm), warm);
        assert_eq!(heat_colour(40.0, cold, ink, warm), warm, "held above 30");
        assert_eq!(
            heat_colour(1.0, cold, ink, warm),
            [50, 50, 178],
            "halfway to the ink"
        );
        assert_eq!(
            heat_colour(21.0, cold, ink, warm),
            [178, 50, 50],
            "halfway to warm"
        );
        let mut theme = Theme {
            weather_cold: cold,
            weather_warm: warm,
            ..Theme::default()
        };
        let mut weather = forecast();
        weather.now = Some(86.0);
        weather.unit = "F".to_string();
        assert_eq!(
            date_ink(&theme, Some(&weather)),
            theme.ink,
            "the date keeps its ink with the heatmap off"
        );
        theme.weather_heat = true;
        assert_eq!(
            date_ink(&theme, Some(&weather)),
            theme.ink,
            "and with the date's switch off"
        );
        theme.weather_heat_date = true;
        assert_eq!(
            date_ink(&theme, Some(&weather)),
            warm,
            "86 °F is 30 °C: warm"
        );
        assert_eq!(
            date_ink(&theme, None),
            theme.ink,
            "no reading, the date's own"
        );
        theme.weather_ink = Some(ink);
        let heat = Heat::from(&theme, &weather).unwrap();
        assert_eq!(heat.of(53.6), ink, "53.6 °F is 12 °C: the forecast's ink");
    }

    #[test]
    fn the_buttons_take_a_background_of_their_own() {
        let fonts = Fonts::default();
        let own: BTreeMap<String, String> = BTreeMap::from([
            ("buttons.tint".to_string(), "#ff0000".to_string()),
            ("buttons.glass".to_string(), "1.0".to_string()),
        ]);
        let mut input = input("pause");
        input.metadata.title = "One".to_string();
        let at = |f: &Frame, x: i32, y: i32| {
            let i = ((y as u32 * f.width + x as u32) * 4) as usize;
            [f.rgba[i], f.rgba[i + 1], f.rgba[i + 2]]
        };
        let bar = Bar::for_picture(1280, 720, 1.0);
        let (x, y) = (bar.x + 3, bar.y + bar.h as i32 / 2);
        // With the look's word: the bar solid and red.
        let mut face = Face::new();
        let mut frame = blank();
        for now in [0, FADE_MS + 1000] {
            let mut v = view(&input, &fonts, now);
            v.settings = &own;
            face.draw(&mut frame, &v);
        }
        let px = at(&frame, x, y);
        assert!(
            px[0] > 200 && px[1] < 60 && px[2] < 60,
            "the bar in the buttons' own colour, as solid as said: {px:?}"
        );
        // Without it: the look's tint, as solid as How solid says.
        let mut plain = Face::new();
        let mut frame = blank();
        for now in [0, FADE_MS + 1000] {
            plain.draw(&mut frame, &view(&input, &fonts, now));
        }
        let px = at(&frame, x, y);
        assert!(px[0] < 120, "the look's own tint without the word: {px:?}");
        let theme = Theme::resolve(
            None,
            &BTreeMap::from([
                ("buttons.glass".to_string(), "bar".to_string()),
                ("buttons.tint".to_string(), "tint".to_string()),
            ]),
        );
        assert_eq!((theme.buttons_glass, theme.buttons_tint), (None, None));
    }

    #[test]
    fn a_themes_own_sky_is_found_by_its_name_and_falls_back_along_the_chain() {
        assert_eq!(
            sky_names(Sky::Rain, true, false, true),
            ["rain-heavy", "rain"]
        );
        assert_eq!(sky_names(Sky::Rain, false, false, false), ["rain"]);
        assert_eq!(
            sky_names(Sky::Clear, true, true, false),
            ["clear-hot", "clear-day"]
        );
        assert_eq!(
            sky_names(Sky::Clear, false, true, false),
            ["clear-night"],
            "a night never falls back to a day"
        );
        assert_eq!(
            sky_names(Sky::Thunder, false, false, false),
            ["thunder-night", "thunder"]
        );
        assert_eq!(
            sky_names(Sky::Snow, true, false, true),
            ["snow-heavy", "snow"]
        );
        // A theme folder with one sky: found under its plain name from the heavy one's chain.
        let dir = std::env::temp_dir().join(format!("glass-evo-skies-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("skies")).unwrap();
        image::RgbaImage::from_fn(6, 3, |_, _| image::Rgba([0, 0, 255, 255]))
            .save(dir.join("skies/rain.png"))
            .unwrap();
        let sources = vec![String::new(), dir.to_string_lossy().into_owned()];
        let found = theme_sky(&sources, &["rain-heavy", "rain"], 12).expect("the theme's rain");
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].0.width, found[0].0.height, found[0].1),
            (12, 12, 0)
        );
        assert!(
            theme_sky(&sources, &["snow"], 12).is_none(),
            "a sky the theme does not bring is drawn"
        );
        // In the cache: a theme's still sky stands on its one frame; a cycle with delays turns by them.
        let ink = [242, 242, 245];
        let mut skies = Skies::default();
        let key = Skies::key(Sky::Rain, true, 10.0, 65, 12, true, ink);
        let own = theme_sky(&sources, &sky_names(Sky::Rain, true, false, true), 12);
        skies.keep(key, Sky::Rain, || own);
        assert_eq!(skies.frames[&key].1.len(), 1);
        assert_eq!(skies.index(key, 5000, true, false), 0);
        assert_eq!(frame_for(0, &[250, 250, 500]), 0);
        assert_eq!(frame_for(260, &[250, 250, 500]), 1);
        assert_eq!(frame_for(999, &[250, 250, 500]), 2);
        assert_eq!(frame_for(1000, &[250, 250, 500]), 0, "and round again");
        assert_eq!(frame_for(777, &[0]), 0, "one frame stands");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_idle_screen_waits_for_the_persist_period_by_the_looks_word() {
        let fonts = Fonts::default();
        let waits: BTreeMap<String, String> =
            BTreeMap::from([("idle.wait".to_string(), "persist".to_string())]);
        let mut input = input("play");
        input.metadata.title = "One".to_string();
        let mut face = Face::new();
        let mut v = view(&input, &fonts, 0);
        v.settings = &waits;
        face.covers(&v);
        // Paused, with the plugin keeping the display for ten seconds more:
        // nothing of the idle screen, the theme and its countdown stand.
        input.metadata.status = "pause".to_string();
        input.metadata.persist_mode = "countdown".to_string();
        input.metadata.persist_left = 10;
        let mut v = view(&input, &fonts, 1000);
        v.settings = &waits;
        let (_, clock, _, _) = face.advance(&v);
        assert!(!clock, "the clock waits while the period runs");
        // The period over: the idle screen.
        input.metadata.persist_left = 0;
        input.metadata.persist_mode = String::new();
        let mut v = view(&input, &fonts, 11_000);
        v.settings = &waits;
        let (_, clock, _, _) = face.advance(&v);
        assert!(clock, "and comes when the period ends");
        // Without the look's word a pause brings it at once, as before.
        input.metadata.persist_mode = "countdown".to_string();
        input.metadata.persist_left = 10;
        let mut at_once = Face::new();
        let (_, clock, _, _) = at_once.advance(&view(&input, &fonts, 1000));
        assert!(clock, "none: the clock at once");
    }

    #[test]
    fn the_skies_move_only_with_the_switch_and_the_stamp_follows_their_frames() {
        let ink = [242, 242, 245];
        let mut line = ForecastLine::default();
        let rain = Skies::key(Sky::Rain, true, 12.0, 61, 32, true, ink);
        line.skies.keep(rain, Sky::Rain, || None);
        line.now_key = Some(rain);
        let (frames, ms) = icon::cycle(Sky::Rain, true, false).unwrap();
        let stamp = |line: &ForecastLine, t: u64| {
            let mut h = DefaultHasher::new();
            line.stamp(t, &mut h);
            h.finish()
        };
        line.drama(false, false, true);
        assert_eq!(
            stamp(&line, 0),
            stamp(&line, u64::from(ms)),
            "still skies stamp nothing of the moment"
        );
        assert_eq!(
            line.skies.index(rain, u64::from(ms) * 5, false, false),
            0,
            "and stand on their first frame"
        );
        line.drama(true, false, true);
        assert_ne!(
            stamp(&line, 0),
            stamp(&line, u64::from(ms)),
            "moving skies stamp their frame"
        );
        assert_eq!(
            stamp(&line, 0),
            stamp(&line, u64::from(ms * frames)),
            "and the same frame again a cycle on"
        );
        assert_eq!(
            line.skies.index(rain, u64::from(ms) * 5, true, false),
            5 % frames as usize
        );
        assert_eq!(
            line.skies.frames[&rain].1.len(),
            frames as usize,
            "the whole cycle is kept"
        );
        let thunder = Skies::key(Sky::Thunder, true, 12.0, 95, 32, true, ink);
        line.skies.keep(thunder, Sky::Thunder, || None);
        let lit = (0..30_000u64)
            .step_by(10)
            .find(|t| icon::flash_at(*t))
            .unwrap();
        assert_eq!(
            line.skies.index(thunder, lit, true, false),
            0,
            "no flashes unless said"
        );
        assert_eq!(
            line.skies.index(thunder, lit, true, true),
            1,
            "lit in a flash"
        );
        assert!(
            Skies::key(Sky::Clear, true, 30.0, 0, 32, true, ink).2,
            "hot at 30 °C and above"
        );
        assert!(!Skies::key(Sky::Clear, true, 29.0, 0, 32, true, ink).2);
        assert!(
            Skies::key(Sky::Rain, true, 10.0, 65, 32, true, ink).3,
            "heavy rain is heavy"
        );
        assert_eq!(celsius(86.0, "F"), 30.0);
        line.skies.keep_only(&[thunder]);
        assert!(
            !line.skies.frames.contains_key(&rain),
            "a sky off show is let go"
        );
    }

    #[test]
    fn what_the_forecast_says_is_part_of_what_is_drawn() {
        let fonts = Fonts::default();
        let mut with = input("stop");
        with.weather = Some(forecast());
        let shown = settings(&[("date.show", "on")]);
        let hidden = settings(&[("date.show", "on"), ("weather.show", "off")]);
        let stamp_of = |input: &Input, set: &BTreeMap<String, String>| {
            let mut v = view(input, &fonts, 0);
            v.settings = set;
            let mut face = Face::new();
            face.advance(&v);
            face.stamp(&v, 0, Some(&A_THURSDAY))
        };
        let first = stamp_of(&with, &shown);
        let mut warmer = with.clone();
        warmer.weather.as_mut().unwrap().high = 21.0;
        assert_ne!(
            first,
            stamp_of(&warmer, &shown),
            "another high is another picture"
        );
        let mut night = with.clone();
        night.weather.as_mut().unwrap().day = false;
        assert_ne!(
            first,
            stamp_of(&night, &shown),
            "and so is the moon for the sun"
        );
        let mut nearly = with.clone();
        nearly.weather.as_mut().unwrap().high = 17.4;
        nearly.weather.as_mut().unwrap().at += 1800;
        assert_eq!(
            first,
            stamp_of(&nearly, &shown),
            "a reading that says the same in whole degrees is drawn alike"
        );
        assert_eq!(
            stamp_of(&with, &hidden),
            stamp_of(&warmer, &hidden),
            "hidden, it changes nothing"
        );
        assert_ne!(
            first,
            stamp_of(&input("stop"), &shown),
            "none in hand is another picture"
        );
    }

    #[test]
    fn the_screen_goes_black_after_the_minutes_named_and_a_tap_wakes_it() {
        let paused = input("pause");
        let fonts = Fonts::default();
        // At once, no fade: the timeout alone is under test here.
        let set = settings(&[("idle.off", "2"), ("idle.fade", "0"), ("clock.show", "on")]);
        let at = |ms: u64| {
            let mut v = view(&paused, &fonts, ms);
            v.settings = &set;
            v
        };
        let mut face = Face::new();
        let mut frame = blank();
        // Standing still from the start: the clock, until two minutes have passed.
        face.draw(&mut frame, &at(0));
        assert!(frame.rgba.iter().any(|b| *b != 0), "the clock is drawn");
        assert_ne!(face.covers(&at(119_000)), Cover::Nothing);
        assert!(!face.dark);
        assert_eq!(
            face.covers(&at(120_000)),
            Cover::New,
            "black comes as a new picture"
        );
        let mut frame = blank();
        assert!(face.draw(&mut frame, &at(120_000)));
        assert!(face.dark);
        assert!(
            frame
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[0] == 0 && p[1] == 0 && p[2] == 0 && p[3] == 255),
            "all black"
        );
        assert_eq!(
            face.covers(&at(120_016)),
            Cover::Same,
            "and stays, costing nothing"
        );
        // A tap wakes it, and is the wake alone: no command, no bar brought up by it.
        assert!(face.pointer(PointerKind::Down, 640, 690, &at(200_000)));
        assert!(!face.dark);
        assert!(face.pointer(PointerKind::Up, 640, 690, &at(200_050)));
        assert!(
            face.commands().is_empty(),
            "the waking tap did not act on the bar"
        );
        assert_eq!(face.covers(&at(200_100)), Cover::New);
        // Two minutes from that touch it goes black again; a touch within keeps it on.
        assert!(!face.advance(&at(319_000)).3);
        // (A touch beside the bar is the theme's, as ever; it still counts as a touch.)
        let _ = face.pointer(PointerKind::Down, 10, 10, &at(319_000));
        let _ = face.pointer(PointerKind::Up, 10, 10, &at(319_020));
        assert!(!face.advance(&at(439_000)).3);
        assert!(face.advance(&at(439_100)).3);
        // Music wakes it, and while music plays it never goes black.
        let playing = input("play");
        let mut v = view(&playing, &fonts, 440_000);
        v.settings = &set;
        assert!(!face.advance(&v).3);
        assert!(!face.dark);
        let mut v = view(&playing, &fonts, 2_000_000);
        v.settings = &set;
        assert!(!face.advance(&v).3);
        // With a fade, black comes and goes by degrees: half way at half the fade.
        let faded = settings(&[
            ("idle.off", "1"),
            ("idle.fade", "1000"),
            ("clock.show", "off"),
        ]);
        let at_f = |ms: u64| {
            let mut v = view(&paused, &fonts, ms);
            v.settings = &faded;
            v
        };
        let mut face = Face::new();
        face.draw(&mut blank(), &at_f(0));
        face.advance(&at_f(60_000));
        assert_eq!(face.black(60_000), 0);
        assert_eq!(face.covers(&at_f(60_500)), Cover::New);
        let mut frame = blank();
        face.draw(&mut frame, &at_f(60_500));
        let half = frame.rgba[3];
        assert!((120..=135).contains(&half), "half way: {half}");
        face.draw(&mut frame, &at_f(61_000));
        assert_eq!(face.black(61_000), 255);
        assert_eq!(
            face.covers(&at_f(61_100)),
            Cover::Same,
            "black whole stands"
        );
        assert!(face.pointer(PointerKind::Down, 10, 10, &at_f(70_000)));
        assert!(face.pointer(PointerKind::Up, 10, 10, &at_f(70_020)));
        assert_eq!(face.black(70_500), 128);
        assert_eq!(face.black(71_000), 0);
        assert_eq!(
            face.covers(&at_f(70_500)),
            Cover::New,
            "on its way back it is drawn"
        );
        // Off by default: standing still for hours draws the clock.
        let mut plain = Face::new();
        let v = view(&paused, &fonts, 7_200_000);
        assert!(!plain.advance(&v).3);
    }

    #[test]
    fn a_picture_of_the_users_own_stands_in_the_themes_place_when_nothing_plays() {
        let dir = std::env::temp_dir().join(format!("glass-evo-idle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("red.png"), RED_PNG).unwrap();
        let folder = dir.to_string_lossy().into_owned();
        let fonts = Fonts::default();
        let at = |frame: &Frame, x: usize, y: usize| {
            let i = (y * 1280 + x) * 4;
            [
                frame.rgba[i],
                frame.rgba[i + 1],
                frame.rgba[i + 2],
                frame.rgba[i + 3],
            ]
        };
        // Draw until the picture, read off the frame loop, is in hand.
        let draw_idle = |pairs: &[(&str, &str)]| {
            let paused = input("pause");
            let set = settings(pairs);
            let mut face = Face::new();
            face.backgrounds = Some(folder.clone());
            let mut frame = blank();
            for step in 0..400u64 {
                let mut v = view(&paused, &fonts, step * 16);
                v.settings = &set;
                frame = blank();
                face.draw(&mut frame, &v);
                if at(&frame, 5, 5)[3] != 0 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            frame
        };
        // Chosen and not darkened: the whole picture is the user's, from the
        // top to the foot, with the bar's glass over it there.
        let plain = draw_idle(&[
            ("idle.picture", "red.png"),
            ("idle.dim", "0"),
            ("clock.show", "off"),
        ]);
        assert_eq!(at(&plain, 5, 5), [255, 0, 0, 255]);
        assert_eq!(at(&plain, 1270, 400), [255, 0, 0, 255]);
        // Darkened by half.
        let dark = draw_idle(&[
            ("idle.picture", "red.png"),
            ("idle.dim", "0.5"),
            ("clock.show", "off"),
        ]);
        let half = at(&dark, 5, 5);
        assert!(
            (120..=135).contains(&half[0]) && half[1] == 0 && half[2] == 0,
            "{half:?}"
        );
        // None chosen, a name that walks, a file that is no picture: the theme stays.
        for pairs in [
            vec![("clock.show", "off")],
            vec![("idle.picture", "../red.png"), ("clock.show", "off")],
            vec![("idle.picture", "absent.png"), ("clock.show", "off")],
        ] {
            assert_eq!(at(&draw_idle(&pairs), 5, 5)[3], 0, "{pairs:?}");
        }
        // While music plays the theme is the picture, whatever is chosen.
        let playing = input("play");
        let set = settings(&[("idle.picture", "red.png"), ("idle.dim", "0")]);
        let mut face = Face::new();
        face.backgrounds = Some(folder.clone());
        let mut v = view(&playing, &fonts, 60_000);
        v.settings = &set;
        let mut frame = blank();
        for _ in 0..50 {
            face.draw(&mut frame, &v);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(at(&frame, 5, 5)[3], 0);
        assert_eq!(idle_file(&folder, " red.png "), Some(dir.join("red.png")));
        assert_eq!(idle_file(&folder, ".hidden.png"), None);
        assert_eq!(idle_file("", "red.png"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_the_theme_on_show_brings_lies_over_the_look_and_under_the_settings() {
        let shipped = concat!(env!("CARGO_MANIFEST_DIR"), "/../../themes");
        let input = input("pause");
        let fonts = Fonts::default();
        // The look chosen is Warm: amber on brown, at the built-in measures.
        let chosen = settings(&[("theme", "Warm")]);
        let mut v = view(&input, &fonts, 0);
        v.settings = &chosen;
        let warm = tokens_for(&v, Some(shipped)).theme;
        assert_eq!(warm.tint, theme::Paint::Fixed([0x28, 0x12, 0x06]));
        assert_eq!(warm.measure_bar, 72.0);
        // A theme on show that brings a look: what it says stands over
        // Warm's, and Warm's stands where it says nothing.
        v.theme_dir = BRINGS;
        let brought = tokens_for(&v, Some(shipped)).theme;
        assert_eq!(brought.tint, theme::Paint::Fixed([0, 0, 0]));
        assert_eq!(brought.ink, [255, 255, 255]);
        assert_eq!(brought.measure_bar, 100.0);
        assert_eq!(
            brought.accent,
            theme::Paint::Fixed([0xff, 0xb3, 0x47]),
            "the accent is Warm's: the theme on show names none"
        );
        // The user's own settings stand over both.
        let own = settings(&[
            ("theme", "Warm"),
            ("measure.bar", "144"),
            ("colours.ink", "#00ff00"),
        ]);
        v.settings = &own;
        let adjusted = tokens_for(&v, Some(shipped)).theme;
        assert_eq!(adjusted.measure_bar, 144.0);
        assert_eq!(adjusted.ink, [0, 255, 0]);
        assert_eq!(adjusted.tint, theme::Paint::Fixed([0, 0, 0]));
        // With no look chosen it lies over the built-in one; a theme that
        // brings nothing, and no theme at all, change nothing.
        v.settings = &NO_SETTINGS;
        assert_eq!(tokens_for(&v, Some(shipped)).theme.measure_bar, 100.0);
        v.theme_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../themes");
        assert_eq!(tokens_for(&v, Some(shipped)).theme, Theme::default());
        v.theme_dir = "";
        assert_eq!(tokens_for(&v, Some(shipped)).theme, Theme::default());
    }

    #[test]
    fn the_look_is_read_again_when_the_theme_or_the_settings_change() {
        let input = input("pause");
        let fonts = Fonts::default();
        let mut frame = blank();
        let mut face = Face::new();
        let mut v = view(&input, &fonts, 0);
        assert!(face.draw(&mut frame, &v));
        assert_eq!(face.icons.as_ref().map(|set| set.size()), Some(36));
        assert_eq!(face.covers(&v), Cover::Same);
        // Another theme comes on show under the same face, and brings a look.
        v.theme_dir = BRINGS;
        assert_eq!(
            face.covers(&v),
            Cover::New,
            "nothing drawn in the look before counts as drawn"
        );
        assert!(face.draw(&mut frame, &v));
        assert_eq!(
            face.icons.as_ref().map(|set| set.size()),
            Some(50),
            "the bar is as tall as the theme on show asks"
        );
        // A touch where only the taller bar is, is the bar's.
        assert!(face.pointer(PointerKind::Down, 320, 630, &v));
        assert!(face.pointer(PointerKind::Up, 320, 630, &v));
        assert_eq!(face.commands()[0].name, "toggle");
        face.draw(&mut frame, &v);
        assert_eq!(
            face.covers(&v),
            Cover::Same,
            "the look stands while nothing changes"
        );
        // The settings change under the same face and the same theme.
        let own = settings(&[("measure.bar", "144")]);
        v.settings = &own;
        assert_eq!(face.covers(&v), Cover::New);
        face.draw(&mut frame, &v);
        assert_eq!(face.icons.as_ref().map(|set| set.size()), Some(72));
        // And back to a theme that brings nothing.
        v.theme_dir = "";
        v.settings = &NO_SETTINGS;
        face.draw(&mut frame, &v);
        assert_eq!(face.icons.as_ref().map(|set| set.size()), Some(36));
    }

    #[test]
    fn a_theme_is_the_first_of_its_name_in_the_folders_named() {
        let shipped = concat!(env!("CARGO_MANIFEST_DIR"), "/../../themes");
        let folders = format!("/nonexistent/faces:{shipped}");
        let text = theme_text(&folders, "Warm").expect("found in the second folder");
        assert!(text.contains("name = Warm"));
        assert_eq!(theme_text(&folders, "No Such Look"), None);
        assert_eq!(
            theme_text(&folders, "../themes/Warm"),
            None,
            "a name is one folder's"
        );
        assert_eq!(theme_text("", "Warm"), None);
        // The first folder wins: the user's theme of a name stands before the shipped one.
        let both = format!("{shipped}:/nonexistent/faces");
        assert_eq!(theme_text(&both, "Warm"), Some(text));
    }

    #[test]
    fn the_looks_that_ship_say_only_what_the_face_reads() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes");
        let known = theme::keys(&std::fs::read_to_string(dir.join("Example/face.txt")).unwrap());
        let mut looks = 0;
        for entry in std::fs::read_dir(&dir).unwrap() {
            let folder = entry.unwrap().path();
            let name = folder.file_name().unwrap().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(folder.join("face.txt")).unwrap();
            let said = theme::keys(&text);
            for key in said.keys() {
                assert!(
                    known.contains_key(key),
                    "{name} says {key}, which the example does not document"
                );
            }
            assert_eq!(
                said.get("theme.name").map(String::as_str),
                Some(name.as_str()),
                "{name} is named as its folder"
            );
            // Every value is one the face reads: laid over the defaults and
            // taken off again by the defaults' own words, nothing is left.
            let mut theme = Theme::default();
            theme.apply(&said);
            if name != "Example" {
                assert_ne!(
                    theme,
                    Theme {
                        name: name.clone(),
                        ..Theme::default()
                    },
                    "{name} changes something"
                );
                looks += 1;
            }
        }
        assert_eq!(looks, 4, "Dark Glass, Clear, Warm and Night Drive");
    }

    #[test]
    fn the_clock_alone_is_drawn_for_a_page_from_the_looks_keys() {
        let mut drawn = clock::Drawn::default();
        let wall: &Wall = &A_THURSDAY;
        // Set in type, or not shown: nothing, the page sets its own.
        assert!(clock_preview(&mut drawn, &NO_SETTINGS, 100, wall, 0).is_none());
        let off = settings(&[("clock.face", "dial"), ("clock.show", "off")]);
        assert!(clock_preview(&mut drawn, &off, 100, wall, 0).is_none());
        // A dial twice the size across; segments as wide as the pattern's words.
        let dial = settings(&[("clock.face", "dial"), ("clock.dial", "roman")]);
        let picture = clock_preview(&mut drawn, &dial, 100, wall, 0).expect("a dial");
        assert_eq!((picture.width, picture.height), (200, 200));
        let seven = settings(&[("clock.face", "seven"), ("clock.format", "%H:%M:%S")]);
        let picture = clock_preview(&mut drawn, &seven, 100, wall, 0).expect("segments");
        assert_eq!(
            (picture.width, picture.height),
            clock::room(clock::ClockKind::Seven, "13:05:09", 100)
        );
        // The lit segments are in the clock's ink.
        let inked = settings(&[
            ("clock.face", "seven"),
            ("clock.ink", "#ff0000"),
            ("clock.unlit", "0"),
        ]);
        let picture = clock_preview(&mut drawn, &inked, 100, wall, 0).expect("segments");
        assert!(picture
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[3] == 255 && p[0] == 255 && p[1] == 0));
    }

    /// The black come whole asks the panel off, once; waking asks it on,
    /// once. The player's own off shows nothing while it holds and, lifted,
    /// counts as a touch: the idle minutes run again from then.
    #[test]
    fn the_black_come_whole_asks_the_panel_off_and_the_players_off_lifted_counts_as_a_touch() {
        let paused = input("pause");
        let fonts = Fonts::default();
        let set = settings(&[("idle.off", "2"), ("idle.fade", "0"), ("clock.show", "on")]);
        let at = |ms: u64| {
            let mut v = view(&paused, &fonts, ms);
            v.settings = &set;
            v
        };
        let mut face = Face::new();
        let mut frame = blank();
        face.draw(&mut frame, &at(0));
        assert_eq!(face.screen(), None, "nothing to say while the clock shows");
        assert!(face.draw(&mut frame, &at(120_000)));
        assert!(face.dark);
        assert_eq!(
            face.screen(),
            Some(false),
            "black come whole: the panel may go off"
        );
        assert_eq!(face.screen(), None, "said once");
        let _ = face.covers(&at(130_000));
        assert_eq!(face.screen(), None, "and not again while it stands");
        // A tap wakes it: the panel must come on, said once.
        assert!(face.pointer(PointerKind::Down, 640, 690, &at(200_000)));
        let _ = face.covers(&at(200_016));
        assert_eq!(face.screen(), Some(true));
        assert_eq!(face.screen(), None);
        // The player's own off: nothing drawn while it holds.
        let mut off = at(300_000);
        off.screen_off = true;
        assert_eq!(face.covers(&off), Cover::Nothing);
        assert!(!face.draw(&mut frame, &off));
        let mut off_later = at(900_000);
        off_later.screen_off = true;
        assert_eq!(face.covers(&off_later), Cover::Nothing);
        let _ = face.screen();
        // Lifted at a thousand seconds: the clock, not black, as after a
        // touch; black again two minutes on.
        assert_ne!(face.covers(&at(1_000_000)), Cover::Nothing);
        assert!(!face.dark, "the panel back on counts as a touch");
        let _ = face.screen();
        assert!(!face.advance(&at(1_119_000)).3);
        assert!(face.advance(&at(1_120_100)).3);
        assert_eq!(face.screen(), Some(false));
    }

    /// The sheet's last tile opens the queue over the theme: a tap on a
    /// row sends play from its place, a tap beside the sheet shuts the
    /// list, and the list is part of what is drawn.
    /// The Browse tile opens the browser and asks the player for the
    /// sources; the browser draws while the answer is awaited, and a tap
    /// beside it shuts it. The Search tile opens the keyboard and asks
    /// nothing. Either shuts the sheet and the queue's list.
    /// A look that shows no buttons: a touch is not the face's, the bar and
    /// the sheet are never drawn, and the clock still is.
    #[test]
    fn a_look_without_buttons_draws_no_bar_and_takes_no_touch() {
        let input = input("pause");
        let fonts = Fonts::default();
        let set = settings(&[("buttons.show", "off")]);
        let mut face = Face::new();
        let mut frame = blank();
        let mut v = view(&input, &fonts, 1000);
        v.settings = &set;
        assert!(
            !face.pointer(PointerKind::Down, 1200, 700, &v),
            "the theme's touch, not the face's"
        );
        assert!(!face.pointer(PointerKind::Up, 1200, 700, &v));
        assert!(!face.sheet_open());
        face.draw(&mut frame, &v);
        let pixel = |x: usize, y: usize| frame.rgba[(y * 1280 + x) * 4 + 3];
        assert_eq!(pixel(100, 700), 0, "no bar at the foot");
        assert_eq!(pixel(1172, 670), 0, "no More button");
    }

    #[test]
    fn the_browse_and_search_tiles_open_the_browser() {
        let input = input("play");
        let fonts = Fonts::default();
        let mut face = Face::new();
        let mut frame = blank();
        assert!(face.pointer(PointerKind::Down, 1200, 700, &view(&input, &fonts, 1000)));
        assert!(face.pointer(PointerKind::Up, 1200, 700, &view(&input, &fonts, 1050)));
        assert!(face.sheet_open());
        let bar = Bar::for_picture(1280, 720, 1.0);
        let tile = |i: usize| {
            let (tx, ty, tw, th) = bar.sheet(false).tile_rect(i);
            (tx + tw as i32 / 2, ty + th as i32 / 2)
        };
        let (cx, cy) = tile(9);
        assert!(face.pointer(PointerKind::Down, cx, cy, &view(&input, &fonts, 2000)));
        assert!(face.pointer(PointerKind::Up, cx, cy, &view(&input, &fonts, 2050)));
        assert!(face.browse.open, "the browser opens");
        assert!(!face.sheet_open(), "and the sheet shuts");
        let sent = face.commands();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].name, "browse");
        assert_eq!(face.covers(&view(&input, &fonts, 2100)), Cover::New);
        assert!(face.draw(&mut frame, &view(&input, &fonts, 2100)));
        assert!(face.pointer(PointerKind::Down, 100, 100, &view(&input, &fonts, 3000)));
        assert!(face.pointer(PointerKind::Up, 100, 100, &view(&input, &fonts, 3050)));
        assert!(!face.browse.open, "a tap beside the sheet shuts it");
        // Search: the keys, and nothing asked.
        assert!(face.pointer(PointerKind::Down, 1200, 700, &view(&input, &fonts, 4000)));
        assert!(face.pointer(PointerKind::Up, 1200, 700, &view(&input, &fonts, 4050)));
        let (sx, sy) = tile(11);
        assert!(face.pointer(PointerKind::Down, sx, sy, &view(&input, &fonts, 5000)));
        assert!(face.pointer(PointerKind::Up, sx, sy, &view(&input, &fonts, 5050)));
        assert!(face.browse.open && !face.sheet_open());
        assert!(face.commands().is_empty(), "the keyboard asks nothing yet");
        assert!(face.draw(&mut frame, &view(&input, &fonts, 5100)));
    }

    #[test]
    fn the_queue_tile_opens_the_list_and_a_row_plays_from_its_place() {
        use overlay::face::QueueEntry;
        let mut input = input("pause");
        input.queue = std::sync::Arc::new(
            (0..5)
                .map(|i| QueueEntry {
                    title: format!("Track {i}"),
                    duration: 100.0,
                    ..Default::default()
                })
                .collect(),
        );
        input.queue_position = Some(1);
        let fonts = Fonts::default();
        let mut face = Face::new();
        let mut frame = blank();
        // More, then the queue's tile.
        assert!(face.pointer(PointerKind::Down, 1200, 700, &view(&input, &fonts, 1000)));
        assert!(face.pointer(PointerKind::Up, 1200, 700, &view(&input, &fonts, 1050)));
        assert!(face.sheet_open());
        let bar = Bar::for_picture(1280, 720, 1.0);
        let (tx, ty, tw, th) = bar.sheet(false).tile_rect(10);
        let (cx, cy) = (tx + tw as i32 / 2, ty + th as i32 / 2);
        assert!(face.pointer(PointerKind::Down, cx, cy, &view(&input, &fonts, 2000)));
        assert!(face.pointer(PointerKind::Up, cx, cy, &view(&input, &fonts, 2050)));
        assert!(face.queue.open, "the list opens");
        assert!(!face.sheet_open(), "and the sheet shuts");
        assert!(face.commands().is_empty(), "opening sends nothing");
        assert_eq!(face.covers(&view(&input, &fonts, 2100)), Cover::New);
        assert!(face.draw(&mut frame, &view(&input, &fonts, 2100)));
        assert_eq!(
            face.covers(&view(&input, &fonts, 2116)),
            Cover::Same,
            "the list standing still costs nothing"
        );
        // A tap on the first row: play from the queue's start.
        let panel = lists::Panel::place(theme::ListShape::Auto, 1280, 720, bar.h, 1.0);
        let m = lists::Measure::at(1.0);
        let y = panel.y + m.header as i32 + m.row as i32 / 2;
        assert!(face.pointer(PointerKind::Down, 300, y, &view(&input, &fonts, 3000)));
        assert!(face.pointer(PointerKind::Up, 300, y, &view(&input, &fonts, 3050)));
        let sent = face.commands();
        assert_eq!(sent.len(), 1);
        let line: serde_json::Value = serde_json::from_str(sent[0].line().trim()).unwrap();
        assert_eq!(line["name"], "play");
        assert_eq!(line["value"], 0);
        assert!(face.queue.open, "the list stays for the next choice");
        // A tap beside the sheet shuts the list; the bar's buttons act through it.
        assert!(face.pointer(PointerKind::Down, 300, 100, &view(&input, &fonts, 4000)));
        assert!(face.pointer(PointerKind::Up, 300, 100, &view(&input, &fonts, 4050)));
        assert!(!face.queue.open);
    }
}
