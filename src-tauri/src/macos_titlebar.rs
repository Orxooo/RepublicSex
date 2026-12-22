//! Keep the native macOS frame and window buttons aligned with the web title bar.

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::{rc::Retained, MainThreadMarker};
use objc2_app_kit::{
    NSColor, NSView, NSViewFrameDidChangeNotification, NSWindow, NSWindowButton, NSWindowStyleMask,
};
use objc2_foundation::{NSNotification, NSNotificationCenter};
use std::ptr::NonNull;
use tauri::{Manager, WebviewWindow, WebviewWindowBuilder};

// Logical points. Keep the title height in sync with .win-titlebar in src/index.css.
const TITLEBAR_HEIGHT: f64 = 68.0;
const WINDOW_RADIUS: f64 = 32.0;

fn native_window(window: &WebviewWindow) -> Option<Retained<NSWindow>> {
    let _mtm = MainThreadMarker::new()?;
    let ptr = window.ns_window().ok()?;
    // SAFETY: Tauri owns this NSWindow. Retain it on the main thread for the layout pass.
    unsafe { Retained::retain(ptr.cast::<NSWindow>()) }
}

fn layout(window: &NSWindow) -> Option<Retained<NSView>> {
    let fullscreen = window.styleMask().contains(NSWindowStyleMask::FullScreen);
    // SAFETY: read the enclosing frame view of the live window on the AppKit thread.
    let frame_view = unsafe { window.contentView()?.superview() }?;
    frame_view.setWantsLayer(true);
    if let Some(layer) = frame_view.layer() {
        let radius = if fullscreen { 0.0 } else { WINDOW_RADIUS };
        if layer.cornerRadius() != radius || !layer.masksToBounds() {
            layer.setCornerRadius(radius);
            layer.setMasksToBounds(true);
            window.invalidateShadow();
        }
    }
    if fullscreen {
        return None;
    }
    let close = window.standardWindowButton(NSWindowButton::CloseButton)?;
    // SAFETY: both parent views belong to the standard title bar, as in Tao's inset logic.
    let bar = unsafe { close.superview()?.superview() }?;
    let rect = close.convertRect_toView(close.bounds(), None);
    let center = window.frame().size.height - rect.origin.y - rect.size.height / 2.0;
    let delta = (TITLEBAR_HEIGHT / 2.0 - center).round();
    if delta != 0.0 {
        let mut frame = bar.frame();
        frame.size.height += delta;
        frame.origin.y -= delta;
        bar.setFrame(frame);
    }
    Some(bar)
}

pub fn create_main_window(app: &tauri::App) -> tauri::Result<()> {
    let Some(config) = app.config().app.windows.iter().find(|w| w.label == "main") else {
        return Ok(());
    };
    let window = WebviewWindowBuilder::from_config(app.handle(), config)?.build()?;
    let Some(native) = native_window(&window) else { return Ok(()) };
    native.setOpaque(false);
    native.setBackgroundColor(Some(&NSColor::clearColor()));

    // Centering an odd width on Retina can round both edges out by half a point.
    let mut frame = native.frame();
    if (frame.size.width - config.width).abs() <= 1.0
        && (frame.size.height - config.height).abs() <= 1.0
    {
        frame.size.width = config.width;
        frame.size.height = config.height;
        native.setFrame_display(frame, true);
    }

    let Some(bar) = layout(&native) else { return Ok(()) };
    bar.setPostsFrameChangedNotifications(true);
    // AppKit can reset its title bar after the resize event. Correct the final frame
    // on the next main-loop pass, without changing the native button spacing.
    let handle = app.handle().clone();
    let align = RcBlock::new(move |_: NonNull<NSNotification>| {
        let handle = handle.clone();
        DispatchQueue::main().exec_async(move || {
            if let Some(window) = handle.get_webview_window("main").and_then(|w| native_window(&w)) {
                layout(&window);
            }
        });
    });
    // SAFETY: scoped to the main window's bar. NotificationCenter retains the copied block
    // for this single-window app's lifetime. No borrowed native pointers escape.
    unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSViewFrameDidChangeNotification), Some(&bar), None, &align,
        );
    }
    Ok(())
}
