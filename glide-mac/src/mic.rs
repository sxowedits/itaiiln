//! Whether the microphone that macOS uses is muted, and the shortcut that mutes it. Never listens to it.

use crate::settings;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::time::Duration;

pub const MUTED: u8 = 1;
/// An app is using the microphone and it is not muted.
pub const LIVE: u8 = 2;

static STATE: AtomicU8 = AtomicU8::new(0);
static FLIP: AtomicBool = AtomicBool::new(false);

pub fn state() -> u8 {
    STATE.load(Relaxed)
}

pub fn flip() {
    FLIP.store(true, Relaxed);
}

#[repr(C)]
struct Address {
    selector: u32,
    scope: u32,
    element: u32,
}

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectGetPropertyData(id: u32, a: *const Address, n: u32, q: *const c_void, size: *mut u32, out: *mut c_void) -> i32;
    fn AudioObjectSetPropertyData(id: u32, a: *const Address, n: u32, q: *const c_void, size: u32, from: *const c_void) -> i32;
    fn AudioObjectIsPropertySettable(id: u32, a: *const Address, out: *mut u8) -> i32;
}

const GLOBAL: u32 = u32::from_be_bytes(*b"glob");
const INPUT: u32 = u32::from_be_bytes(*b"inpt");

/// Every property read here is four bytes: a number, or a volume from 0 to 1.
fn read<T: Copy + Default>(id: u32, selector: &[u8; 4], scope: u32, element: u32) -> Option<T> {
    let (mut out, mut size) = (T::default(), 4);
    let a = Address { selector: u32::from_be_bytes(*selector), scope, element };
    assert_eq!(size_of::<T>(), 4);
    let error = unsafe { AudioObjectGetPropertyData(id, &a, 0, std::ptr::null(), &mut size, &raw mut out as _) };
    (error == 0 && size == 4).then_some(out)
}

fn write<T: Copy>(id: u32, selector: &[u8; 4], element: u32, value: T) -> bool {
    let a = Address { selector: u32::from_be_bytes(*selector), scope: INPUT, element };
    let mut can = 0u8;
    unsafe {
        AudioObjectIsPropertySettable(id, &a, &mut can) == 0
            && can != 0
            && AudioObjectSetPropertyData(id, &a, 0, std::ptr::null(), size_of::<T>() as u32, &raw const value as _) == 0
    }
}

fn device() -> Option<u32> {
    read::<u32>(1, b"dIn ", GLOBAL, 0).filter(|id| *id != 0)
}

/// Some microphones have a switch, others only a volume, for all channels or for each of them.
fn muted(mic: u32) -> Option<bool> {
    let switch = read::<u32>(mic, b"mute", INPUT, 0).map(|m| m != 0);
    let volume = || (0..3).filter_map(|e| read::<f32>(mic, b"volm", INPUT, e)).reduce(f32::max).map(|v| v == 0.0);
    if switch == Some(true) { switch } else { volume().or(switch) }
}

/// `loud` is how loud it was before we muted it by its volume.
fn switch(mic: u32, loud: &mut f32) {
    let Some(was) = muted(mic) else { return };
    let volume = |v: f32| (0..3).fold(false, |done, e| write(mic, b"volm", e, v) | done);
    if was {
        write(mic, b"mute", 0, 0u32);
        if muted(mic) == Some(true) {
            volume(*loud);
        }
    } else if !write(mic, b"mute", 0, 1u32) {
        *loud = (0..3).filter_map(|e| read::<f32>(mic, b"volm", INPUT, e)).fold(0.0, f32::max).max(0.1);
        volume(0.0);
    }
}

/// Mutes, unmutes and watches the microphone. Beside the drawing, because a sound device can take its time to answer.
pub fn watch() {
    std::thread::spawn(|| {
        let (mut before, mut news, mut n, mut loud) = (None, false, 0u32, 0.75f32);
        loop {
            std::thread::sleep(Duration::from_millis(100));
            let flip = FLIP.swap(false, Relaxed);
            n += 1;
            if !flip && (n % 5 != 0 || !settings::is(settings::MIC)) {
                continue;
            }
            // asked for afresh each time, because people plug in headsets
            let Some(mic) = device() else {
                STATE.store(0, Relaxed);
                continue;
            };
            if flip {
                switch(mic, &mut loud);
            }
            let now = muted(mic);
            // a microphone that has been muted all along is not news
            if now != before {
                news = now == Some(true) && before == Some(false);
                before = now;
            }
            let used = read::<u32>(mic, b"gone", GLOBAL, 0).is_some_and(|n| n != 0); // running somewhere
            let muted = news || used && now == Some(true);
            STATE.store(if muted { MUTED } else { used as u8 * LIVE }, Relaxed);
        }
    });
}

/// For `Glide --probe`.
pub fn describe() -> String {
    format!("{:?}, muted: {:?}", device(), device().and_then(muted))
}
