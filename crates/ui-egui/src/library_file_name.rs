//! A file name in the user library that no earlier save uses, so saving never overwrites a file the shelf lists

use std::path::{Path, PathBuf};

/// `dir/<stem>.<extension>`, or `dir/<stem> 2.<extension>`, `dir/<stem> 3.<extension>`... when that name is taken
pub(crate) fn free_library_path(dir: &Path, stem: &str, extension: &str) -> PathBuf {
    let mut path = dir.join(format!("{stem}.{extension}"));
    let mut number = 2;
    while path.exists() {
        path = dir.join(format!("{stem} {number}.{extension}"));
        number += 1;
    }

    path
}
