//! A look at the screen behind the cursor, for the glass to bend. macOS hands over each new picture of the screen without
//! our own window in it. Only the newest one is kept, in memory, and nothing is stored or sent anywhere.
//! Runs only while "Bend what is behind" is on and macOS gave its permission.

use crate::app::Screen;
use crate::shape::Behind;
use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send};
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{CGPreflightScreenCaptureAccess, kCGColorSpaceSRGB};
use objc2_core_media::{CMSampleBuffer, CMTime};
use objc2_core_video::*;
use objc2_foundation::{NSArray, NSError};
use objc2_screen_capture_kit::*;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Shared {
    picture: Mutex<Option<CFRetained<CVPixelBuffer>>>,
    /// Goes up with every new picture.
    serial: AtomicU32,
    /// Nobody wants it any more.
    over: AtomicBool,
    /// It could not start, or macOS ended it.
    failed: AtomicBool,
    stream: Mutex<Option<Stream>>,
}

// SAFETY: a pixel buffer and a stream may be used from any thread, and the mutexes let in one at a time
unsafe impl Send for Shared {}
unsafe impl Sync for Shared {}

struct Stream(Retained<SCStream>, #[allow(dead_code)] Retained<Receiver>);

define_class!(
    // SAFETY: NSObject asks nothing of its subclasses, and Receiver has no Drop
    #[unsafe(super(NSObject))]
    #[name = "GlideReceiver"]
    #[ivars = Arc<Shared>]
    struct Receiver;

    unsafe impl NSObjectProtocol for Receiver {}

    unsafe impl SCStreamOutput for Receiver {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        unsafe fn output(&self, _: &SCStream, sample: &CMSampleBuffer, _: SCStreamOutputType) {
            // nothing new on the screen comes without a picture
            if let Some(picture) = unsafe { sample.image_buffer() } {
                *self.ivars().picture.lock().unwrap() = Some(picture);
                self.ivars().serial.fetch_add(1, Relaxed);
            }
        }
    }

    unsafe impl SCStreamDelegate for Receiver {
        #[unsafe(method(stream:didStopWithError:))]
        unsafe fn stopped(&self, _: &SCStream, _: &NSError) {
            self.ivars().failed.store(true, Relaxed);
        }
    }
);

#[derive(Default)]
pub struct Eye {
    now: Option<(u32, Arc<Shared>)>,
    retry: Option<Instant>,
}

pub fn allowed() -> bool {
    CGPreflightScreenCaptureAccess()
}

impl Eye {
    /// Watches this screen, without the window with this number. Cheap to call again and again.
    pub fn open(&mut self, screen: &Screen, window: u32) {
        if let Some((id, shared)) = &self.now {
            if shared.failed.load(Relaxed) {
                self.close();
                self.retry = Some(Instant::now() + Duration::from_secs(3));
            } else if *id == screen.id {
                return;
            }
        }
        if self.retry.is_some_and(|t| Instant::now() < t) {
            return;
        }
        self.close();
        let shared = Arc::new(Shared::default());
        self.now = Some((screen.id, shared.clone()));
        let (id, size) = (screen.id, screen.pixels());
        let ready = RcBlock::new(move |content: *mut SCShareableContent, _: *mut NSError| {
            let started = unsafe { content.as_ref() }.and_then(|c| unsafe { start(&shared, c, id, window, size) });
            if started.is_none() {
                shared.failed.store(true, Relaxed);
            }
        });
        unsafe { SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(false, false, &ready) };
    }

    pub fn close(&mut self) {
        if let Some((_, shared)) = self.now.take() {
            let mut stream = shared.stream.lock().unwrap();
            shared.over.store(true, Relaxed);
            if let Some(s) = stream.take() {
                unsafe { s.0.stopCaptureWithCompletionHandler(None) };
            }
        }
    }

    pub fn serial(&self) -> u32 {
        self.now.as_ref().map_or(0, |n| n.1.serial.load(Relaxed))
    }

    /// A piece of the newest picture. `area` is left, top, right and bottom in pixels, like everything on the screen.
    pub fn cut(&self, screen: &Screen, area: [f32; 4]) -> Option<Behind> {
        let (id, shared) = self.now.as_ref()?;
        let picture = shared.picture.lock().unwrap().clone().filter(|_| *id == screen.id)?;
        let (left, top) = (screen.corner().0 as i32, screen.corner().1 as i32);
        unsafe { CVPixelBufferLockBaseAddress(&picture, CVPixelBufferLockFlags::ReadOnly) };
        let (w, h) = (CVPixelBufferGetWidth(&picture) as i32, CVPixelBufferGetHeight(&picture) as i32);
        let (wide, base) = (CVPixelBufferGetBytesPerRow(&picture), CVPixelBufferGetBaseAddress(&picture) as *const u8);
        let x = (area[0].floor() as i32 - left).clamp(0, w);
        let y = (area[1].floor() as i32 - top).clamp(0, h);
        let (x1, y1) = ((area[2].ceil() as i32 - left).clamp(x, w), (area[3].ceil() as i32 - top).clamp(y, h));
        let any = !base.is_null() && x1 - x > 1 && y1 - y > 1 && wide >= w as usize * 4;
        let piece = any.then(|| {
            let mut px = Vec::with_capacity(((x1 - x) * (y1 - y)) as usize);
            for line in y..y1 {
                // SAFETY: clamped to the picture above, which stays locked until the end. Rows are 16 byte aligned
                let row = unsafe { std::slice::from_raw_parts(base.add(line as usize * wide).cast::<u32>(), w as usize) };
                px.extend(row[x as usize..x1 as usize].iter().map(|p| p & 0xFFFFFF));
            }
            Behind { x: x + left, y: y + top, w: x1 - x, h: y1 - y, px }
        });
        unsafe { CVPixelBufferUnlockBaseAddress(&picture, CVPixelBufferLockFlags::ReadOnly) };
        piece
    }
}

unsafe fn start(shared: &Arc<Shared>, content: &SCShareableContent, id: u32, window: u32, (w, h): (usize, usize)) -> Option<()> {
    unsafe {
        let display = content.displays().iter().find(|d| d.displayID() == id)?;
        // without it we would see ourselves, and the glass would feed on its own picture
        let ours = content.windows().iter().find(|w| w.windowID() == window)?;
        let ours = NSArray::from_retained_slice(&[ours]);
        let filter = SCContentFilter::initWithDisplay_excludingWindows(SCContentFilter::alloc(), &display, &ours);
        let config = SCStreamConfiguration::new();
        config.setWidth(w);
        config.setHeight(h);
        config.setShowsCursor(false);
        config.setPixelFormat(kCVPixelFormatType_32BGRA);
        config.setColorSpaceName(kCGColorSpaceSRGB);
        config.setMinimumFrameInterval(CMTime::new(1, 60));
        config.setQueueDepth(4);
        let receiver = Receiver::alloc().set_ivars(shared.clone());
        let receiver: Retained<Receiver> = msg_send![super(receiver), init];
        let delegate = ProtocolObject::from_ref(&*receiver);
        let stream = SCStream::initWithFilter_configuration_delegate(SCStream::alloc(), &filter, &config, Some(delegate));
        let queue = DispatchQueue::new("glide.eye", None);
        let output = ProtocolObject::from_ref(&*receiver);
        stream.addStreamOutput_type_sampleHandlerQueue_error(output, SCStreamOutputType::Screen, Some(&queue)).ok()?;
        let mut place = shared.stream.lock().unwrap();
        if shared.over.load(Relaxed) {
            return Some(());
        }
        let theirs = shared.clone();
        let started = RcBlock::new(move |error: *mut NSError| {
            if !error.is_null() {
                theirs.failed.store(true, Relaxed);
            }
        });
        stream.startCaptureWithCompletionHandler(Some(&started));
        *place = Some(Stream(stream, receiver));
        Some(())
    }
}
