//! Each frame: where the mouse is, where the drawn cursor is, and what it looks like. All positions are in pixels of the
//! screen the mouse is on, counted from the top left of the main screen.

use crate::eye::Eye;
use crate::fx::{self, Effects, Scene, Tag, TagInput};
use crate::glide::{Glide, Input, Shake, breath, feel};
use crate::overlay::{CURSOR, DOT, EFFECTS, Overlay, TAG};
use crate::settings::{self, get, is};
use crate::shape::*;
use crate::{mic, sense, sys};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSBeep, NSScreen, NSWorkspace};
use objc2_core_graphics::CGEvent;
use objc2_foundation::{NSNumber, NSRect, ns_string};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// Wheel movement since the last frame, 120 to a notch.
pub static WHEEL: AtomicI32 = AtomicI32::new(0);
/// When focus time ends, and how long it is in total.
static FOCUS: Mutex<Option<(Instant, Duration)>> = Mutex::new(None);

/// Starts focus time, or stops it with 0.
pub fn focus(seconds: u32) {
    let long = Duration::from_secs(seconds.min(180 * 60) as u64);
    *FOCUS.lock().unwrap() = (seconds > 0).then(|| (Instant::now() + long, long));
}

pub fn focus_left() -> Option<Duration> {
    FOCUS.lock().unwrap().map(|f| f.0.saturating_duration_since(Instant::now()))
}

pub fn flip_focus() {
    focus(if focus_left().is_none() { get(settings::FOCUS) * 60 } else { 0 });
}

#[derive(Clone, PartialEq, Debug)]
pub struct Screen {
    pub id: u32,
    /// As windows count: in points, from the bottom left of the main screen.
    pub frame: NSRect,
    /// Its corner in points from the top left of the main screen, as the mouse counts.
    left: f64,
    top: f64,
    /// Pixels to a point.
    pub scale: f64,
}

impl Screen {
    pub fn all(mtm: MainThreadMarker) -> Vec<Screen> {
        let all = NSScreen::screens(mtm);
        let main = all.firstObject().map_or(0.0, |s| s.frame().size.height);
        let one = |s: &NSScreen| {
            let frame = s.frame();
            let id = s.deviceDescription().objectForKey(ns_string!("NSScreenNumber"))?.downcast::<NSNumber>().ok()?.as_u32();
            let top = main - frame.origin.y - frame.size.height;
            Some(Screen { id, frame, left: frame.origin.x, top, scale: s.backingScaleFactor() })
        };
        all.iter().filter_map(|s| one(&s)).collect()
    }

    fn holds(&self, (x, y): (f64, f64)) -> bool {
        let size = self.frame.size;
        (self.left..self.left + size.width).contains(&x) && (self.top..self.top + size.height).contains(&y)
    }

    pub fn corner(&self) -> (f64, f64) {
        (self.left * self.scale, self.top * self.scale)
    }

    pub fn pixels(&self) -> (usize, usize) {
        ((self.frame.size.width * self.scale) as usize, (self.frame.size.height * self.scale) as usize)
    }
}

/// Where the mouse is, in points from the top left of the main screen.
fn mouse() -> Option<(f64, f64)> {
    let at = CGEvent::location(Some(&*CGEvent::new(None)?));
    Some((at.x, at.y))
}

/// What has to stay the same for a cursor at rest to need no drawing.
#[derive(PartialEq)]
struct Seen {
    at: (i32, i32),
    shape: usize,
    held: bool,
    size: u64,
    screen: (u32, u64),
    look: (usize, u32, bool, u32),
    parts: Vec<fx::Part>,
    behind: u32,
}

pub struct App {
    mtm: MainThreadMarker,
    overlay: Overlay,
    eye: Eye,
    normal: sys::Normal,
    hotkeys: sys::HotKeys,
    switches: Option<[bool; 5]>,
    cursors: sense::Cursors,
    grip: sense::Grip,
    news: sense::News,
    games: sense::Games,
    artist: Artist,
    g: Glide,
    tag: Tag,
    effects: Effects,
    shake: Shake,
    start: Instant,
    last: f64,
    checked: f64,
    screens: Vec<Screen>,
    screen: Option<Screen>,
    /// Whether we are drawing at all.
    active: bool,
    calm: bool,
    game: bool,
    video: bool,
    dark: bool,
    parts: Vec<fx::Part>,
    downs: Option<u32>,
    seen: Option<Seen>,
    waiting: Option<f64>,
    tick_until: f64,
    dragged: (f64, f64),
    scrolled: f64,
    tugged: f64,
    /// When the mouse last did something and where, how far the cursor has swollen, and how visible it is.
    stirred: (f64, (i32, i32)),
    swell: f64,
    fade: f64,
    /// The screen behind: the area last needed, which picture it was cut from, the cut, and how often that changed.
    area: [f32; 4],
    cut_from: u32,
    behind: Option<Behind>,
    changes: u32,
}

impl App {
    pub fn new(mtm: MainThreadMarker) -> Self {
        mic::watch();
        App {
            mtm,
            overlay: Overlay::new(mtm),
            eye: Eye::default(),
            normal: Default::default(),
            hotkeys: sys::HotKeys::new(),
            switches: None,
            cursors: sense::Cursors::new(),
            grip: Default::default(),
            news: sense::News::new(),
            games: Default::default(),
            artist: Artist::new(),
            g: Glide::new(0.0, 0.0),
            tag: Tag::new(0.0, 0.0),
            effects: Effects::default(),
            shake: Shake::default(),
            start: Instant::now(),
            last: 0.0,
            checked: -1.0,
            screens: vec![],
            screen: None,
            active: false,
            calm: false,
            game: false,
            video: false,
            dark: false,
            parts: vec![],
            downs: None,
            seen: None,
            waiting: None,
            tick_until: 0.0,
            dragged: (0.0, 0.0),
            scrolled: -1.0,
            tugged: -1.0,
            stirred: (0.0, (0, 0)),
            swell: 0.0,
            fade: 1.0,
            area: [0.0; 4],
            cut_from: 0,
            behind: None,
            changes: 0,
        }
    }

    /// The screen being drawn on, for whoever asks for frames at its pace.
    pub fn screen_id(&self) -> Option<u32> {
        self.screen.as_ref().map(|s| s.id)
    }

    /// Looks around ten times a second, for what need not be known in every frame.
    fn look_around(&mut self, now: f64) {
        self.checked = now;
        let switches = [settings::SHORTCUTS, settings::KEY_GLIDE, settings::KEY_SIZE, settings::KEY_FOCUS, settings::KEY_MIC].map(is);
        if self.switches != Some(switches) {
            self.switches = Some(switches);
            let [all, glide, size, focus, mic] = switches;
            // keys are numbered by their place on the keyboard: G, =, -, F, M
            let keys = [(1, 5, glide), (2, 24, size), (3, 27, size), (4, 3, focus), (5, 46, mic)];
            self.hotkeys.take(keys.into_iter().filter(|k| all && k.2).map(|k| (k.0, k.1)));
        }
        self.calm = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
        self.game = self.games.step();
        self.video = is(settings::VIDEO) && sys::video_playing();
        self.parts = self.news.parts(now);
        self.screens = Screen::all(self.mtm);
        self.normal.insist();
    }

    /// Cuts out what is behind the cursor again, if there is anything new. True when it is a different picture.
    fn look_behind(&mut self, screen: &Screen, area: [f32; 4]) {
        let serial = self.eye.serial();
        if (serial, area) == (self.cut_from, self.area) {
            return;
        }
        (self.cut_from, self.area) = (serial, area);
        let new = self.eye.cut(screen, area);
        let same = match (&new, &self.behind) {
            (Some(a), Some(b)) => (a.x, a.y, a.w, a.h) == (b.x, b.y, b.w, b.h) && a.px == b.px,
            (a, b) => a.is_none() && b.is_none(),
        };
        if !same {
            (self.behind, self.changes) = (new, self.changes.wrapping_add(1));
        }
    }

    fn rest(&mut self) {
        self.effects.clear();
        self.eye.close();
        self.behind = None;
        self.cut_from = 0;
        self.normal.show();
        self.overlay.leave();
        (self.active, self.waiting) = (false, None);
        WHEEL.store(0, Relaxed);
    }

    /// Draws one frame if anything changed. True while the next one is wanted right away.
    pub fn tick(&mut self) -> bool {
        let now = self.start.elapsed().as_secs_f64();
        for key in sys::pressed_keys() {
            match key {
                1 => settings::set(settings::ON, !is(settings::ON) as u32),
                2 => settings::set(settings::SIZE, get(settings::SIZE) + 25),
                3 => settings::set(settings::SIZE, get(settings::SIZE) - 25),
                4 => flip_focus(),
                _ => mic::flip(),
            }
        }
        if now - self.checked > 0.1 {
            self.look_around(now);
        }
        let left = focus_left();
        let done = left.is_some_and(|l| l.is_zero());
        if done {
            focus(0);
            NSBeep();
            self.news.done_until = now + 5.0;
            self.parts = self.news.parts(now);
        }

        let (held, downs) = sense::buttons();
        let clicked = self.downs.replace(downs).is_some_and(|d| d != downs);
        let shape = self.cursors.now(now);
        let shape = self.grip.step(shape, held).filter(|_| is(settings::ON) && !self.game);
        let (Some(shape), Some(at)) = (shape, mouse()) else {
            self.rest();
            return false;
        };
        let here = self.screens.iter().find(|s| s.holds(at)).or(self.screen.as_ref()).cloned();
        let Some(screen) = here else { return false };
        // everything from here on is in pixels
        let s = screen.scale;
        let at = (at.0 * s, at.1 * s);
        if self.screen.as_ref() != Some(&screen) {
            // on a screen with other pixels all of it lies somewhere else
            let k = self.screen.as_ref().map_or(1.0, |old| s / old.scale);
            if k != 1.0 {
                for spring in [&mut self.g.x, &mut self.g.y] {
                    (spring.x, spring.v) = (spring.x * k, spring.v * k);
                }
                self.tag.jump(self.g.x.x, self.g.y.x);
                self.effects.clear();
            }
            self.overlay.cover(&screen);
            self.screen = Some(screen.clone());
            self.seen = None;
        }

        let material = if is(settings::CONTRAST) { CONTRAST } else { get(settings::MATERIAL) as usize };
        let tint = get(settings::COLOR);
        // a finished wait earns a tick
        if shape == LOADER {
            self.waiting.get_or_insert(now);
        } else if self.waiting.take().is_some_and(|t| now - t > 0.4) {
            self.tick_until = now + 0.7;
        }
        let shape = if shape != LOADER && now < self.tick_until { TICK } else { shape };

        let scale = s as f32;
        let chosen = get(settings::SIZE) as f64 / 100.0;
        if !self.active {
            self.active = true;
            self.seen = None; // nothing of us is on the screen yet, so draw even if the mouse is still
            self.g = Glide::new(at.0, at.1);
            self.g.size.x = chosen;
            self.g.wear(shape);
            self.g.tone.x = self.dark as u8 as f64;
            self.tag.jump(at.0, at.1);
            (self.last, self.stirred.0, self.swell, self.fade) = (now, now, 0.0, 1.0);
        }
        if done && !self.calm {
            self.effects.burst(self.tag.orb_at(scale, scale * self.g.size.x as f32), now);
        }

        // the screen behind: for the glass to bend, and to know whether we are over something dark
        if is(settings::BEND) && crate::eye::allowed() {
            // the window needs to be there once, or macOS does not know it and cannot leave it out
            self.eye.open(&screen, self.overlay.window.windowNumber() as u32);
            self.look_behind(&screen, self.area);
        } else {
            self.eye.close();
            self.behind = None;
        }
        let side = 24.0 * scale * self.g.size.x as f32;
        let light = self.behind.as_ref().and_then(|b| b.brightness(self.g.x.x as i32, self.g.y.x as i32, side as i32 + 1));
        self.dark = match light {
            Some(b) => b < if self.dark { 140 } else { 115 },
            // without a look at the screen, its theme is the best guess
            None => crate::ui::system_is_dark(self.mtm),
        };

        let wheel = WHEEL.swap(0, Relaxed);
        let spot = (at.0.round() as i32, at.1.round() as i32);
        if spot != self.stirred.1 || held || clicked || wheel != 0 {
            self.stirred = (now, spot);
        }
        let still = now - self.stirred.0;
        // a badge or the focus drop would float around alone, so they keep the cursor visible
        let gone = self.video && still > 2.5 && !self.tag.visible() && shape != LOADER;
        let breath = if is(settings::BREATHE) && !self.calm && !gone { breath(still) } else { 0.0 };
        if wheel != 0 {
            self.scrolled = now;
        }
        let shaking = self.shake.step(at.0, self.g.speed, held, now) && is(settings::SHAKE) && !self.calm;
        let size = if shaking { (chosen * 3.1).min(4.0) } else { chosen };
        let secs = left.map_or(0, |l| l.as_millis().div_ceil(1000) as u32);
        let seen = Some(Seen {
            at: spot,
            shape,
            held,
            size: size.to_bits(),
            screen: (screen.id, s.to_bits()),
            look: (material, tint, self.dark, secs),
            parts: self.parts.clone(),
            behind: self.changes,
        });
        let fading = self.fade != !gone as u8 as f64;
        let calm_now = seen == self.seen
            && !clicked
            && wheel == 0
            && self.g.at_rest()
            && self.tag.at_rest(self.g.x.x, self.g.y.x)
            && !self.effects.active();
        let moving = !(gone && self.fade == 0.0) && (fading || !calm_now);
        if !moving && breath == 0.0 && self.swell == 0.0 {
            self.last = now;
            self.normal.hide();
            return false;
        }
        self.seen = seen;

        let exact = is(settings::INSTANT) || self.calm || get(settings::STRENGTH) == 0;
        let strength = get(settings::STRENGTH) as f64 / 100.0;
        let feel = feel(get(settings::FEEL) as usize, material, is(settings::STRETCH), strength);
        let input = Input { x: at.0, y: at.1, clicked, held, shape, scale: s, calm: self.calm, exact, size, dark: self.dark };
        let dt = now - self.last;
        self.last = now;
        self.g.step(&input, &feel, dt);
        // it lets go of its breath as soon as you move
        self.swell = if still > 0.0 { breath } else { self.swell * 0.8 };
        if self.swell < 0.0005 {
            self.swell = 0.0;
        }
        self.fade = if gone { (self.fade - dt * 2.0).max(0.0) } else { (self.fade + dt * 9.0).min(1.0) };
        let c = scale * self.g.size.x as f32; // pixels per design pixel, for the cursor
        let g = &mut self.g;
        if clicked {
            if is(settings::CLICKS) && !self.calm {
                self.effects.click(at.0, at.1, now);
            }
            if is(settings::SOUND) {
                sense::click(material, self.mtm);
            }
        }
        let here = (g.x.x + 4.0 * c as f64, g.y.x + 6.0 * c as f64);
        if held && is(settings::TAIL) && !self.calm && (here.0 - self.dragged.0).hypot(here.1 - self.dragged.1) > 0.5 {
            self.effects.drag(here.0, here.1, now);
        }
        self.dragged = here;
        if is(settings::DROPS) && !self.calm && !gone {
            self.effects.shed((g.x.x + 9.0 * c as f64, g.y.x + 13.0 * c as f64), (g.x.v, g.y.v), c.min(2.0 * scale), scale, now);
        }
        if wheel != 0 && is(settings::SCROLL) && !self.calm {
            self.effects.scroll(wheel);
            // a trackpad scrolls in every frame, which would keep it stretched all the time
            if now - self.tugged > 0.15 {
                self.tugged = now;
                g.scrolled(&feel);
            }
        }
        self.effects.step(now, dt, (g.x.x + (20.0 * c + 13.0 * scale) as f64, g.y.x + (9.0 * c) as f64));
        let (right, bottom) = (screen.corner().0 + screen.pixels().0 as f64, screen.corner().1 + screen.pixels().1 as f64);
        let input = TagInput {
            x: g.x.x,
            y: g.y.x,
            vx: g.x.v / s,
            parts: &self.parts,
            focus: FOCUS.lock().unwrap().map(|f| (left.unwrap_or_default().as_secs_f32() / f.1.as_secs_f32(), secs)),
            side: g.x.x as f32 + self.tag.reach() * scale + 18.0 * c > right as f32,
            up: g.y.x as f32 + 20.0 * c + 50.0 * scale > bottom as f32,
            calm: self.calm,
        };
        self.tag.step(&input, dt);

        // what the glass needs of the screen, and a little around it for the light
        let (x, y, room) = (self.g.x.x as f32, self.g.y.x as f32, 8.0 * scale);
        let (effects, tag) = (self.effects.bounds(scale, now), self.tag.bounds(scale, c));
        let mut area = [x - 25.0 * c - room, y - 25.0 * c - room, x + 48.0 * c + room, y + 50.0 * c + room];
        for r in effects.iter().chain(&tag).filter(|_| material == GLASS) {
            area = [area[0].min(r.x - room), area[1].min(r.y - room), area[2].max(r.x + r.w + room), area[3].max(r.y + r.h + room)];
        }
        if is(settings::BEND) {
            self.look_behind(&screen, area.map(f32::floor));
        }

        let behind = self.behind.as_ref().filter(|_| material == GLASS);
        let (g, artist, swell, fade) = (&self.g, &mut self.artist, self.swell, self.fade);
        let scene = |r: &fx::Rect| Scene { material, tint, tone: g.tone.x as f32, u: scale, c, behind, corner: (r.x, r.y) };
        let whole = |r: &fx::Rect| (r.x as i32, r.y as i32, r.w as i32, r.h as i32);
        self.overlay.frame(|o| {
            match &effects {
                Some(r) => o.paint(EFFECTS, whole(r), 1.0, |p| self.effects.draw(p, &scene(r), now)),
                None => o.hide(EFFECTS),
            }
            match &tag {
                Some(r) => o.paint(TAG, whole(r), 1.0, |p| self.tag.draw(p, &scene(r))),
                None => o.hide(TAG),
            }
            // the picture sits on whole pixels; the leftover fraction goes into the drawing
            let room = (g.size.x as f32 * 4.0).ceil() / 4.0 * scale;
            let px = (SIZE * room).ceil() as i32;
            let corner = ((x - ORIGIN * room).floor(), (y - ORIGIN * room).floor());
            let look = Look { material, tint, scale: c * (1.0 + swell as f32), time: now as f32, behind, corner, shadow: true };
            o.paint(CURSOR, (corner.0 as i32, corner.1 as i32, px, px), fade as f32, |p| {
                artist.draw(p, g, (x - corner.0, y - corner.1), &look)
            });
            // where a click lands, while the cursor is still on its way there
            let apart = (at.0 - g.x.x).hypot(at.1 - g.y.x) as f32 / scale;
            let strength = if is(settings::DOT) { fx::dot_strength(apart) } else { 0.0 };
            if strength > 0.0 {
                let r = 4.0 * scale * (g.size.x as f32).max(0.5).sqrt();
                let half = r.ceil() as i32 + 2;
                let (left, top) = (at.0.floor() as i32 - half, at.1.floor() as i32 - half);
                let middle = half as f32 + 0.5;
                o.paint(DOT, (left, top, 2 * half + 1, 2 * half + 1), strength, |p| fx::dot(p, middle, middle, r));
            } else {
                o.hide(DOT);
            }
        });
        self.normal.hide();
        // breathing is slow, so the slow clock is enough for it
        moving
    }
}

/// `Glide --probe`: what this Mac lets Glide do. For bug reports, and for the tests on real Macs.
pub fn probe(mtm: MainThreadMarker) {
    _ = NSApplication::sharedApplication(mtm);
    println!("Glide {}", env!("CARGO_PKG_VERSION"));
    Screen::all(mtm).iter().for_each(|s| println!("{s:?}"));
    println!("mouse: {:?}, buttons: {:?}", mouse(), sense::buttons());
    print!("cursors:\n{}", sense::Cursors::new().describe());
    println!("cursor seed: {:?}", sys::cursor_seed());
    let mut normal = sys::Normal::default();
    let before = sys::cursor_visible();
    normal.hide();
    let hidden = sys::cursor_visible();
    normal.show();
    std::thread::sleep(Duration::from_millis(300)); // the window server takes a moment
    println!("cursor visible: {before}, hidden: {hidden}, shown again: {}", sys::cursor_visible());
    println!("screen recording allowed: {}", crate::eye::allowed());
    println!("keyboard: {}, video: {}, microphone: {}", sys::keyboard_language(), sys::video_playing(), mic::describe());
}
