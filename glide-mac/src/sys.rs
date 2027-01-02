//! The few things of macOS that have no Rust bindings.

use objc2_core_graphics::{CGDisplayHideCursor, CGDisplayShowCursor, CGMainDisplayID};
use std::ffi::{CStr, c_char, c_void};

unsafe extern "C" {
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
}

/// A private function, or none when this macOS does not have it.
fn private(name: &CStr) -> Option<*mut c_void> {
    let found = unsafe { dlsym(-2isize as *mut c_void, name.as_ptr()) }; // RTLD_DEFAULT
    (!found.is_null()).then_some(found)
}

/// Normally only the app in front may hide the cursor. This asks the window server to let us do it from behind, which
/// every app that draws its own cursor does.
fn allow_hiding() -> bool {
    use objc2_core_foundation::{CFBoolean, CFString};
    let (Some(connection), Some(set)) = (private(c"_CGSDefaultConnection"), private(c"CGSSetConnectionProperty")) else {
        return false;
    };
    unsafe {
        let connection: extern "C" fn() -> i32 = std::mem::transmute(connection);
        let set: extern "C" fn(i32, i32, *const CFString, *const CFBoolean) -> i32 = std::mem::transmute(set);
        let (key, id) = (CFString::from_static_str("SetsCursorInBackground"), connection());
        set(id, id, &*key, CFBoolean::new(true)) == 0
    }
}

/// Goes up whenever the cursor on the screen becomes another one. None when macOS does not tell.
pub fn cursor_seed() -> Option<i32> {
    static SEED: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    let seed = (*SEED.get_or_init(|| private(c"CGSCurrentCursorSeed").map(|f| f as usize)))?;
    let seed: extern "C" fn() -> i32 = unsafe { std::mem::transmute(seed) };
    Some(seed())
}

#[allow(deprecated)] // there is no other way to ask
pub fn cursor_visible() -> bool {
    objc2_core_graphics::CGCursorIsVisible()
}

/// The normal cursor, hidden or not. macOS shows it again by itself when our process ends, however it ends.
#[derive(Default)]
pub struct Normal {
    hidden: bool,
    allowed: bool,
    /// How often in a row it was seen although it is hidden.
    back: u32,
}

impl Normal {
    pub fn hide(&mut self) {
        if !self.hidden {
            if !self.allowed {
                self.allowed = allow_hiding();
            }
            CGDisplayHideCursor(CGMainDisplayID());
            self.hidden = true;
        }
    }

    pub fn show(&mut self) {
        if std::mem::take(&mut self.hidden) {
            CGDisplayShowCursor(CGMainDisplayID());
        }
    }

    /// Mission Control and the like can bring the cursor back. If hiding it again never helps, stop trying.
    pub fn insist(&mut self) {
        if !self.hidden || !cursor_visible() {
            self.back = 0;
        } else if self.back < 5 {
            self.back += 1;
            self.show();
            self.allowed = false;
            self.hide();
        }
    }
}

// Carbon: shortcuts that work in every app without any permission, and the keyboard language

#[repr(C)]
struct HotKeyId {
    signature: u32,
    id: u32,
}
#[repr(C)]
struct EventKind {
    class: u32,
    kind: u32,
}
type Handler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(target: *mut c_void, f: Handler, n: usize, kinds: *const EventKind, data: *mut c_void, out: *mut c_void) -> i32;
    fn RegisterEventHotKey(key: u32, modifiers: u32, id: HotKeyId, target: *mut c_void, options: u32, out: *mut *mut c_void) -> i32;
    fn UnregisterEventHotKey(key: *mut c_void) -> i32;
    fn GetEventParameter(event: *mut c_void, name: u32, kind: u32, real: *mut u32, size: usize, n: *mut usize, out: *mut c_void) -> i32;
    fn TISCopyCurrentKeyboardInputSource() -> *mut c_void;
    fn TISGetInputSourceProperty(source: *mut c_void, key: *const c_void) -> *const c_void;
    static kTISPropertyInputSourceLanguages: *const c_void;
}

static PRESSED: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(vec![]);

extern "C" fn pressed(_: *mut c_void, event: *mut c_void, _: *mut c_void) -> i32 {
    let mut id = HotKeyId { signature: 0, id: 0 };
    let code = |t: &[u8; 4]| u32::from_be_bytes(*t);
    let (param, kind, out) = (code(b"----"), code(b"hkid"), &raw mut id as *mut c_void);
    let (real, n) = (std::ptr::null_mut(), std::ptr::null_mut());
    if unsafe { GetEventParameter(event, param, kind, real, size_of::<HotKeyId>(), n, out) } == 0 {
        PRESSED.lock().unwrap().push(id.id);
    }
    0
}

/// The shortcuts pressed since the last time.
pub fn pressed_keys() -> Vec<u32> {
    std::mem::take(&mut *PRESSED.lock().unwrap())
}

/// Takes Control + Option with these keys, and lets go of the ones from before.
pub struct HotKeys(Vec<*mut c_void>);

impl HotKeys {
    pub fn new() -> Self {
        let kind = EventKind { class: u32::from_be_bytes(*b"keyb"), kind: 5 }; // kEventHotKeyPressed
        unsafe { InstallEventHandler(GetApplicationEventTarget(), pressed, 1, &kind, std::ptr::null_mut(), std::ptr::null_mut()) };
        HotKeys(vec![])
    }

    /// Pairs of an id and a key.
    pub fn take(&mut self, keys: impl Iterator<Item = (u32, u32)>) {
        const CONTROL_OPTION: u32 = 0x1000 | 0x0800;
        unsafe {
            self.0.drain(..).for_each(|k| _ = UnregisterEventHotKey(k));
            for (id, key) in keys {
                let mut out = std::ptr::null_mut();
                let id = HotKeyId { signature: u32::from_be_bytes(*b"Glid"), id };
                if RegisterEventHotKey(key, CONTROL_OPTION, id, GetApplicationEventTarget(), 0, &mut out) == 0 {
                    self.0.push(out);
                }
            }
        }
    }
}

/// Language of the keyboard layout in use, such as "EN".
pub fn keyboard_language() -> String {
    use objc2::rc::Retained;
    use objc2_foundation::{NSArray, NSString};
    unsafe {
        let source = TISCopyCurrentKeyboardInputSource();
        if source.is_null() {
            return String::new();
        }
        let all = TISGetInputSourceProperty(source, kTISPropertyInputSourceLanguages) as *const NSArray<NSString>;
        let first: Option<Retained<NSString>> = all.as_ref().and_then(|a| a.firstObject());
        let name = first.map_or(String::new(), |l| l.to_string());
        CFRelease(source);
        name.split('-').next().unwrap_or("").to_uppercase()
    }
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPMCopyAssertionsStatus(out: *mut *mut c_void) -> i32;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(what: *const c_void);
}

/// An app keeps the screen awake, which is what playing a video does.
pub fn video_playing() -> bool {
    use objc2_foundation::{NSDictionary, NSNumber, NSString, ns_string};
    unsafe {
        let mut all = std::ptr::null_mut();
        if IOPMCopyAssertionsStatus(&mut all) != 0 || all.is_null() {
            return false;
        }
        let map = &*(all as *const NSDictionary<NSString, NSNumber>);
        let names = [ns_string!("PreventUserIdleDisplaySleep"), ns_string!("NoDisplaySleepAssertion")];
        let on = names.iter().any(|n| map.objectForKey(n).is_some_and(|v| v.as_i32() != 0));
        CFRelease(all);
        on
    }
}
