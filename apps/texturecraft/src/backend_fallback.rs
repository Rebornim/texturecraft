//! The OpenGL fallback (#1052): some graphics drivers end the process while the window's first frame
//! is drawn, before a panic or an error could be logged. [`crate::start_watch`] sees that from a
//! second process and records the fallback here, beside `errors.log`. A start of the same build that
//! finds the record opens on OpenGL. A new build tries the default graphics API again. `--gpu`,
//! `--power-pref`, `WGPU_BACKEND`, `WGPU_ADAPTER_NAME` and `WGPU_POWER_PREF` skip all of it, as do
//! `--control` runs, runs without a settings folder (`TEXTURECRAFT_NO_PREFS`) and macOS, where wgpu
//! has no OpenGL backend.

use std::path::Path;

/// The record's file name, beside `errors.log`. Deleting it makes the next start try the default
/// graphics API again.
pub(crate) const RECORD: &str = "opengl-fallback.txt";

/// The variables that choose the adapter or the graphics API.
const CHOOSING_VARIABLES: [&str; 3] = ["WGPU_BACKEND", "WGPU_ADAPTER_NAME", "WGPU_POWER_PREF"];

/// How this start picks its graphics API.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Start {
    /// The default API, watched: a crash before the first frame starts TextureCraft again on OpenGL.
    Watched,
    /// OpenGL, because a start of this build crashed on the default API; watched to report a crash.
    OpenGl,
    /// As chosen, unwatched.
    AsChosen,
}

/// What decides the start.
pub(crate) struct Facts<'a> {
    /// `--gpu` or `--power-pref` was given.
    pub(crate) options: bool,
    /// Whether the environment variable is set.
    pub(crate) variable: &'a dyn Fn(&str) -> bool,
    /// A `--control` run: it holds its port and is never started again.
    pub(crate) control: bool,
    /// The record's path; none without a settings folder.
    pub(crate) record: Option<&'a Path>,
    /// Whether this system has an OpenGL backend.
    pub(crate) has_gl: bool,
}

/// How this start of `build` picks its graphics API.
pub(crate) fn choose(facts: &Facts<'_>, build: &str) -> Start {
    let chosen = facts.options || CHOOSING_VARIABLES.into_iter().any(facts.variable);
    let Some(record) = facts.record.filter(|_| !chosen && !facts.control && facts.has_gl) else {
        return Start::AsChosen;
    };

    if remembered(record, build) { Start::OpenGl } else { Start::Watched }
}

/// Whether `record` holds a fallback of this `build`. A record of another build is deleted, so an
/// update tries the default graphics API again.
fn remembered(record: &Path, build: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(record) else {
        return false;
    };
    if text.lines().next() == Some(build) {
        return true;
    }

    let _ = std::fs::remove_file(record);
    false
}

/// Record that `build` falls back to OpenGL, and why.
pub(crate) fn remember(record: &Path, build: &str, reason: &str) -> std::io::Result<()> {
    if let Some(folder) = record.parent() {
        std::fs::create_dir_all(folder)?;
    }

    std::fs::write(record, format!("{build}\n{reason}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("texturecraft-fallback-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn facts<'a>(record: Option<&'a Path>, variable: &'a dyn Fn(&str) -> bool) -> Facts<'a> {
        Facts { options: false, variable, control: false, record, has_gl: true }
    }

    #[test]
    fn a_crash_of_this_build_starts_it_on_opengl_until_the_next_build() {
        let dir = folder("build");
        let record = dir.join(RECORD);
        let none = |_: &str| false;

        assert_eq!(choose(&facts(Some(&record), &none), "1.0 abc"), Start::Watched, "a first start is watched");

        remember(&record, "1.0 abc", "ended before its first frame").unwrap();
        assert_eq!(choose(&facts(Some(&record), &none), "1.0 abc"), Start::OpenGl, "the same build opens on OpenGL");

        assert_eq!(choose(&facts(Some(&record), &none), "1.1 def"), Start::Watched, "a new build tries the default again");
        assert!(!record.exists(), "and the old record is gone");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_users_choice_a_control_run_or_no_settings_folder_starts_as_chosen() {
        let dir = folder("chosen");
        let record = dir.join(RECORD);
        remember(&record, "1.0", "crashed").unwrap();
        let none = |_: &str| false;

        let with = |change: &dyn Fn(&mut Facts<'_>)| {
            let mut f = facts(Some(&record), &none);
            change(&mut f);
            choose(&f, "1.0")
        };
        assert_eq!(with(&|f| f.options = true), Start::AsChosen, "--gpu or --power-pref");
        assert_eq!(with(&|f| f.control = true), Start::AsChosen, "--control");
        assert_eq!(with(&|f| f.record = None), Start::AsChosen, "no settings folder");
        assert_eq!(with(&|f| f.has_gl = false), Start::AsChosen, "no OpenGL backend (macOS)");
        for name in CHOOSING_VARIABLES {
            let set = move |variable: &str| variable == name;
            assert_eq!(choose(&facts(Some(&record), &set), "1.0"), Start::AsChosen, "{name}");
        }
        assert!(record.exists(), "a start as chosen leaves the record alone");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
