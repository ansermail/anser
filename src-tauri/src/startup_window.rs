use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use tauri::{AppHandle, Emitter, Manager};

const READY_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Launch {
    #[default]
    Waiting,
    ShowRequested,
    Ready,
}

#[derive(Debug, PartialEq, Eq)]
enum ShowRequest {
    Show,
    Wait,
    StartTimeout,
}

impl Launch {
    fn request_show(&mut self) -> ShowRequest {
        match self {
            Self::Ready => ShowRequest::Show,
            Self::ShowRequested => ShowRequest::Wait,
            Self::Waiting => {
                *self = Self::ShowRequested;
                ShowRequest::StartTimeout
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct Presentation {
    launch: Mutex<Launch>,
    foreground: Mutex<Foreground>,
}

#[derive(Default)]
struct Foreground {
    blurred_at: Option<Instant>,
    sequence: u32,
    pending_frame: Option<(u32, Instant)>,
}

pub(crate) fn request_show(app: &AppHandle) -> bool {
    let decision = app
        .state::<Presentation>()
        .launch
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .request_show();
    match decision {
        ShowRequest::Show => true,
        ShowRequest::Wait => false,
        ShowRequest::StartTimeout => {
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(READY_TIMEOUT);
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || finish(&handle, true));
            });
            false
        }
    }
}

pub(crate) fn ready(app: &AppHandle) {
    finish(app, false);
}

pub(crate) fn focus_changed(app: &AppHandle, focused: bool) {
    let state = app.state::<Presentation>();
    let now = Instant::now();
    let (id, blurred_at) = {
        let mut foreground = state
            .foreground
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if !focused {
            foreground.blurred_at.get_or_insert(now);
            foreground.pending_frame = None;
            return;
        }
        let Some(blurred_at) = foreground.blurred_at.take() else {
            return;
        };
        foreground.sequence = foreground.sequence.wrapping_add(1);
        let id = foreground.sequence;
        foreground.pending_frame = Some((id, now));
        (id, blurred_at)
    };
    log_window(
        app,
        format!(
            "Focus #{id} returned after {} ms",
            now.duration_since(blurred_at).as_millis()
        ),
    );
    let _ = app.emit_to("main", "anser-main-window-resumed", id);
}

pub(crate) fn frame_sample(app: &AppHandle, id: u32) {
    let state = app.state::<Presentation>();
    let mut foreground = state
        .foreground
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if let Some((pending, start)) = foreground.pending_frame {
        if pending == id {
            foreground.pending_frame = None;
            drop(foreground);
            log_window(
                app,
                format!(
                    "Focus #{id}: WebView animation frame callback after {} ms",
                    start.elapsed().as_millis()
                ),
            );
        }
    }
}

pub(crate) fn log_window(app: &AppHandle, message: String) {
    if let Some(state) = app.try_state::<crate::AppState>() {
        let root = state.store.root.clone();
        tauri::async_runtime::spawn_blocking(move || {
            crate::diagnostics::append(&root, "INFO", "window", &message);
        });
    }
}

fn finish(app: &AppHandle, timed_out: bool) {
    let previous = std::mem::replace(
        &mut *app
            .state::<Presentation>()
            .launch
            .lock()
            .unwrap_or_else(|error| error.into_inner()),
        Launch::Ready,
    );
    if previous == Launch::Ready {
        return;
    }
    if let Some(state) = app.try_state::<crate::AppState>() {
        let (level, message) = if timed_out {
            ("WARN", "Main window readiness timed out, showing window")
        } else {
            ("INFO", "Main interface mounted")
        };
        crate::diagnostics::append(&state.store.root, level, "startup", message);
    }
    if previous == Launch::ShowRequested {
        crate::show_main_window_now(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontmost_launch_waits_for_mount_and_arms_one_timeout() {
        let mut launch = Launch::default();
        assert_eq!(launch.request_show(), ShowRequest::StartTimeout);
        assert_eq!(launch.request_show(), ShowRequest::Wait);
        assert_eq!(
            std::mem::replace(&mut launch, Launch::Ready),
            Launch::ShowRequested
        );
        assert_eq!(launch.request_show(), ShowRequest::Show);
    }

    #[test]
    fn a_background_launch_mounts_without_requesting_a_window() {
        let mut launch = Launch::default();
        assert_eq!(
            std::mem::replace(&mut launch, Launch::Ready),
            Launch::Waiting
        );
        assert_eq!(launch.request_show(), ShowRequest::Show);
    }
}
