use std::{sync::Mutex, time::Duration};

use tauri::{AppHandle, Manager};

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
pub(crate) struct Presentation(Mutex<Launch>);

pub(crate) fn request_show(app: &AppHandle) -> bool {
    let decision = app
        .state::<Presentation>()
        .0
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

fn finish(app: &AppHandle, timed_out: bool) {
    let previous = std::mem::replace(
        &mut *app
            .state::<Presentation>()
            .0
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
