//! Exercise the WebKit exception path with the application's release profile.

#[cfg(target_os = "macos")]
fn main() {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, ProtocolObject};
    use objc2::msg_send;
    use objc2_web_kit::WKURLSchemeTask;
    use std::ffi::{c_char, c_int, c_void, CString};
    use std::panic::AssertUnwindSafe;

    extern "C" {
        fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    }

    let library = CString::new(std::env::var("HGHUB_WEBKIT_TEST_LIBRARY").unwrap()).unwrap();
    let handle = unsafe { dlopen(library.as_ptr(), 2) }; // RTLD_NOW
    assert!(!handle.is_null(), "failed to load the cancelled task fixture");
    let class = AnyClass::get(c"HGHCancelledTask").expect("missing cancelled task fixture");
    let object: Retained<AnyObject> = unsafe { msg_send![class, new] };
    // HGHCancelledTask conforms to WKURLSchemeTask and throws from didFinish.
    let task = unsafe {
        &*Retained::as_ptr(&object).cast::<ProtocolObject<dyn WKURLSchemeTask>>()
    };
    let result = objc2::exception::catch(AssertUnwindSafe(|| unsafe { task.didFinish() }));
    assert!(result.is_err(), "the cancelled task exception was not caught");
    println!("cancelled WebKit task exception was caught");
}

#[cfg(not(target_os = "macos"))]
fn main() {
    panic!("this regression test requires macOS WebKit");
}
