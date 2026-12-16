//! Watches the window's start from a small second process (#1052). A crash inside a graphics driver
//! ends the app without a panic or an error, so nothing in the app can log it. The app starts this
//! watcher with a pipe ([`begin`]) and writes one word to it: `ok` once its first frame is on screen
//! ([`ok`]), or `handled` for an exit it reported itself ([`handled`]). When the pipe closes without
//! either, the start died. On the default graphics API the watcher records the OpenGL fallback
//! ([`crate::backend_fallback`]), logs it to `errors.log` and starts TextureCraft again with the same
//! options and project. On OpenGL it tells the user. A start that takes long is logged, never ended:
//! drivers can take half a minute to compile the first shaders.

use std::ffi::OsString;
use std::io::{BufRead as _, Write as _};
use std::path::PathBuf;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use texturecraft_ui_egui::i18n::{tr, trf};

/// The first argument of the watcher process.
pub(crate) const WATCH_ARG: &str = "--watch-start";

/// How long a start may take before the watcher logs that it hasn't reached its first frame.
const SLOW: Duration = Duration::from_secs(120);

/// The pipe to the watcher, until the app has said `ok` or `handled`.
static PIPE: Mutex<Option<ChildStdin>> = Mutex::new(None);

/// What the watcher does when the start dies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Start again on OpenGL.
    Fallback,
    /// Tell the user: the start was already on OpenGL.
    Report,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Fallback => "fallback",
            Mode::Report => "report",
        }
    }

    fn parse(name: &str) -> Option<Mode> {
        [Mode::Fallback, Mode::Report].into_iter().find(|mode| mode.name() == name)
    }
}

/// What the watcher heard from the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Heard {
    /// The first frame is on screen.
    Ok,
    /// The app ended in a way it reported itself.
    Handled,
    /// The pipe closed without a word: the app died.
    Closed,
    /// Nothing within the wait.
    Nothing,
}

/// What the watcher acts through: the system, or a test's record.
pub(crate) trait WatchHost {
    /// Append `line` to `errors.log`.
    fn log(&mut self, line: &str);
    /// Record the OpenGL fallback and start TextureCraft again.
    fn fall_back(&mut self, reason: &str) -> Result<(), String>;
    /// Tell the user.
    fn tell(&mut self, message: &str);
}

/// Watches one start of the app on `api` (the graphics API's name); returns the process's exit code.
/// `next` waits at most its argument for the app's next word.
pub(crate) fn watch(mode: Mode, api: &str, mut next: impl FnMut(Duration) -> Heard, host: &mut dyn WatchHost) -> i32 {
    let mut logged_slow = false;
    loop {
        match next(SLOW) {
            Heard::Ok | Heard::Handled => return 0,
            Heard::Closed => break,
            Heard::Nothing if !logged_slow => {
                logged_slow = true;
                host.log(&format!("the start has not reached its first frame after {} s on {api}", SLOW.as_secs()));
            }
            Heard::Nothing => {}
        }
    }

    match mode {
        Mode::Fallback => {
            let reason = format!("TextureCraft ended before its first frame on {api}; starting it again on OpenGL");
            host.log(&reason);
            match host.fall_back(&reason) {
                Ok(()) => 0,
                Err(error) => {
                    host.log(&format!("could not start again on OpenGL: {error}"));
                    host.tell(&trf("TextureCraft closed before its window opened and could not start again: {error}", &[("error", &error)]));
                    1
                }
            }
        }
        Mode::Report => {
            host.log("TextureCraft ended before its first frame on OpenGL too");
            host.tell(&tr("TextureCraft closed before its window opened, on OpenGL too. Updating the graphics driver may help. Details are in errors.log."));
            1
        }
    }
}

/// Starts the watcher for this start; false when it could not start (the app then runs unwatched).
/// `record` and `log` are the fallback record and `errors.log`; `launch` is what a new start is given.
pub(crate) fn begin(mode: Mode, api: &str, record: &std::path::Path, log: &std::path::Path, launch: &[OsString]) -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };

    let spawned = Command::new(exe)
        .arg(WATCH_ARG)
        .arg(mode.name())
        .arg(api)
        .arg(record)
        .arg(log)
        .arg("--")
        .args(launch)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn();
    match spawned {
        Ok(mut child) => {
            *PIPE.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = child.stdin.take();
            true
        }
        Err(error) => {
            log::warn!("the start watcher could not start: {error}");
            false
        }
    }
}

/// Whether the start is still watched: no `ok` or `handled` yet.
pub(crate) fn watching() -> bool {
    PIPE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_some()
}

/// The first frame is on screen: the watcher ends.
pub(crate) fn ok() {
    say("ok");
}

/// The app ends in a way it reported itself (a close, an error box): the watcher ends.
pub(crate) fn handled() {
    say("handled");
}

fn say(word: &str) {
    if let Some(mut pipe) = PIPE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take() {
        let _ = writeln!(pipe, "{word}").and_then(|()| pipe.flush());
    }
}

/// The watcher process: `arguments` are what follows [`WATCH_ARG`]. `log_line` appends to a log file;
/// `relaunch` starts TextureCraft with the given arguments.
pub(crate) fn run(arguments: Vec<OsString>, build: &str, log_line: fn(&std::path::Path, &str) -> bool, relaunch: fn(&[OsString]) -> Result<(), String>) -> i32 {
    let mut arguments = arguments.into_iter();
    let (Some(mode), Some(api), Some(record), Some(log)) = (arguments.next(), arguments.next(), arguments.next(), arguments.next()) else {
        return 2;
    };
    let Some(mode) = mode.to_str().and_then(Mode::parse) else {
        return 2;
    };
    let launch: Vec<OsString> = arguments.skip_while(|argument| argument != "--").skip(1).collect();
    texturecraft_ui_egui::i18n::set_language(texturecraft_ui_egui::i18n::os_language());

    // The pipe is read on a thread of its own, so the wait can time out
    let (send, words) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let heard = match std::io::stdin().lock().read_line(&mut line) {
            Ok(0) | Err(_) => Heard::Closed,
            Ok(_) if line.trim() == "ok" => Heard::Ok,
            Ok(_) if line.trim() == "handled" => Heard::Handled,
            Ok(_) => Heard::Closed,
        };
        let _ = send.send(heard);
    });
    let next = |wait: Duration| match words.recv_timeout(wait) {
        Ok(heard) => heard,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Heard::Nothing,
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Heard::Closed,
    };

    let mut host = SystemWatch { record: PathBuf::from(record), log: PathBuf::from(log), build, launch, log_line, relaunch };
    watch(mode, &api.to_string_lossy(), next, &mut host)
}

struct SystemWatch<'a> {
    record: PathBuf,
    log: PathBuf,
    build: &'a str,
    launch: Vec<OsString>,
    log_line: fn(&std::path::Path, &str) -> bool,
    relaunch: fn(&[OsString]) -> Result<(), String>,
}

impl WatchHost for SystemWatch<'_> {
    fn log(&mut self, line: &str) {
        eprintln!("texturecraft: {line}");
        (self.log_line)(&self.log, line);
    }

    fn fall_back(&mut self, reason: &str) -> Result<(), String> {
        crate::backend_fallback::remember(&self.record, self.build, reason).map_err(|error| error.to_string())?;
        (self.relaunch)(&self.launch)
    }

    fn tell(&mut self, message: &str) {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title(texturecraft_ui_egui::os_window::name())
            .set_description(message)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorded {
        events: Vec<String>,
        refuse: bool,
    }

    impl WatchHost for Recorded {
        fn log(&mut self, line: &str) {
            self.events.push(format!("log {line}"));
        }

        fn fall_back(&mut self, _: &str) -> Result<(), String> {
            self.events.push("fall back".into());
            if self.refuse { Err("refused".into()) } else { Ok(()) }
        }

        fn tell(&mut self, _: &str) {
            self.events.push("tell".into());
        }
    }

    fn heard(words: &[Heard]) -> impl FnMut(Duration) -> Heard {
        let mut words = words.to_vec().into_iter();
        move |_| words.next().unwrap_or(Heard::Closed)
    }

    #[test]
    fn a_start_that_reaches_its_first_frame_or_reports_its_exit_changes_nothing() {
        for word in [Heard::Ok, Heard::Handled] {
            for mode in [Mode::Fallback, Mode::Report] {
                let mut host = Recorded::default();
                assert_eq!(watch(mode, "Dx12", heard(&[word]), &mut host), 0);
                assert!(host.events.is_empty(), "{word:?} in {mode:?}: {:?}", host.events);
            }
        }
    }

    #[test]
    fn a_start_that_dies_silently_falls_back_to_opengl_and_logs_it() {
        let mut host = Recorded::default();
        assert_eq!(watch(Mode::Fallback, "Dx12", heard(&[Heard::Closed]), &mut host), 0);
        assert_eq!(host.events.len(), 2, "{:?}", host.events);
        assert!(host.events[0].starts_with("log ") && host.events[0].contains("Dx12"), "the log names the API: {:?}", host.events);
        assert_eq!(host.events[1], "fall back");
    }

    #[test]
    fn a_slow_start_is_logged_once_and_never_ended() {
        let mut host = Recorded::default();
        let code = watch(Mode::Fallback, "Vulkan", heard(&[Heard::Nothing, Heard::Nothing, Heard::Ok]), &mut host);
        assert_eq!(code, 0, "the start that finally drew is left alone");
        assert_eq!(host.events.len(), 1, "one line for the slow start: {:?}", host.events);
    }

    #[test]
    fn a_failed_opengl_start_or_restart_tells_the_user() {
        let mut host = Recorded::default();
        assert_eq!(watch(Mode::Report, "Gl", heard(&[Heard::Closed]), &mut host), 1);
        assert!(!host.events.contains(&"fall back".to_string()), "OpenGL is never started again: {:?}", host.events);
        assert_eq!(host.events.last().map(String::as_str), Some("tell"));

        let mut host = Recorded { refuse: true, ..Default::default() };
        assert_eq!(watch(Mode::Fallback, "Dx12", heard(&[Heard::Closed]), &mut host), 1);
        assert_eq!(host.events.last().map(String::as_str), Some("tell"), "{:?}", host.events);
    }
}
