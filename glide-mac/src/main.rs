//! Glide for macOS. The motion and the drawing (glide, shape, fx, text) are the same as on Windows, line for line.

mod app;
mod eye;
mod fx;
mod glide;
mod mic;
mod overlay;
mod sense;
mod settings;
#[allow(dead_code)] // what only the Windows cursors need
mod shape;
mod sys;
mod text;
mod ui;
mod words;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use objc2_foundation::{NSActivityOptions, NSProcessInfo, ns_string};

fn main() {
    // end at once when something breaks, and macOS brings the normal cursor back
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |what| {
        report(what);
        std::process::abort();
    }));
    let mtm = MainThreadMarker::new().expect("main runs on the main thread");
    let flag = std::env::args().nth(1);
    let first_time = !settings::load();
    if flag.as_deref() == Some("--probe") {
        return app::probe(mtm);
    }
    settings::set(settings::ON, 1);
    let ns = NSApplication::sharedApplication(mtm);
    ns.setActivationPolicy(NSApplicationActivationPolicy::Accessory); // no icon in the Dock
    // or macOS would slow us down, because it sees no window of ours in use
    let options = NSActivityOptions::UserInitiatedAllowingIdleSystemSleep;
    let _awake = NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, ns_string!("Drawing the cursor"));
    let open = first_time && flag.as_deref() != Some("--quiet") || flag.as_deref() == Some("--window");
    let _hub = ui::Hub::start(mtm, app::App::new(mtm), open);
    ns.run();
}
