//! The icon in the menu bar with its menu, and the app window, whose page is ui/panel.html.

use crate::app::{self, App};
use crate::settings::{self, KEYS, get, is};
use crate::words::{self, word};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_core_graphics::CGRequestScreenCaptureAccess;
use objc2_foundation::*;
use objc2_quartz_core::{CADisplayLink, CAFrameRateRange};
use objc2_web_kit::*;
use std::cell::{Cell, RefCell};
use std::ptr::NonNull;
use std::sync::atomic::Ordering::Relaxed;

const TOGGLE: isize = 1;
const QUIT: isize = 2;
const SETTINGS: isize = 3;
const FOCUS: isize = 4;
const CONTRAST: isize = 5;
const FEEL: isize = 10;
const MATERIAL: isize = 20;
/// Menu tags for sizes are this plus the percentage.
const PERCENT: isize = 1000;

pub struct Parts {
    app: RefCell<App>,
    status: RefCell<Option<Retained<NSStatusItem>>>,
    window: RefCell<Option<(Retained<NSWindow>, Retained<WKWebView>)>>,
    /// Asks for a frame at every refresh of one screen, while something moves.
    frames: RefCell<Option<(u32, Frames)>>,
    /// What the page was told last.
    told: RefCell<String>,
    beats: Cell<u32>,
}

enum Frames {
    Link(Retained<CADisplayLink>),
    /// Before macOS 14.
    Timer(Retained<NSTimer>),
}

impl Frames {
    fn stop(&self) {
        match self {
            Frames::Link(l) => l.invalidate(),
            Frames::Timer(t) => t.invalidate(),
        }
    }
}

define_class!(
    // SAFETY: NSObject asks nothing of its subclasses, and Hub has no Drop
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "GlideHub"]
    #[ivars = Parts]
    pub struct Hub;

    unsafe impl NSObjectProtocol for Hub {}

    impl Hub {
        #[unsafe(method(frame:))]
        fn frame(&self, _: &AnyObject) {
            self.draw();
        }

        /// The slow clock: looks around even when nothing moves.
        #[unsafe(method(beat:))]
        fn beat(&self, _: &AnyObject) {
            self.draw();
            let n = self.ivars().beats.get().wrapping_add(1);
            self.ivars().beats.set(n);
            if n % 8 == 0 {
                self.tell_page(false);
            }
        }

        #[unsafe(method(pick:))]
        fn pick(&self, item: &NSMenuItem) {
            match item.tag() {
                SETTINGS => self.open_window(),
                TOGGLE => settings::set(settings::ON, !is(settings::ON) as u32),
                FOCUS => app::flip_focus(),
                CONTRAST => settings::set(settings::CONTRAST, !is(settings::CONTRAST) as u32),
                QUIT => self.quit(),
                t if t >= PERCENT => settings::set(settings::SIZE, (t - PERCENT) as u32),
                t if t >= MATERIAL => settings::set(settings::MATERIAL, (t - MATERIAL) as u32),
                t if t >= FEEL => settings::set(settings::FEEL, (t - FEEL) as u32),
                _ => {}
            }
        }
    }

    unsafe impl NSApplicationDelegate for Hub {
        /// Opened a second time: they are looking for the window.
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopened(&self, _: &NSApplication, _: bool) -> bool {
            self.open_window();
            false
        }
    }

    unsafe impl NSMenuDelegate for Hub {
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_opens(&self, menu: &NSMenu) {
            self.fill(menu);
        }
    }

    unsafe impl WKScriptMessageHandler for Hub {
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        unsafe fn heard(&self, _: &WKUserContentController, message: &WKScriptMessage) {
            if let Ok(text) = unsafe { message.body() }.downcast::<NSString>() {
                self.obey(&text.to_string());
            }
        }
    }

    unsafe impl WKURLSchemeHandler for Hub {
        #[unsafe(method(webView:startURLSchemeTask:))]
        unsafe fn asked(&self, _: &WKWebView, task: &ProtocolObject<dyn WKURLSchemeTask>) {
            unsafe {
                let Some(url) = task.request().URL() else { return };
                let path = url.path().map_or(String::new(), |p| p.to_string());
                let (status, kind, body) = match file(&path, dark(self.mtm())) {
                    Some((kind, body)) => (200, kind, body),
                    None => (404, "text/plain", vec![]),
                };
                let (keys, values) = ([ns_string!("Content-Type"), ns_string!("Cache-Control")], [NSString::from_str(kind), NSString::from_str("no-store")]);
                let heads = NSDictionary::from_retained_objects(&keys, &values);
                let (answer, http) = (NSHTTPURLResponse::alloc(), ns_string!("HTTP/1.1"));
                if let Some(answer) = NSHTTPURLResponse::initWithURL_statusCode_HTTPVersion_headerFields(answer, &url, status, Some(http), Some(&heads)) {
                    task.didReceiveResponse(&answer);
                    task.didReceiveData(&NSData::from_vec(body));
                    task.didFinish();
                }
            }
        }

        // everything was sent at once, so there is nothing to stop
        #[unsafe(method(webView:stopURLSchemeTask:))]
        unsafe fn stopped(&self, _: &WKWebView, _: &ProtocolObject<dyn WKURLSchemeTask>) {}
    }

    unsafe impl WKNavigationDelegate for Hub {
        /// The page never leaves home.
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        unsafe fn leaves(&self, _: &WKWebView, action: &WKNavigationAction, answer: &block2::DynBlock<dyn Fn(WKNavigationActionPolicy)>) {
            let url = unsafe { action.request() }.URL().and_then(|u| u.scheme()).map(|s| s.to_string());
            let home = url.as_deref() == Some("glide");
            answer.call((if home { WKNavigationActionPolicy::Allow } else { WKNavigationActionPolicy::Cancel },));
        }
    }
);

/// The page asks for its files under these names; nothing else exists.
fn file(path: &str, dark: bool) -> Option<(&'static str, Vec<u8>)> {
    let (kind, bytes): (_, &[u8]) = match path {
        "/window" => {
            // the right colours from the first moment on
            let (html, look) = (include_str!("../ui/panel.html"), if dark { "data-theme=\"dark\"" } else { "data-theme=\"light\"" });
            return Some(("text/html; charset=utf-8", html.replacen("data-theme=\"dark\"", look, 1).into_bytes()));
        }
        "/words.js" => return Some(("text/javascript; charset=utf-8", words::script().into_bytes())),
        "/Onest.ttf" => ("font/ttf", include_bytes!("../assets/Onest.ttf")),
        "/icon.png" => ("image/png", include_bytes!("../ui/icon.png")),
        "/big-glass.png" => ("image/png", include_bytes!("../ui/big-glass.png")),
        "/big-metal.png" => ("image/png", include_bytes!("../ui/big-metal.png")),
        "/big-ink.png" => ("image/png", include_bytes!("../ui/big-ink.png")),
        "/big-clay.png" => ("image/png", include_bytes!("../ui/big-clay.png")),
        "/big-contrast.svg" => ("image/svg+xml", include_bytes!("../ui/big-contrast.svg")),
        _ => return None,
    };
    Some((kind, bytes.to_vec()))
}

pub fn system_is_dark(mtm: MainThreadMarker) -> bool {
    NSApplication::sharedApplication(mtm).effectiveAppearance().name().to_string().contains("Dark")
}

/// Dark or light: what was chosen for the app window, or else what macOS uses.
fn dark(mtm: MainThreadMarker) -> bool {
    match get(settings::LOOK) {
        1 => false,
        2 => true,
        _ => system_is_dark(mtm),
    }
}

fn agent() -> Option<std::path::PathBuf> {
    Some(std::path::Path::new(&std::env::var_os("HOME")?).join("Library/LaunchAgents/io.github.glide-mac.plist"))
}

fn starts_with_macos() -> bool {
    agent().is_some_and(|f| f.exists())
}

fn start_with_macos(on: bool) {
    let (Some(file), Ok(exe)) = (agent(), std::env::current_exe()) else { return };
    let exe = exe.display().to_string();
    if !on {
        _ = std::fs::remove_file(file);
    // opened right from the download, macOS runs us from a place that is gone the next time
    } else if !exe.contains("/AppTranslocation/") && !exe.starts_with("/Volumes/") {
        let exe = exe.replace('&', "&amp;").replace('<', "&lt;");
        let text = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
             \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>io.github.glide-mac</string>\n\
             <key>ProgramArguments</key><array><string>{exe}</string><string>--quiet</string></array>\n\
             <key>RunAtLoad</key><true/>\n<key>ProcessType</key><string>Interactive</string>\n</dict></plist>\n"
        );
        _ = file.parent().map(std::fs::create_dir_all);
        _ = std::fs::write(file, text);
    }
}

/// What the page shows, as JSON. Every value is a number, except the version.
fn state(mtm: MainThreadMarker) -> String {
    let left = app::focus_left().map_or(0, |l| l.as_millis());
    let mut out = format!("{{\"running\":1,\"startup\":{},\"left\":{left}", starts_with_macos() as u8);
    for (i, key) in KEYS.iter().enumerate() {
        out += &format!(",\"{}\":{}", key.0, get(i));
    }
    out + &format!(",\"dark\":{},\"version\":\"{}\"}}", dark(mtm) as u8, env!("CARGO_PKG_VERSION"))
}

impl Hub {
    pub fn start(mtm: MainThreadMarker, app: App, open: bool) -> Retained<Self> {
        let parts = Parts {
            app: RefCell::new(app),
            status: Default::default(),
            window: Default::default(),
            frames: Default::default(),
            told: Default::default(),
            beats: Default::default(),
        };
        let hub = Hub::alloc(mtm).set_ivars(parts);
        let hub: Retained<Self> = unsafe { msg_send![super(hub), init] };
        let ns = NSApplication::sharedApplication(mtm);
        ns.setDelegate(Some(ProtocolObject::from_ref(&*hub)));
        ns.setMainMenu(Some(&main_menu(mtm)));

        let status = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        if let Some(button) = status.button(mtm) {
            let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(ns_string!("cursorarrow.motionlines"), Some(ns_string!("Glide")));
            match image {
                Some(image) => button.setImage(Some(&image)),
                None => button.setTitle(ns_string!("Glide")),
            }
        }
        let menu = NSMenu::new(mtm);
        menu.setDelegate(Some(ProtocolObject::from_ref(&*hub)));
        status.setMenu(Some(&menu));
        *hub.ivars().status.borrow_mut() = Some(status);

        let beat = unsafe { NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(0.05, &hub, sel!(beat:), None, true) };
        // also while a menu is open or a window is being resized
        unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&beat, NSRunLoopCommonModes) };
        hub.listen();
        if open {
            hub.open_window();
        }
        hub
    }

    /// The mouse wakes us. macOS tells about it without any permission, unlike about the keyboard.
    fn listen(&self) {
        let mask = NSEventMask::MouseMoved
            | NSEventMask::LeftMouseDragged
            | NSEventMask::RightMouseDragged
            | NSEventMask::OtherMouseDragged
            | NSEventMask::LeftMouseDown
            | NSEventMask::RightMouseDown
            | NSEventMask::OtherMouseDown
            | NSEventMask::LeftMouseUp
            | NSEventMask::ScrollWheel;
        // there is one hub, and it stays until the end
        let hub: &'static Hub = unsafe { &*(self as *const Hub) };
        let heard = move |event: &NSEvent| {
            if event.r#type() == NSEventType::ScrollWheel {
                let notch = if event.hasPreciseScrollingDeltas() { 40.0 } else { 1.0 };
                app::WHEEL.fetch_add((event.scrollingDeltaY() / notch * 120.0) as i32, Relaxed);
            }
            hub.keep_drawing(true);
        };
        let elsewhere = RcBlock::new(move |e: NonNull<NSEvent>| heard(unsafe { e.as_ref() }));
        let here = RcBlock::new(move |e: NonNull<NSEvent>| {
            heard(unsafe { e.as_ref() });
            e.as_ptr()
        });
        let all = [NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &elsewhere), unsafe {
            NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &here)
        }];
        std::mem::forget(all);
    }

    fn draw(&self) {
        // macOS can come back to us in the middle of a frame
        let Ok(mut app) = self.ivars().app.try_borrow_mut() else { return };
        let more = app.tick();
        let screen = app.screen_id();
        drop(app);
        let other = self.ivars().frames.borrow().as_ref().is_some_and(|f| Some(f.0) != screen);
        if other {
            self.keep_drawing(false);
        }
        self.keep_drawing(more);
    }

    /// Starts or stops asking for frames.
    fn keep_drawing(&self, on: bool) {
        let Ok(mut frames) = self.ivars().frames.try_borrow_mut() else { return };
        if on == frames.is_some() {
            return;
        }
        if let Some((_, f)) = frames.take() {
            return f.stop();
        }
        let Some(id) = self.ivars().app.try_borrow().ok().and_then(|a| a.screen_id()) else { return };
        let number = |s: &NSScreen| s.deviceDescription().objectForKey(ns_string!("NSScreenNumber")).and_then(|n| n.downcast::<NSNumber>().ok());
        let screens = NSScreen::screens(self.mtm());
        let Some(screen) = screens.iter().find(|s| number(s).is_some_and(|n| n.as_u32() == id)) else { return };
        let (most, run_loop) = (screen.maximumFramesPerSecond().max(30), NSRunLoop::mainRunLoop());
        *frames = Some((id, unsafe {
            if screen.respondsToSelector(sel!(displayLinkWithTarget:selector:)) {
                let link = screen.displayLinkWithTarget_selector(self, sel!(frame:));
                let most = most as f32;
                link.setPreferredFrameRateRange(CAFrameRateRange { minimum: most.min(60.0), maximum: most, preferred: most });
                link.addToRunLoop_forMode(&run_loop, NSRunLoopCommonModes);
                Frames::Link(link)
            } else {
                let pause = 1.0 / most as f64;
                let timer = NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(pause, self, sel!(frame:), None, true);
                run_loop.addTimer_forMode(&timer, NSRunLoopCommonModes);
                Frames::Timer(timer)
            }
        }));
    }

    fn fill(&self, menu: &NSMenu) {
        menu.removeAllItems();
        let mtm = self.mtm();
        let add = |menu: &NSMenu, name: &str, tag: isize, ticked: bool| {
            let item = NSMenuItem::new(mtm);
            item.setTitle(&NSString::from_str(name));
            item.setTag(tag);
            item.setState(if ticked { NSControlStateValueOn } else { NSControlStateValueOff });
            unsafe {
                item.setTarget(Some(self));
                item.setAction(Some(sel!(pick:)));
            }
            menu.addItem(&item);
            item
        };
        // macOS shows the shortcut; it only works by itself while this menu is open, otherwise app.rs hears it
        let key = |item: &NSMenuItem, key: &str, switch: usize| {
            if is(settings::SHORTCUTS) && is(switch) {
                item.setKeyEquivalent(&NSString::from_str(key));
                item.setKeyEquivalentModifierMask(NSEventModifierFlags::Control | NSEventModifierFlags::Option);
            }
        };
        let line = || menu.addItem(&NSMenuItem::separatorItem(mtm));
        add(menu, &format!("{}…", word("settings")), SETTINGS, false);
        key(&add(menu, word("glide_cursor"), TOGGLE, is(settings::ON)), "g", settings::KEY_GLIDE);
        let focus = if app::focus_left().is_none() { "menu_focus_start" } else { "menu_focus_stop" };
        key(&add(menu, word(focus), FOCUS, false), "f", settings::KEY_FOCUS);
        line();
        for (i, name) in ["glass", "metal", "ink", "clay", "custom"].into_iter().enumerate() {
            add(menu, word(name), MATERIAL + i as isize, !is(settings::CONTRAST) && get(settings::MATERIAL) as usize == i);
        }
        add(menu, word("contrast"), CONTRAST, is(settings::CONTRAST));
        line();
        for (i, name) in ["crisp", "smooth", "liquid"].into_iter().enumerate() {
            add(menu, word(name), FEEL + i as isize, get(settings::FEEL) as usize == i);
        }
        line();
        let sizes = NSMenu::new(mtm);
        for percent in [75, 100, 150, 200, 300] {
            add(&sizes, &format!("{percent}%"), PERCENT + percent, get(settings::SIZE) as isize == percent);
        }
        add(menu, word("size"), 0, false).setSubmenu(Some(&sizes));
        line();
        add(menu, word("quit"), QUIT, false);
    }

    fn quit(&self) {
        NSApplication::sharedApplication(self.mtm()).terminate(None);
    }

    pub fn open_window(&self) {
        let mtm = self.mtm();
        if self.ivars().window.borrow().is_none() {
            let made = self.make_window();
            *self.ivars().window.borrow_mut() = Some(made);
        }
        let window = self.ivars().window.borrow().as_ref().map(|w| w.0.clone());
        let Some(window) = window else { return };
        if !window.isVisible() {
            window.center();
        }
        window.makeKeyAndOrderFront(None);
        #[allow(deprecated)] // its successor only asks, and the other app would have to agree
        NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
        self.tell_page(true);
    }

    fn make_window(&self) -> (Retained<NSWindow>, Retained<WKWebView>) {
        let mtm = self.mtm();
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable
            | NSWindowStyleMask::FullSizeContentView;
        let size = NSRect::new(NSPoint::ZERO, NSSize::new(980.0, 640.0));
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(mtm), size, style, NSBackingStoreType::Buffered, false)
        };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(ns_string!("Glide"));
        window.setTitlebarAppearsTransparent(true);
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        window.setContentMinSize(NSSize::new(560.0, 500.0));
        let view = unsafe {
            let config = WKWebViewConfiguration::new(mtm);
            config.setURLSchemeHandler_forURLScheme(Some(ProtocolObject::from_ref(self)), ns_string!("glide"));
            let content = config.userContentController();
            content.addScriptMessageHandler_name(ProtocolObject::from_ref(self), ns_string!("ipc"));
            let bridge = ns_string!("window.ipc={postMessage:m=>webkit.messageHandlers.ipc.postMessage(m)}");
            let when = WKUserScriptInjectionTime::AtDocumentStart;
            let script = WKUserScript::initWithSource_injectionTime_forMainFrameOnly(WKUserScript::alloc(mtm), bridge, when, true);
            content.addUserScript(&script);
            let view = WKWebView::initWithFrame_configuration(WKWebView::alloc(mtm), size, &config);
            view.setNavigationDelegate(Some(ProtocolObject::from_ref(self)));
            let home = NSURL::URLWithString(ns_string!("glide://localhost/window")).unwrap();
            view.loadRequest(&NSURLRequest::requestWithURL(&home));
            view
        };
        window.setContentView(Some(&view));
        (window, view)
    }

    /// Shortcuts and the menu change things too; the page only hears about it when something is different.
    fn tell_page(&self, fresh: bool) {
        let window = self.ivars().window.borrow();
        let Some((window, view)) = window.as_ref().filter(|w| w.0.isVisible()) else { return };
        let now = state(self.mtm());
        // the clock runs by itself in the page, so only whether it runs is news
        let but_the_clock: String = now.split(',').map(|p| if p.starts_with("\"left\":") && p != "\"left\":0" { "on" } else { p }).collect();
        if fresh || but_the_clock != *self.ivars().told.borrow() {
            *self.ivars().told.borrow_mut() = but_the_clock;
            let name = unsafe { if dark(self.mtm()) { NSAppearanceNameDarkAqua } else { NSAppearanceNameAqua } };
            window.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
            let script = NSString::from_str(&format!("typeof update==='function'&&update({now})"));
            unsafe { view.evaluateJavaScript_completionHandler(&script, None) };
        }
    }

    /// Commands from the page: "set name value", "focus seconds", "startup 0 or 1" and a few words.
    fn obey(&self, command: &str) {
        let words: Vec<&str> = command.split(' ').collect();
        let number = |n: usize| words.get(n).and_then(|v| v.parse::<u32>().ok());
        let window = self.ivars().window.borrow().as_ref().map(|w| w.0.clone());
        match (words[0], number(1), number(2)) {
            ("set", _, Some(value)) => {
                let Some(key) = KEYS.iter().position(|k| Some(&k.0) == words.get(1)) else { return };
                settings::set(key, value);
                if key == settings::BEND && value != 0 && !crate::eye::allowed() {
                    CGRequestScreenCaptureAccess(); // macOS explains it, and opens its settings
                }
            }
            ("focus", Some(seconds), _) => app::focus(seconds),
            ("startup", Some(on), _) => start_with_macos(on != 0),
            ("quit", ..) => self.quit(),
            ("pick", ..) => self.pick_colour(),
            ("win", ..) => {
                let Some(window) = window else { return };
                match words.get(1) {
                    Some(&"max") => window.zoom(None),
                    Some(&"drag") => {
                        if let Some(event) = NSApplication::sharedApplication(self.mtm()).currentEvent() {
                            window.performWindowDragWithEvent(&event);
                        }
                    }
                    _ => {} // ready
                }
            }
            _ => {}
        }
        self.tell_page(true);
    }

    /// A colour from anywhere on the screen, chosen with the magnifier of macOS.
    fn pick_colour(&self) {
        let picked = RcBlock::new(|colour: *mut NSColor| {
            let rgb = unsafe { colour.as_ref() }.and_then(|c| c.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()));
            if let Some(c) = rgb {
                let part = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
                settings::set(settings::COLOR, part(c.redComponent()) << 16 | part(c.greenComponent()) << 8 | part(c.blueComponent()));
            }
        });
        let sampler = NSColorSampler::new();
        unsafe { sampler.showSamplerWithSelectionHandler(&picked) };
    }
}

/// Never seen, but without it Command + C, V, A, W and Q would do nothing in the app window.
fn main_menu(mtm: MainThreadMarker) -> Retained<NSMenu> {
    let all = NSMenu::new(mtm);
    let menus: [&[(&str, objc2::runtime::Sel, &str)]; 2] = [
        &[("Close", sel!(performClose:), "w"), ("Quit", sel!(terminate:), "q")],
        &[
            ("Undo", sel!(undo:), "z"),
            ("Cut", sel!(cut:), "x"),
            ("Copy", sel!(copy:), "c"),
            ("Paste", sel!(paste:), "v"),
            ("Select All", sel!(selectAll:), "a"),
        ],
    ];
    for items in menus {
        let (top, menu) = (NSMenuItem::new(mtm), NSMenu::new(mtm));
        for (name, action, key) in items {
            let item = NSMenuItem::new(mtm);
            item.setTitle(&NSString::from_str(name));
            item.setKeyEquivalent(&NSString::from_str(key));
            unsafe { item.setAction(Some(*action)) };
            menu.addItem(&item);
        }
        top.setSubmenu(Some(&menu));
        all.addItem(&top);
    }
    all
}
