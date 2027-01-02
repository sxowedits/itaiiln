//! Which cursor macOS wants, what the badges report, and the click sounds.

use crate::fx::Part;
use crate::shape::*;
use crate::words::word;
use crate::{mic, settings, sys};
use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{AnyThread, ClassType, MainThreadMarker, msg_send};
use objc2_app_kit::{NSCursor, NSPasteboard, NSSound, NSWorkspace};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventType, CGImage,
    CGImageAlphaInfo, CGInterpolationQuality, CGMouseButton,
};
use objc2_foundation::{NSBundle, NSData, NSString, ns_string};

const INPUT: CGEventSourceStateID = CGEventSourceStateID::CombinedSessionState;

/// Which buttons are down, and how often any went down so far. macOS counts them for everyone.
pub fn buttons() -> (bool, u32) {
    let held = [CGMouseButton::Left, CGMouseButton::Right, CGMouseButton::Center].into_iter().any(|b| CGEventSource::button_state(INPUT, b));
    let downs = [CGEventType::LeftMouseDown, CGEventType::RightMouseDown, CGEventType::OtherMouseDown];
    (held, downs.into_iter().fold(0, |n, t| n.wrapping_add(CGEventSource::counter_for_event_type(INPUT, t))))
}

/// The cursors macOS has, by the names of the methods that give them. Those with a line in front are not documented, and
/// are skipped where they do not exist.
const KNOWN: [(&std::ffi::CStr, usize); 35] = [
    (c"arrowCursor", ARROW),
    (c"IBeamCursor", TEXT),
    (c"pointingHandCursor", HAND),
    (c"openHandCursor", OPEN),
    (c"closedHandCursor", GRAB),
    (c"crosshairCursor", CROSS),
    (c"operationNotAllowedCursor", NO),
    (c"dragLinkCursor", ALIAS),
    (c"resizeLeftRightCursor", COLUMN),
    (c"resizeUpDownCursor", ROW),
    (c"resizeLeftCursor", COLUMN),
    (c"resizeRightCursor", COLUMN),
    (c"resizeUpCursor", ROW),
    (c"resizeDownCursor", ROW),
    (c"columnResizeCursor", COLUMN),
    (c"rowResizeCursor", ROW),
    (c"zoomInCursor", ZOOM_IN),
    (c"zoomOutCursor", ZOOM_OUT),
    (c"_zoomInCursor", ZOOM_IN),
    (c"_zoomOutCursor", ZOOM_OUT),
    (c"_helpCursor", HELP),
    (c"_moveCursor", MOVE),
    (c"busyButClickableCursor", ARROW),
    (c"_windowResizeEastWestCursor", RESIZE_WE),
    (c"_windowResizeEastCursor", RESIZE_WE),
    (c"_windowResizeWestCursor", RESIZE_WE),
    (c"_windowResizeNorthSouthCursor", RESIZE_NS),
    (c"_windowResizeNorthCursor", RESIZE_NS),
    (c"_windowResizeSouthCursor", RESIZE_NS),
    (c"_windowResizeNorthWestSouthEastCursor", RESIZE_NWSE),
    (c"_windowResizeNorthWestCursor", RESIZE_NWSE),
    (c"_windowResizeSouthEastCursor", RESIZE_NWSE),
    (c"_windowResizeNorthEastSouthWestCursor", RESIZE_NESW),
    (c"_windowResizeNorthEastCursor", RESIZE_NESW),
    (c"_windowResizeSouthWestCursor", RESIZE_NESW),
];

/// A cursor's picture, made small enough to compare.
#[derive(Clone, PartialEq)]
pub struct Print {
    size: (f64, f64),
    hot: (f64, f64),
    px: Vec<u8>,
}

const SIDE: usize = 24;

fn print(cursor: &NSCursor) -> Option<Print> {
    let (image, hot) = (cursor.image(), cursor.hotSpot());
    let size = image.size();
    let picture: Retained<CGImage> = unsafe { image.CGImageForProposedRect_context_hints(std::ptr::null_mut(), None, None) }?;
    let mut px = vec![0u8; SIDE * SIDE * 4];
    let space = CGColorSpace::new_device_rgb()?;
    let info = CGImageAlphaInfo::PremultipliedLast.0;
    // SAFETY: the picture is as large as it says, and outlives the context
    let canvas = unsafe { CGBitmapContextCreate(px.as_mut_ptr() as _, SIDE, SIDE, 8, SIDE * 4, Some(&space), info) }?;
    CGContext::set_interpolation_quality(Some(&canvas), CGInterpolationQuality::High);
    let all = CGRect::new(CGPoint::ZERO, CGSize::new(SIDE as f64, SIDE as f64));
    CGContext::draw_image(Some(&canvas), all, Some(&picture));
    drop(canvas);
    Some(Print { size: (size.width, size.height), hot: (hot.x, hot.y), px })
}

impl Print {
    /// How different two cursors look, 0 to 255 for each byte. None when they cannot be the same.
    fn apart(&self, other: &Print) -> Option<f64> {
        let near = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 1.5 && (a.1 - b.1).abs() < 1.5;
        let sum: u32 = self.px.iter().zip(&other.px).map(|(a, b)| a.abs_diff(*b) as u32).sum();
        (near(self.size, other.size) && near(self.hot, other.hot)).then(|| sum as f64 / self.px.len() as f64)
    }
}

/// Finds out which cursor is on the screen.
pub struct Cursors {
    known: Vec<(&'static str, usize, Print)>,
    seed: Option<i32>,
    asked: f64,
    shape: Option<usize>,
}

impl Cursors {
    pub fn new() -> Self {
        let known = KNOWN.iter().filter_map(|(name, shape)| {
            let class = NSCursor::class();
            let sel = Sel::register(name);
            let there: bool = unsafe { msg_send![class, respondsToSelector: sel] };
            // SAFETY: every one of these takes nothing and gives a cursor
            // macOS 15 has some of them by name only, and throws when they are asked for
            let ask = || -> Option<Retained<NSCursor>> { unsafe { msg_send![class, performSelector: sel] } };
            let cursor = if there { objc2::exception::catch(ask).ok().flatten() } else { None };
            Some((name.to_str().unwrap(), *shape, print(&*cursor?)?))
        });
        Cursors { known: known.collect(), seed: None, asked: -1.0, shape: Some(ARROW) }
    }

    /// None for a cursor that an app made itself: it stays as it is, because nobody knows what it means.
    pub fn now(&mut self, now: f64) -> Option<usize> {
        let seed = sys::cursor_seed();
        // asking takes a moment, so only when it changed. And now and then, in case the number ever stops working
        if seed.is_none() && now - self.asked > 0.03 || seed != self.seed || now - self.asked > 0.25 {
            (self.seed, self.asked) = (seed, now);
            self.shape = self.look().map_or(Some(ARROW), |p| self.find(&p).map(|k| k.1));
        }
        self.shape
    }

    /// None when macOS does not say. A later one may stop telling, and then everything is an arrow.
    #[allow(deprecated)]
    fn look(&self) -> Option<Print> {
        print(&*NSCursor::currentSystemCursor()?)
    }

    fn find(&self, p: &Print) -> Option<(&'static str, usize, f64)> {
        let all = self.known.iter().filter_map(|k| Some((k.0, k.1, k.2.apart(p)?)));
        all.min_by(|a, b| a.2.total_cmp(&b.2)).filter(|k| k.2 < 6.0)
    }

    /// For `Glide --probe`: what is known, what each one is taken for, and what is on the screen.
    pub fn describe(&self) -> String {
        let mut out = String::new();
        for (name, shape, p) in &self.known {
            let found = self.find(p);
            let wrong = if found.is_some_and(|f| f.1 == *shape) { "" } else { "  <- taken for another one" };
            out += &format!("  {name}: {:?} hot {:?}{wrong}\n", p.size, p.hot);
        }
        let now = self.look();
        out + &format!("on the screen: {:?} {:?}\n", now.as_ref().map(|p| (p.size, p.hot)), now.and_then(|p| self.find(&p)))
    }
}

#[derive(Default)]
pub struct Grip(Option<usize>);

impl Grip {
    pub fn step(&mut self, shape: Option<usize>, held: bool) -> Option<usize> {
        let shape = if held && shape == Some(HAND) { Some(HOLD) } else { shape };
        self.0 = match shape {
            _ if !held => None,
            Some(HOLD) => Some(HOLD),
            Some(OPEN | GRAB) => Some(GRAB),
            _ => self.0,
        };
        shape.or(self.0)
    }
}

/// Typing is a few keys in a row, not one shortcut. macOS only says how many keys were pressed so far, never which.
#[derive(Default)]
struct Typing {
    seen: Option<u32>,
    strokes: u32,
    last: f64,
}

impl Typing {
    fn step(&mut self, keys: u32, shortcut: bool, now: f64) -> bool {
        // once it shows it waits longer, or it would come and go with every letter of someone who types slowly
        if now - self.last > if self.strokes >= 3 { 2.5 } else { 1.2 } {
            self.strokes = 0;
        }
        let new = keys.wrapping_sub(self.seen.replace(keys).unwrap_or(keys));
        if new > 0 && !shortcut {
            (self.strokes, self.last) = (self.strokes.saturating_add(new), now);
        }
        self.strokes >= 3
    }
}

/// Things worth a badge, collected ten times a second.
#[derive(Default)]
pub struct News {
    clipboard: isize,
    language: String,
    copied_until: f64,
    language_until: f64,
    typing: Typing,
    pub done_until: f64,
}

impl News {
    pub fn new() -> Self {
        News { clipboard: NSPasteboard::generalPasteboard().changeCount(), ..News::default() }
    }

    pub fn parts(&mut self, now: f64) -> Vec<Part> {
        // only the counter that goes up on every copy; what was copied is never read
        let clipboard = NSPasteboard::generalPasteboard().changeCount();
        if clipboard != self.clipboard {
            (self.clipboard, self.copied_until) = (clipboard, now + 1.5);
        }
        let language = sys::keyboard_language();
        if language != self.language && !language.is_empty() {
            if !self.language.is_empty() {
                self.language_until = now + 1.6;
            }
            self.language = language;
        }
        let flags = CGEventSource::flags_state(INPUT);
        let shortcut = flags.intersects(CGEventFlags::MaskCommand | CGEventFlags::MaskControl);
        let typing = self.typing.step(CGEventSource::counter_for_event_type(INPUT, CGEventType::KeyDown), shortcut, now);
        let caps = flags.contains(CGEventFlags::MaskAlphaShift);
        // 0 off, 1 only when muted, 2 always while something uses it
        let mic = match mic::state() {
            mic::MUTED if settings::is(settings::MIC) => Some(true),
            mic::LIVE if settings::get(settings::MIC) == 2 => Some(false),
            _ => None,
        };
        let all = [
            (now < self.done_until, None, word("badge_done")),
            (now < self.copied_until && settings::is(settings::COPIED), None, word("badge_copied")),
            (mic.is_some(), mic, word(if mic == Some(true) { "badge_muted" } else { "badge_live" })),
            (typing && settings::is(settings::TYPING), None, word("badge_typing")),
            (caps && settings::is(settings::CAPS), None, word("badge_caps")),
            (now < self.language_until && settings::is(settings::LANG), None, &self.language),
        ];
        all.into_iter().filter(|p| p.0).map(|p| (p.1, p.2.to_string())).collect()
    }
}

/// Whether the app in front says that it is a game. Games hide the cursor themselves, so there Glide stays away.
#[derive(Default)]
pub struct Games {
    front: i32,
    game: bool,
}

impl Games {
    pub fn step(&mut self) -> bool {
        let front = NSWorkspace::sharedWorkspace().frontmostApplication();
        let pid = front.as_ref().map_or(0, |a| a.processIdentifier());
        if pid != std::mem::replace(&mut self.front, pid) {
            let kind = front.and_then(|a| a.bundleURL()).and_then(|url| NSBundle::bundleWithURL(&url));
            let kind = kind.and_then(|b| b.objectForInfoDictionaryKey(ns_string!("LSApplicationCategoryType")));
            self.game = kind.and_then(|k| k.downcast::<NSString>().ok()).is_some_and(|k| k.to_string().contains("games"));
        }
        self.game
    }
}

/// A short tick with the character of the material, as a WAV file in memory.
fn tick(material: usize) -> Vec<u8> {
    const RATE: u32 = 44100;
    let (pitch, len) = [(900.0, 0.06), (1700.0, 0.12), (520.0, 0.06), (260.0, 0.06f32), (260.0, 0.06), (900.0, 0.06)][material];
    let mut turn = 0.0f32;
    let samples: Vec<u8> = (0..(len * 1.2 * RATE as f32) as u32)
        .flat_map(|i| {
            let t = i as f32 / RATE as f32;
            turn += pitch * 0.55f32.powf((t / 0.05).min(1.0)) / RATE as f32;
            let wave = (turn * std::f32::consts::TAU).sin();
            let start = (t / 0.001).min(1.0); // no pop at the beginning
            ((wave * start * (-t * 7.0 / len).exp() * 0.12 * 32767.0) as i16).to_le_bytes()
        })
        .collect();
    let mut wav = Vec::with_capacity(44 + samples.len());
    wav.extend(b"RIFF");
    wav.extend((36 + samples.len() as u32).to_le_bytes());
    wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    wav.extend(b"\x02\0\x10\0data");
    wav.extend((samples.len() as u32).to_le_bytes());
    wav.extend(samples);
    wav
}

pub fn click(material: usize, _: MainThreadMarker) {
    thread_local! {
        static SOUNDS: Vec<Option<Retained<NSSound>>> =
            (0..6).map(|m| NSSound::initWithData(NSSound::alloc(), &NSData::from_vec(tick(m)))).collect();
    }
    SOUNDS.with(|all| {
        if let Some(sound) = &all[material] {
            sound.stop(); // or a quick second click would be silent
            sound.play();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_is_more_than_a_key_or_a_shortcut() {
        let mut t = Typing::default();
        assert!(!t.step(1000, false, 0.0), "what came before does not count");
        assert!(!t.step(1002, true, 0.1) && !t.step(1004, false, 0.2));
        assert!(t.step(1005, false, 0.3) && t.step(1005, false, 2.7));
        assert!(!t.step(1005, false, 2.9), "it ends");
    }

    #[test]
    fn every_tick_is_a_whole_wav_file() {
        for m in 0..6 {
            let wav = tick(m);
            assert_eq!(u32::from_le_bytes(wav[4..8].try_into().unwrap()) as usize + 8, wav.len());
        }
    }
}
