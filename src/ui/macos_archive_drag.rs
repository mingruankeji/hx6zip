use std::{
    ffi::{CStr, CString, c_char, c_void},
    os::unix::ffi::OsStrExt,
    path::PathBuf,
    ptr::NonNull,
    sync::mpsc::{self, Receiver, Sender},
};

use anyhow::{Context as _, Result, bail};
use gpui_kit::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::macos_drag_job::Message;

unsafe extern "C" {
    fn hx6_mac_drag_capture_event() -> *mut c_void;
    fn hx6_mac_drag_release_event(event: *mut c_void);
    fn hx6_mac_drag_begin(
        view: *mut c_void,
        event: *mut c_void,
        names: *const *const c_char,
        directories: *const u8,
        count: usize,
        concurrency: usize,
        context: *mut c_void,
    ) -> bool;
}

pub(super) struct MouseDown(NonNull<c_void>);

impl MouseDown {
    pub(super) fn capture() -> Option<Self> {
        NonNull::new(unsafe { hx6_mac_drag_capture_event() }).map(Self)
    }
}

impl Drop for MouseDown {
    fn drop(&mut self) {
        unsafe { hx6_mac_drag_release_event(self.0.as_ptr()) };
    }
}

struct NativeContext {
    sender: Sender<Message>,
}

pub(super) fn begin(
    window: &Window,
    event: &MouseDown,
    entries: &[(String, bool)],
    concurrency: usize,
) -> Result<Receiver<Message>> {
    let handle = HasWindowHandle::window_handle(window).context("无法获取主窗口")?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        bail!("主窗口不是 macOS 窗口");
    };
    let names = entries
        .iter()
        .map(|(name, _)| CString::new(name.as_bytes()).context("拖放文件名包含无效字符"))
        .collect::<Result<Vec<_>>>()?;
    let pointers = names.iter().map(|name| name.as_ptr()).collect::<Vec<_>>();
    let directories = entries
        .iter()
        .map(|(_, directory)| u8::from(*directory))
        .collect::<Vec<_>>();
    let (sender, receiver) = mpsc::channel();
    let context = Box::into_raw(Box::new(NativeContext { sender })).cast();
    let started = unsafe {
        hx6_mac_drag_begin(
            handle.ns_view.as_ptr(),
            event.0.as_ptr(),
            pointers.as_ptr(),
            directories.as_ptr(),
            entries.len(),
            concurrency,
            context,
        )
    };
    if !started {
        bail!("无法启动 macOS 文件拖放");
    }
    Ok(receiver)
}

fn error_pointer(message: String) -> *mut c_char {
    CString::new(message.replace('\0', "�"))
        .expect("NUL characters were removed")
        .into_raw()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hx6_mac_drag_write(
    context: *mut c_void,
    index: usize,
    path: *const c_char,
) -> *mut c_char {
    let result = std::panic::catch_unwind(|| -> Result<()> {
        let context =
            unsafe { context.cast::<NativeContext>().as_ref() }.context("macOS 拖放上下文无效")?;
        if path.is_null() {
            bail!("macOS 拖放目标路径无效");
        }
        let bytes = unsafe { CStr::from_ptr(path) }.to_bytes();
        let target = PathBuf::from(std::ffi::OsStr::from_bytes(bytes));
        let (response, receiver) = mpsc::channel();
        context
            .sender
            .send(Message::Write {
                index,
                target,
                response,
            })
            .context("拖放任务已结束")?;
        receiver
            .recv()
            .context("拖放任务未返回结果")?
            .map_err(anyhow::Error::msg)
    });
    match result {
        Ok(Ok(())) => std::ptr::null_mut(),
        Ok(Err(error)) => error_pointer(format!("{error:#}")),
        Err(_) => error_pointer("拖放任务异常退出".to_owned()),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hx6_mac_drag_free_error(error: *mut c_char) {
    if !error.is_null() {
        drop(unsafe { CString::from_raw(error) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hx6_mac_drag_discard(context: *mut c_void, index: usize) {
    if let Some(context) = unsafe { context.cast::<NativeContext>().as_ref() } {
        let _ = context.sender.send(Message::Discard(index));
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hx6_mac_drag_fail(
    context: *mut c_void,
    index: usize,
    message: *const c_char,
) {
    if let Some(context) = unsafe { context.cast::<NativeContext>().as_ref() } {
        let message = if message.is_null() {
            "无法协调拖放目标".to_owned()
        } else {
            unsafe { CStr::from_ptr(message) }
                .to_string_lossy()
                .into_owned()
        };
        let _ = context.sender.send(Message::Failed(index, message));
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hx6_mac_drag_end(context: *mut c_void, dropped: bool) {
    if let Some(context) = unsafe { context.cast::<NativeContext>().as_ref() } {
        let _ = context.sender.send(Message::End(dropped));
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn hx6_mac_drag_free(context: *mut c_void) {
    if !context.is_null() {
        drop(unsafe { Box::from_raw(context.cast::<NativeContext>()) });
    }
}
