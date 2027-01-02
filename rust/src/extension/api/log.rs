//! The `log()` host global. Messages go to stderr (the terminal for `kyx` and
//! desktop runs) and to logcat on Android.

use rquickjs::{Ctx, Function, Result, Value, function::Rest};

const MAX_LOG_BYTES: usize = 4 * 1024;

fn describe(value: Value<'_>) -> String {
    let ctx = value.ctx().clone();

    if let Some(text) = value.as_string() {
        return text.to_string().unwrap_or_default();
    }

    // `JSON.stringify` turns an Error into `{}`.
    if let Some(error) = value.as_exception() {
        let message = error.message().unwrap_or_default();
        return format!("Error: {message}\n{}", error.stack().unwrap_or_default());
    }

    match ctx.json_stringify(value.clone()) {
        Ok(Some(json)) => json.to_string().unwrap_or_default(),
        Ok(None) => value.type_name().to_string(),
        Err(_) => {
            // A cycle or a BigInt: clear the exception, logging must not fail.
            ctx.catch();
            format!("[unprintable {}]", value.type_name())
        }
    }
}

fn format(values: Vec<Value<'_>>) -> String {
    let mut message = values
        .into_iter()
        .map(describe)
        .collect::<Vec<_>>()
        .join(" ");

    if message.len() > MAX_LOG_BYTES {
        message.truncate(message.floor_char_boundary(MAX_LOG_BYTES));
        message.push('…');
    }

    message
}

#[cfg(not(target_os = "android"))]
fn write(tag: &str, message: &str) {
    eprintln!("[{tag}] {message}");
}

#[cfg(target_os = "android")]
fn write(tag: &str, message: &str) {
    use std::ffi::{CString, c_char, c_int};

    #[link(name = "log")]
    unsafe extern "C" {
        fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
    }

    const INFO: c_int = 4;
    let text = CString::new(format!("[{tag}] {message}").replace('\0', " ")).unwrap_or_default();

    // SAFETY: both pointers are NUL-terminated strings that outlive the call.
    unsafe { __android_log_write(INFO, c"kyounime".as_ptr(), text.as_ptr()) };
}

/// Install `log` on the global object, labelled with `tag`.
pub(crate) fn define(ctx: &Ctx<'_>, tag: String) -> Result<()> {
    let log = Function::new(ctx.clone(), move |values: Rest<Value<'_>>| {
        write(&tag, &format(values.0));
    })?;

    ctx.globals().set("log", log)
}
