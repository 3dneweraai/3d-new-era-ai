//! Browser entry point of the editor: `make web-editor` builds it into
//! `web/editor/`, where `index.html` calls [`start`].

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

/// Sends warnings and errors from the renderer (wgpu, eframe) to the browser
/// console, where they would otherwise be lost.
#[cfg(target_arch = "wasm32")]
struct ConsoleLog;

#[cfg(target_arch = "wasm32")]
impl log::Log for ConsoleLog {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Warn
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let text = JsValue::from_str(&format!("{}: {}", record.target(), record.args()));
        if record.level() == log::Level::Error {
            web_sys::console::error_1(&text);
        } else {
            web_sys::console::warn_1(&text);
        }
    }

    fn flush(&self) {}
}

/// A panic as the error report names it: what, then where.
///
/// In a browser a panic ends in a wasm `unreachable` trap, and that trap is
/// all the page's error handler saw (`RuntimeError: unreachable`), with the
/// panic's own words left in the console. The report now carries them.
pub fn panic_text(message: &str, location: Option<(&str, u32, u32)>) -> String {
    let message = message.trim();
    let message = if message.is_empty() {
        "panic with no message"
    } else {
        message
    };
    match location {
        Some((file, line, column)) => format!("{message} (at {file}:{line}:{column})"),
        None => message.to_owned(),
    }
}

/// Sends every panic to the console, as before, and to the page's Sentry as
/// an error of type `panic` with [`panic_text`]. It also marks the page, so
/// the `unreachable` trap right after it is not reported a second time
/// (`site/sentry-init.js`).
#[cfg(target_arch = "wasm32")]
fn report_panics() {
    std::panic::set_hook(Box::new(|info| {
        console_error_panic_hook::hook(info);
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or_default();
        let location = info.location().map(|l| (l.file(), l.line(), l.column()));
        report_panic(&panic_text(message, location));
    }));
}

#[cfg(target_arch = "wasm32")]
fn report_panic(text: &str) {
    use wasm_bindgen::JsCast;
    let Some(window) = web_sys::window() else {
        return;
    };
    let error = js_sys::Error::new(text);
    error.set_name("panic");
    let Ok(sentry) = js_sys::Reflect::get(&window, &"Sentry".into()) else {
        return;
    };
    if sentry.is_undefined() || sentry.is_null() {
        return;
    }
    // The page is marked only once the panic was handed to Sentry: when it
    // was not, the trap that follows is the only report and must be kept.
    if let Ok(capture) = js_sys::Reflect::get(&sentry, &"captureException".into())
        && let Some(capture) = capture.dyn_ref::<js_sys::Function>()
        && capture.call1(&sentry, &error).is_ok()
    {
        let _ = js_sys::Reflect::set(&window, &"__neweraPanicked".into(), &JsValue::TRUE);
    }
}

/// Starts the editor in the canvas with id `canvas_id`, opening `bytes`
/// (a `.newera` project named `name`) when given. `webgl` draws on WebGL
/// even where the browser has WebGPU: the page asks for it after this
/// browser's WebGPU failed to start the editor.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub async fn start(
    canvas_id: String,
    name: Option<String>,
    bytes: Option<Vec<u8>>,
    asked: Option<bool>,
    webgl: Option<bool>,
) -> Result<(), JsValue> {
    use wasm_bindgen::JsCast;
    report_panics();
    if log::set_logger(&ConsoleLog).is_ok() {
        log::set_max_level(log::LevelFilter::Warn);
    }
    let canvas = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(&canvas_id))
        .ok_or_else(|| JsValue::from_str("canvas not found"))?
        .dyn_into::<web_sys::HtmlCanvasElement>()?;
    let project = bytes.map(|b| (name.unwrap_or_else(|| "projeto.newera".into()), b));
    let (asked, webgl) = (asked.unwrap_or(false), webgl.unwrap_or(false));
    newera_app::start_web(canvas, project, asked, webgl).await
}

/// Runs a bounded render in an isolated worker, reporting progress by message.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn render_worker(request: &str, assets: &JsValue) -> Result<Vec<u8>, JsValue> {
    newera_app::render_web::render(request, assets).map_err(|e| JsValue::from_str(&e))
}

#[cfg(test)]
mod tests {
    use super::panic_text;

    /// The panic that stopped the editor at /app/ when an AI called
    /// `sessions`: reported as "`RuntimeError`: unreachable", while what
    /// happened was only in the console.
    #[test]
    fn a_panic_is_reported_with_its_own_words_and_place() {
        assert_eq!(
            panic_text(
                "time not implemented on this platform",
                Some(("library/std/src/sys/time/unsupported.rs", 35, 9))
            ),
            "time not implemented on this platform (at library/std/src/sys/time/unsupported.rs:35:9)"
        );
        assert_eq!(panic_text("  boom\n", None), "boom");
        assert_eq!(panic_text("", None), "panic with no message");
    }
}
