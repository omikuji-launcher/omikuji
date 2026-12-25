use std::path::{Path, PathBuf};

pub struct SetupMarker {
    path: PathBuf,
    contents: String,
}

impl SetupMarker {
    pub fn new(prefix: &Path, name: &str, contents: String) -> Self {
        Self {
            path: prefix.join(format!(".omikuji-{name}")),
            contents,
        }
    }

    pub fn is_current(&self) -> bool {
        fs_err::read_to_string(&self.path).is_ok_and(|written| written == self.contents)
    }

    pub fn write(&self) -> std::io::Result<()> {
        fs_err::write(&self.path, &self.contents)
    }
}
