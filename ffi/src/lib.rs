//! C interface to the solver for iOS apps, declared in `include/CFSolve.h`.

use std::ffi::{CStr, CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use cfsolve::{Browser, Clearance, Error, Options, Url};
use serde_json::json;
use tokio::runtime::{Builder, Runtime};
use tokio::sync::Notify;

static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| {
    Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("cfsolve")
        .enable_all()
        .build()
        .expect("the solver's runtime starts")
});

/// The values of `CFSStatus`.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ok = 0,
    Config = 1,
    Network = 2,
    Rejected = 3,
    Blocked = 4,
    NotChallenged = 5,
    Unsupported = 6,
    TimedOut = 7,
    Cancelled = 8,
    Internal = 9,
}

type Callback = extern "C" fn(*mut c_void, Status, *const c_char);

pub struct CfsBrowser(Arc<Browser>);

pub struct CfsTask(Arc<Notify>);

/// The caller's context, which the header allows to be used on another thread.
struct Context(*mut c_void);

// SAFETY: the pointer is only handed back to the caller's callback.
unsafe impl Send for Context {}

impl Context {
    fn finish(self, callback: Callback, status: Status, text: &str) {
        callback(self.0, status, c_string(text).as_ptr());
    }
}

/// `text` up to its first NUL byte.
fn c_string(text: &str) -> CString {
    let text = text.split('\0').next().unwrap_or_default();
    CString::new(text).unwrap_or_default()
}

/// # Safety
/// `text` must be a valid C string.
unsafe fn string(text: *const c_char) -> String {
    // SAFETY: the caller guarantees it.
    unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned()
}

fn status(error: &Error) -> Status {
    match error {
        Error::Config(_) => Status::Config,
        Error::Network(_) => Status::Network,
        Error::Rejected { .. } => Status::Rejected,
        Error::Blocked { .. } => Status::Blocked,
        Error::NotChallenged => Status::NotChallenged,
        _ => Status::Unsupported,
    }
}

fn describe(cleared: &Clearance) -> String {
    let cookies: Vec<String> = cleared.cookies.iter().map(ToString::to_string).collect();
    json!({ "url": cleared.page.url.as_str(), "setCookies": cookies }).to_string()
}

async fn clear(browser: Arc<Browser>, url: String, timeout: Duration) -> (Status, String) {
    let url: Url = match url.parse() {
        Ok(url) => url,
        Err(error) => return (Status::Config, format!("invalid URL: {error}")),
    };
    let options = Options::default();
    match tokio::time::timeout(timeout, browser.clear(&url, &options)).await {
        Ok(Ok(cleared)) => (Status::Ok, describe(&cleared)),
        Ok(Err(error)) => (status(&error), format!("{error:#}")),
        Err(_) => (Status::TimedOut, "the solve timed out".to_owned()),
    }
}

/// # Safety
/// `path` must be a valid C string and `error` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cfs_browser_load(
    path: *const c_char,
    error: *mut *mut c_char,
) -> *mut CfsBrowser {
    // SAFETY: the caller guarantees it.
    let path = unsafe { string(path) };
    let message = match catch_unwind(|| Browser::read(&path)) {
        Ok(Ok(browser)) => return Box::into_raw(Box::new(CfsBrowser(Arc::new(browser)))),
        Ok(Err(failure)) => format!("{failure:#}"),
        Err(_) => "the solver panicked while loading the profile".to_owned(),
    };
    // SAFETY: the caller guarantees it.
    unsafe { *error = c_string(&message).into_raw() };
    std::ptr::null_mut()
}

/// # Safety
/// `browser` must come from [`cfs_browser_load`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cfs_browser_user_agent(browser: *const CfsBrowser) -> *mut c_char {
    // SAFETY: the caller guarantees it.
    let browser = unsafe { &*browser };
    browser
        .0
        .user_agent()
        .map_or(std::ptr::null_mut(), |agent| c_string(agent).into_raw())
}

/// # Safety
/// `browser` must be null or come from [`cfs_browser_load`], and not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cfs_browser_free(browser: *mut CfsBrowser) {
    if !browser.is_null() {
        // SAFETY: the caller guarantees it.
        drop(unsafe { Box::from_raw(browser) });
    }
}

/// # Safety
/// `browser` must come from [`cfs_browser_load`], `url` must be a valid C string, and `context`
/// must be usable from another thread until `callback` runs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cfs_clear(
    browser: *const CfsBrowser,
    url: *const c_char,
    timeout_ms: u32,
    context: *mut c_void,
    callback: Callback,
) -> *mut CfsTask {
    // SAFETY: the caller guarantees it.
    let (browser, url) = unsafe { (Arc::clone(&(*browser).0), string(url)) };
    let cancel = Arc::new(Notify::new());
    let cancelled = Arc::clone(&cancel);
    let context = Context(context);
    // A task of its own, so that a panic in the solver ends only that task.
    let mut solve = RUNTIME.spawn(clear(
        browser,
        url,
        Duration::from_millis(timeout_ms.into()),
    ));
    RUNTIME.spawn(async move {
        let (status, text) = tokio::select! {
            biased;
            finished = &mut solve => finished
                .unwrap_or_else(|_| (Status::Internal, "the solver panicked".to_owned())),
            () = cancelled.notified() => {
                solve.abort();
                (Status::Cancelled, "cancelled".to_owned())
            }
        };
        context.finish(callback, status, &text);
    });
    Box::into_raw(Box::new(CfsTask(cancel)))
}

/// # Safety
/// `task` must come from [`cfs_clear`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cfs_task_cancel(task: *const CfsTask) {
    // SAFETY: the caller guarantees it. `notify_one` is remembered if nothing waits yet.
    let _ = catch_unwind(AssertUnwindSafe(|| unsafe { &*task }.0.notify_one()));
}

/// # Safety
/// `task` must be null or come from [`cfs_clear`], and not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cfs_task_free(task: *mut CfsTask) {
    if !task.is_null() {
        // SAFETY: the caller guarantees it.
        drop(unsafe { Box::from_raw(task) });
    }
}

/// # Safety
/// `string` must be null or come from this library, and not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cfs_string_free(string: *mut c_char) {
    if !string.is_null() {
        // SAFETY: the caller guarantees it.
        drop(unsafe { CString::from_raw(string) });
    }
}
