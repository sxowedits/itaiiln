//! One click-through window as large as the screen, with a layer for each thing drawn on it. Moving a layer and giving it
//! a new picture happens in the same frame, which moving a window does not.

use crate::app::Screen;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSBackingStoreType, NSColor, NSPanel, NSWindowCollectionBehavior, NSWindowStyleMask};
use objc2_core_foundation::{CFData, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGDataProvider, CGImage, CGImageAlphaInfo, CGShieldingWindowLevel,
    kCGColorSpaceSRGB,
};
use objc2_quartz_core::{CALayer, CATransaction};
use tiny_skia::{Pixmap, PixmapMut};

/// The layers, from back to front.
pub const EFFECTS: usize = 0;
pub const TAG: usize = 1;
pub const CURSOR: usize = 2;
pub const DOT: usize = 3;

pub struct Overlay {
    pub window: Retained<NSPanel>,
    layers: [Retained<CALayer>; 4],
    shown: [bool; 4],
    visible: bool,
    /// Where its corner is in pixels, its height in points, and pixels to a point.
    corner: (f64, f64),
    tall: f64,
    scale: f64,
}

pub fn image(pic: &Pixmap) -> Option<objc2_core_foundation::CFRetained<CGImage>> {
    let (w, h) = (pic.width() as usize, pic.height() as usize);
    let provider = CGDataProvider::with_cf_data(Some(&CFData::from_bytes(pic.data())))?;
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
    let info = CGBitmapInfo(CGImageAlphaInfo::PremultipliedLast.0);
    let intent = CGColorRenderingIntent::RenderingIntentDefault;
    unsafe { CGImage::new(w, h, 8, 32, w * 4, Some(&space), info, Some(&provider), std::ptr::null(), false, intent) }
}

impl Overlay {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        let (small, buffered) = (CGRect::new(CGPoint::ZERO, CGSize::new(10.0, 10.0)), NSBackingStoreType::Buffered);
        let window = NSPanel::initWithContentRect_styleMask_backing_defer(NSPanel::alloc(mtm), small, style, buffered, false);
        unsafe { window.setReleasedWhenClosed(false) };
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setHasShadow(false);
        window.setIgnoresMouseEvents(true);
        window.setHidesOnDeactivate(false);
        window.setCanHide(false);
        window.setLevel(CGShieldingWindowLevel() as isize); // over menus, the Dock and full screen apps
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        let root = CALayer::new();
        let layers = [(); 4].map(|_| CALayer::new());
        layers.iter().for_each(|l| {
            l.setHidden(true);
            root.addSublayer(l);
        });
        let view = window.contentView().unwrap();
        view.setLayer(Some(&root));
        view.setWantsLayer(true);
        Overlay { window, layers, shown: [false; 4], visible: false, corner: (0.0, 0.0), tall: 10.0, scale: 1.0 }
    }

    /// Everything drawn inside reaches the screen at once, and without macOS animating it.
    pub fn frame<T>(&mut self, draw: impl FnOnce(&mut Self) -> T) -> T {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let out = draw(self);
        CATransaction::commit();
        out
    }

    pub fn cover(&mut self, screen: &Screen) {
        self.window.setFrame_display(screen.frame, false);
        (self.corner, self.tall, self.scale) = (screen.corner(), screen.frame.size.height, screen.scale);
    }

    /// Lets `draw` fill a clear picture `w` by `h`, then shows it with its corner at `x`, `y`. All in pixels.
    pub fn paint(&mut self, layer: usize, (x, y, w, h): (i32, i32, i32, i32), opacity: f32, draw: impl FnOnce(&mut PixmapMut)) {
        let Some(mut pic) = Pixmap::new(w.max(0) as u32, h.max(0) as u32) else { return };
        draw(&mut pic.as_mut());
        let Some(image) = image(&pic) else { return };
        let (s, l) = (self.scale, &self.layers[layer]);
        let (left, top) = ((x as f64 - self.corner.0) / s, (y as f64 - self.corner.1) / s);
        let (wide, high) = (w as f64 / s, h as f64 / s);
        // layers count from the bottom
        l.setFrame(CGRect::new(CGPoint::new(left, self.tall - top - high), CGSize::new(wide, high)));
        l.setOpacity(opacity);
        unsafe { l.setContents(Some(image.as_ref())) };
        if !std::mem::replace(&mut self.shown[layer], true) {
            l.setHidden(false);
        }
        if !std::mem::replace(&mut self.visible, true) {
            self.window.orderFrontRegardless();
        }
    }

    pub fn hide(&mut self, layer: usize) {
        if std::mem::take(&mut self.shown[layer]) {
            self.layers[layer].setHidden(true);
            unsafe { self.layers[layer].setContents(None) };
        }
    }

    pub fn leave(&mut self) {
        (0..4).for_each(|l| self.hide(l));
        if std::mem::take(&mut self.visible) {
            self.window.orderOut(None);
        }
    }
}
