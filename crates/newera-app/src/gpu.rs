//! A graphics backend that kills the editor at launch is not tried again.
//!
//! Some drivers fail before the window has drawn anything: out of memory
//! while the device is created, a device lost while the first frame is
//! uploaded. The editor closes, the person opens it again, and it closes again
//! the same way — the same machine reported thirteen of those in eight
//! minutes. Nothing the person can do from inside the program, since there is
//! no program to do it in.
//!
//! So a launch leaves a note saying it started, and the note is cleared once
//! the window has drawn a few frames. A note still there at the next launch
//! means the last one died on the way, and that launch asks wgpu for the next
//! backend this system has (on Windows Direct3D 12, then Vulkan, then OpenGL;
//! on Linux OpenGL), until one draws. A new version of the program starts
//! from the default again, and so does a `WGPU_BACKEND` set by hand, which
//! always wins.
//!
//! The person need not open it again by hand, either: a launch that could
//! not open its window at all (no adapter for the backend, limits the GPU
//! does not reach) starts the program once more on the next backend, in the
//! same click, and only when every backend failed does it say so, in a
//! system dialog that names the GPU problem. On Linux the last step is
//! OpenGL through X11, where a Wayland session's OpenGL found no surface.
//!
//! A GPU that is lost later, with the window already drawing (a driver reset,
//! a device removed), does not change the backend: the window had drawn on
//! it, and the cause can be the scene as much as the driver. Its project is
//! copied where the autosaves go, the program opens again by itself, and that
//! copy is offered back. wgpu's own errors (out of memory, validation) no
//! longer close the window: they are logged, the first of each kind
//! reported, and the window keeps drawing what it can.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use eframe::wgpu::Backends;
use newera_core::SharedDocument;
use serde::{Deserialize, Serialize};

/// Frames a launch has to draw before it counts as one that works.
const FRAMES_TO_TRUST: u32 = 3;

/// What the last launch left behind.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Note {
    /// The version that wrote it; another version starts over.
    pub(crate) version: String,
    /// How far along the backends of this system the launches went.
    pub(crate) step: usize,
    /// Set at launch, cleared once the window draws.
    pub(crate) starting: bool,
}

/// The operating systems with backends to fall back on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum System {
    Windows,
    Linux,
    Other,
}

impl System {
    fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "linux") {
            Self::Linux
        } else {
            Self::Other
        }
    }

    /// The ways to open the window, in order; the first is wgpu's own
    /// choice.
    fn steps(self) -> &'static [Step] {
        const fn on(backends: Option<Backends>) -> Step {
            Step {
                backends,
                x11: false,
            }
        }
        const WINDOWS: &[Step] = &[
            on(None),
            on(Some(Backends::DX12)),
            on(Some(Backends::VULKAN)),
            on(Some(Backends::GL)),
        ];
        const LINUX: &[Step] = &[
            on(None),
            on(Some(Backends::GL)),
            Step {
                backends: Some(Backends::GL),
                x11: true,
            },
        ];
        const OTHER: &[Step] = &[on(None)];
        match self {
            Self::Windows => WINDOWS,
            Self::Linux => LINUX,
            Self::Other => OTHER,
        }
    }
}

/// One way of opening the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Step {
    /// The backends wgpu may use; `None` leaves wgpu's choice.
    pub(crate) backends: Option<Backends>,
    /// The window through X11 even in a Wayland session.
    pub(crate) x11: bool,
}

impl Step {
    /// wgpu's choice, the way a launch with nothing to fall back from opens.
    pub(crate) const DEFAULT: Self = Self {
        backends: None,
        x11: false,
    };
}

/// The note for this launch, from the one the last launch left.
pub(crate) fn next(last: Option<Note>, version: &str, system: System) -> Note {
    let steps = system.steps().len();
    let step = match last {
        Some(last) if last.version == version && last.step < steps => {
            if last.starting {
                // Died before drawing: the next backend, and after the last
                // one the default again rather than none at all.
                (last.step + 1) % steps
            } else {
                last.step
            }
        }
        _ => 0,
    };
    Note {
        version: version.to_owned(),
        step,
        starting: true,
    }
}

/// The way of opening a note asks for.
pub(crate) fn step(note: &Note, system: System) -> Step {
    system
        .steps()
        .get(note.step)
        .copied()
        .unwrap_or(Step::DEFAULT)
}

/// The backends a note asks for; `None` leaves wgpu's choice.
#[cfg(test)]
pub(crate) fn backends(note: &Note, system: System) -> Option<Backends> {
    step(note, system).backends
}

/// Whether a panic message is the GPU giving up rather than the program.
pub(crate) fn is_gpu_panic(message: &str) -> bool {
    const SIGNS: [&str; 7] = [
        "Failed to create staging buffer",
        "Parent device is lost",
        "Device lost",
        "DeviceLost",
        "OutOfMemory",
        "HRESULT(0x80070008)",
        "HRESULT(0x887A0005)",
    ];
    SIGNS.iter().any(|sign| message.contains(sign))
}

static ARMED: AtomicBool = AtomicBool::new(false);
static FRAMES: AtomicU32 = AtomicU32::new(0);

fn note_path() -> Option<PathBuf> {
    eframe::storage_dir("3D New Era AI").map(|dir| dir.join("gpu-launch.json"))
}

fn write(note: &Note) {
    let Some(path) = note_path() else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string(note) {
        let _ = std::fs::write(path, json);
    }
}

/// Reads what the last launch left, writes this one's note and returns the
/// way to open the window. Call once, before the window opens.
pub(crate) fn launch() -> Step {
    if std::env::var_os("WGPU_BACKEND").is_some() {
        return Step::DEFAULT;
    }
    let system = System::current();
    let last = note_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|json| serde_json::from_str::<Note>(&json).ok());
    let retried = last.as_ref().is_some_and(|last| last.starting);
    let note = next(last, env!("CARGO_PKG_VERSION"), system);
    write(&note);
    ARMED.store(true, Ordering::Relaxed);
    let chosen = step(&note, system);
    if retried {
        tracing::warn!("the last launch closed before drawing; now opening with {chosen:?}");
    }
    newera_telemetry::set_tag("gpu.step", &note.step.to_string());
    chosen
}

/// Whether this process has drawn a frame.
pub(crate) fn drew() -> bool {
    FIRST_FRAME.get().is_some()
}

/// Counts a frame drawn; after a few, this launch works and its note is
/// cleared. Does nothing in a process that did not call [`launch`].
pub(crate) fn drew_frame() {
    FIRST_FRAME.get_or_init(std::time::Instant::now);
    if !ARMED.load(Ordering::Relaxed) {
        return;
    }
    if FRAMES.fetch_add(1, Ordering::Relaxed) == FRAMES_TO_TRUST - 1 {
        let Some(json) = note_path().and_then(|path| std::fs::read_to_string(path).ok()) else {
            return;
        };
        if let Ok(mut note) = serde_json::from_str::<Note>(&json) {
            note.starting = false;
            write(&note);
        }
    }
}

/// Set once the GPU device is lost, or a panic says it was: the window
/// cannot draw again, and the program opens again once it is closed.
static LOST: AtomicBool = AtomicBool::new(false);
/// Set by wgpu's out-of-memory error until the window has said so.
static OUT_OF_MEMORY: AtomicBool = AtomicBool::new(false);
/// The project of the window, for the copy made when its GPU is lost.
static DOCUMENT: OnceLock<SharedDocument> = OnceLock::new();
/// Whether that copy was made, so a loss and the panic after it make one.
static RESCUED: AtomicBool = AtomicBool::new(false);

/// Whether the GPU of this window was lost.
pub(crate) fn lost() -> bool {
    LOST.load(Ordering::Relaxed)
}

/// Whether wgpu ran out of memory since the last call.
pub(crate) fn ran_out_of_memory() -> bool {
    OUT_OF_MEMORY.swap(false, Ordering::Relaxed)
}

/// The window's project, for [`rescue`] to copy.
pub(crate) fn keep(document: &SharedDocument) {
    let _ = DOCUMENT.set(document.clone());
}

/// The GPU is gone: notes it and copies the unsaved project where the next
/// window offers it back. Once per process. The project's lock may be held
/// by the very frame that lost the device, so it is only waited on briefly.
fn rescue() {
    LOST.store(true, Ordering::Relaxed);
    newera_telemetry::set_tag("gpu_lost", "true");
    if RESCUED.swap(true, Ordering::Relaxed) {
        return;
    }
    let Some(document) = DOCUMENT.get() else {
        return;
    };
    for _ in 0..50 {
        if let Some(doc) = document.try_read() {
            match crate::autosave::rescue(&doc) {
                Ok(Some(path)) => tracing::info!("project kept in {}", path.display()),
                Ok(None) => {}
                Err(err) => tracing::warn!("project not kept after the GPU was lost: {err}"),
            }
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    tracing::warn!("project not kept after the GPU was lost: it stayed locked");
}

/// Marks a crash report as a lost GPU when it is one, and keeps the project.
/// Runs before the crash reporter's own panic hook.
pub(crate) fn watch_panics() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or_default();
        if is_gpu_panic(message) {
            rescue();
        }
        previous(info);
    }));
}

/// What to do with an error wgpu did not hand to anyone: by default wgpu
/// panics on every one, closing the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Uncaptured {
    /// Out of memory: the window warns and keeps drawing what it can.
    OutOfMemory,
    /// A kind not seen yet in this process: reported once.
    Report,
    /// Seen already: logged only, so a mistake made every frame is not
    /// reported every frame.
    Repeat,
}

/// How to take an uncaptured error, given the ones seen so far.
#[allow(clippy::implicit_hasher)]
pub(crate) fn uncaptured(
    error: &eframe::wgpu::Error,
    seen: &mut std::collections::HashSet<String>,
) -> Uncaptured {
    match error {
        eframe::wgpu::Error::OutOfMemory { .. } => Uncaptured::OutOfMemory,
        eframe::wgpu::Error::Validation { description, .. }
        | eframe::wgpu::Error::Internal { description, .. } => {
            // The first line names the call; what follows carries the ids of
            // the objects, which differ every time.
            let kind = description.lines().next().unwrap_or_default().to_owned();
            if seen.insert(kind) {
                Uncaptured::Report
            } else {
                Uncaptured::Repeat
            }
        }
    }
}

/// Tags reports with the backend in use, keeps wgpu's errors from closing
/// the window, and keeps the project when the GPU device is lost.
pub(crate) fn watch_device(state: &eframe::egui_wgpu::RenderState) {
    let info = state.adapter.get_info();
    newera_telemetry::set_tag("gpu.backend", &format!("{:?}", info.backend));
    newera_telemetry::set_tag("gpu.device_type", &format!("{:?}", info.device_type));
    let seen = Arc::new(Mutex::new(std::collections::HashSet::new()));
    state
        .device
        .on_uncaptured_error(Arc::new(move |error: eframe::wgpu::Error| {
            let mut seen = seen
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            match uncaptured(&error, &mut seen) {
                Uncaptured::OutOfMemory => {
                    OUT_OF_MEMORY.store(true, Ordering::Relaxed);
                    tracing::warn!("GPU out of memory: {error}");
                }
                Uncaptured::Report => tracing::error!("wgpu error: {error}"),
                Uncaptured::Repeat => tracing::debug!("wgpu error again: {error}"),
            }
        }));
    state.device.set_device_lost_callback(|reason, message| {
        if reason == eframe::wgpu::DeviceLostReason::Destroyed {
            tracing::debug!("GPU device closed: {message}");
        } else {
            tracing::warn!("GPU device lost ({reason:?}): {message}");
            rescue();
        }
    });
}

/// How many times in a row the program has opened itself again; set on the
/// program it opens.
const REOPENS: &str = "NEWERA_GPU_REOPENS";
/// Set on a program opened again because its GPU was lost.
pub(crate) const REOPENED_LOST: &str = "NEWERA_GPU_REOPENED";
/// The most times in a row the program opens itself again after a lost GPU,
/// so a device lost at every frame does not open windows forever.
const MOST_REOPENS_AFTER_LOSS: u32 = 2;

/// How long a window has to draw before a loss after it starts a new row
/// of reopens. A few frames are not enough: a GPU lost a second after every
/// launch would reopen the editor forever.
const ROW_BROKEN_AFTER: std::time::Duration = std::time::Duration::from_mins(1);

/// When this process drew its first frame.
static FIRST_FRAME: OnceLock<std::time::Instant> = OnceLock::new();

/// How many times this program was opened again in a row.
pub(crate) fn reopens() -> u32 {
    reopens_after(
        FIRST_FRAME.get().map(std::time::Instant::elapsed),
        std::env::var(REOPENS).ok().as_deref(),
    )
}

/// The row of reopens, for a window that has drawn for `drawn_for` (if at
/// all) and was opened with `value` in [`REOPENS`]. A window that drew for
/// [`ROW_BROKEN_AFTER`] broke the row.
fn reopens_after(drawn_for: Option<std::time::Duration>, value: Option<&str>) -> u32 {
    if drawn_for.is_some_and(|d| d >= ROW_BROKEN_AFTER) {
        return 0;
    }
    reopens_from(value)
}

fn reopens_from(value: Option<&str>) -> u32 {
    value.and_then(|v| v.trim().parse().ok()).unwrap_or(0)
}

/// Why the program opens itself again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reopen {
    /// The window never opened: the next way of opening it.
    NextStep,
    /// The GPU was lost: the same backend, with the project offered back.
    Lost,
}

/// Whether the program should open itself again, given how it ended.
/// `failed_to_open` is a window that never drew: no adapter, or a device
/// that could not be made.
pub(crate) fn should_reopen(
    lost: bool,
    failed_to_open: bool,
    reopens: u32,
    pinned: bool,
    system: System,
) -> Option<Reopen> {
    if lost && reopens < MOST_REOPENS_AFTER_LOSS {
        return Some(Reopen::Lost);
    }
    // The note moves one step per launch: past the last one there is
    // nothing new to try. A backend set by hand is not second-guessed.
    let steps = u32::try_from(system.steps().len()).unwrap_or(u32::MAX);
    (failed_to_open && !pinned && reopens + 1 < steps).then_some(Reopen::NextStep)
}

/// Opens this program again with the same arguments. True when it started.
// Not waited on: this program closes right after, and the one it opened is
// the editor from then on.
#[allow(clippy::zombie_processes)]
pub(crate) fn reopen(why: Reopen) -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let mut command = std::process::Command::new(exe);
    command
        .args(std::env::args_os().skip(1))
        .env(REOPENS, (reopens() + 1).to_string());
    if why == Reopen::Lost {
        command.env(REOPENED_LOST, "1");
    } else {
        command.env_remove(REOPENED_LOST);
    }
    match command.spawn() {
        Ok(_) => {
            tracing::warn!("the editor opens again ({why:?})");
            true
        }
        Err(err) => {
            tracing::warn!("the editor could not open again: {err}");
            false
        }
    }
}

/// Decides, once the window is closed, whether the program opens itself
/// again. True when it did.
pub(crate) fn after_window(failed_to_open: bool) -> bool {
    let pinned = std::env::var_os("WGPU_BACKEND").is_some();
    let failed_to_open = failed_to_open && ARMED.load(Ordering::Relaxed) && !drew();
    match should_reopen(lost(), failed_to_open, reopens(), pinned, System::current()) {
        Some(why) => reopen(why),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(version: &str, step: usize, starting: bool) -> Note {
        Note {
            version: version.into(),
            step,
            starting,
        }
    }

    #[test]
    fn a_launch_that_died_before_drawing_moves_to_the_next_backend() {
        let first = next(None, "3.1.0", System::Windows);
        assert_eq!(first, note("3.1.0", 0, true));
        assert_eq!(backends(&first, System::Windows), None, "wgpu's choice");

        // Died at launch: Direct3D 12, then Vulkan, then OpenGL.
        let second = next(Some(first), "3.1.0", System::Windows);
        assert_eq!(backends(&second, System::Windows), Some(Backends::DX12));
        let third = next(Some(second), "3.1.0", System::Windows);
        assert_eq!(backends(&third, System::Windows), Some(Backends::VULKAN));
        let fourth = next(Some(third), "3.1.0", System::Windows);
        assert_eq!(backends(&fourth, System::Windows), Some(Backends::GL));
        // And after the last one, the default again.
        let fifth = next(Some(fourth), "3.1.0", System::Windows);
        assert_eq!(fifth.step, 0);
    }

    #[test]
    fn a_launch_that_drew_keeps_its_backend_until_a_new_version() {
        let drew = note("3.1.0", 1, false);
        let again = next(Some(drew.clone()), "3.1.0", System::Windows);
        assert_eq!(again, note("3.1.0", 1, true));
        assert_eq!(backends(&again, System::Windows), Some(Backends::DX12));
        assert_eq!(next(Some(drew), "3.2.0", System::Windows).step, 0);
    }

    #[test]
    fn linux_falls_back_to_opengl_and_other_systems_stay() {
        let died = note("3.1.0", 0, true);
        let linux = next(Some(died.clone()), "3.1.0", System::Linux);
        assert_eq!(backends(&linux, System::Linux), Some(Backends::GL));
        let mac = next(Some(died), "3.1.0", System::Other);
        assert_eq!(backends(&mac, System::Other), None);
        // A note from a system with more steps does not index past these.
        let stale = next(Some(note("3.1.0", 3, true)), "3.1.0", System::Linux);
        assert_eq!(stale.step, 0);
    }

    #[test]
    fn linux_tries_x11_last() {
        let mut note = note("3.5.0", 0, true);
        for _ in 0..2 {
            note = next(Some(note), "3.5.0", System::Linux);
        }
        assert_eq!(
            step(&note, System::Linux),
            Step {
                backends: Some(Backends::GL),
                x11: true
            }
        );
        assert_eq!(next(Some(note), "3.5.0", System::Linux).step, 0);
    }

    /// A window that never opened opens again on each step this system has
    /// left, once each, and then stops to say why (#219).
    #[test]
    fn a_window_that_never_opened_tries_every_step_once() {
        let try_ = |reopens| should_reopen(false, true, reopens, false, System::Windows);
        assert_eq!(try_(0), Some(Reopen::NextStep));
        assert_eq!(try_(2), Some(Reopen::NextStep));
        assert_eq!(try_(3), None, "four steps: three reopens");
        let linux = |reopens| should_reopen(false, true, reopens, false, System::Linux);
        assert_eq!(linux(1), Some(Reopen::NextStep));
        assert_eq!(linux(2), None);
        assert_eq!(
            should_reopen(false, true, 0, false, System::Other),
            None,
            "nothing else to try on a Mac"
        );
        assert_eq!(
            should_reopen(false, true, 0, true, System::Windows),
            None,
            "WGPU_BACKEND set by hand"
        );
        assert_eq!(should_reopen(false, false, 0, false, System::Windows), None);
    }

    /// A lost GPU opens the editor again, but not forever (#218).
    #[test]
    fn a_lost_gpu_opens_the_editor_again_a_few_times() {
        assert_eq!(
            should_reopen(true, false, 0, false, System::Other),
            Some(Reopen::Lost)
        );
        assert_eq!(
            should_reopen(true, false, 1, true, System::Other),
            Some(Reopen::Lost)
        );
        assert_eq!(should_reopen(true, false, 2, false, System::Other), None);
        // A GPU lost a second after every launch stops after two reopens;
        // one lost after a minute of drawing starts a new row.
        let second = std::time::Duration::from_secs(1);
        assert_eq!(reopens_after(Some(second), Some("2")), 2);
        assert_eq!(reopens_after(None, Some("2")), 2);
        assert_eq!(reopens_after(Some(ROW_BROKEN_AFTER), Some("2")), 0);
        assert_eq!(reopens_from(None), 0);
        assert_eq!(reopens_from(Some("2")), 2);
        assert_eq!(reopens_from(Some("x")), 0);
    }

    /// wgpu's errors no longer close the window; the first of each kind is
    /// reported and its repeats only logged (#218).
    #[test]
    fn uncaptured_errors_are_reported_once_per_kind() {
        use eframe::wgpu::Error;
        let validation = |description: &str| Error::Validation {
            source: Box::new(std::io::Error::other("x")),
            description: description.to_owned(),
        };
        let mut seen = std::collections::HashSet::new();
        assert_eq!(
            uncaptured(&validation("In a draw command\n  buffer Id(1)"), &mut seen),
            Uncaptured::Report
        );
        assert_eq!(
            uncaptured(&validation("In a draw command\n  buffer Id(2)"), &mut seen),
            Uncaptured::Repeat
        );
        assert_eq!(
            uncaptured(&validation("In create_buffer"), &mut seen),
            Uncaptured::Report
        );
        let oom = Error::OutOfMemory {
            source: Box::new(std::io::Error::other("x")),
        };
        assert_eq!(uncaptured(&oom, &mut seen), Uncaptured::OutOfMemory);
    }

    #[test]
    fn gpu_panics_are_told_from_the_rest() {
        assert!(is_gpu_panic(
            "Failed to create staging buffer for index data. Index count: 117147."
        ));
        assert!(is_gpu_panic(
            "called `Result::unwrap()` on an `Err` value: Error { code: HRESULT(0x80070008), message: \"Not enough memory resources are available to process this command.\" }"
        ));
        assert!(!is_gpu_panic("min > max, or either was NaN"));
    }
}
