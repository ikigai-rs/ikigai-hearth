//! Where a native host's declarations are read from: files under `hearth/` in the config home.
//!
//! The rules for what they say are in [`crate::declare::parse`]; this is the shelf it reads from.

use std::path::{Path, PathBuf};

use crate::declare::{parse, Declared, Shelf, DIRECTORY};
use crate::rules::text::plain;
use crate::rules::Build;

/// The longest declaration that is read, in bytes. One of a few hundred is long already.
const DECLARATION_MAX: u64 = 65_536;

/// Where a host's files are.
#[derive(Clone, Debug)]
pub struct Homes {
    /// The config home, which holds [`DIRECTORY`].
    pub config: PathBuf,
    /// The data home, which holds the callers' sockets.
    pub data: PathBuf,
    /// The user's home, which a leading `~` in a declaration stands for.
    pub user: Option<PathBuf>,
}

impl Homes {
    /// The directory the declarations are in.
    pub fn declarations(&self) -> PathBuf {
        self.config.join(DIRECTORY)
    }

    /// The directory the callers' sockets are in.
    pub fn doors(&self) -> PathBuf {
        self.data.join(DIRECTORY).join("caller")
    }

    /// One caller's socket.
    pub fn door(&self, caller: &str) -> PathBuf {
        self.doors().join(format!("{caller}.sock"))
    }
}

/// Reads every declaration. It opens files and changes none.
///
/// # Errors
///
/// Every problem, in a stable order, each as one sentence.
pub fn read(homes: &Homes) -> Result<Declared, Vec<String>> {
    parse(homes, Build::THIS)
}

impl Shelf for Homes {
    fn listing(&self, inside: &str) -> (Vec<String>, Vec<String>) {
        let entries = match std::fs::read_dir(self.config.join(inside)) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Vec::new(), Vec::new()),
            Err(e) => {
                let problem = format!("it cannot be listed ({e}); let its owner read it.");
                return (Vec::new(), vec![problem]);
            }
        };
        let (mut names, mut problems) = (Vec::new(), Vec::new());
        for entry in entries {
            match entry {
                Ok(entry) => names.push(entry.file_name().to_string_lossy().into_owned()),
                Err(e) => problems.push(format!("it cannot be listed ({e}); try again.")),
            }
        }
        (names, problems)
    }

    /// Its kind and length are looked at before it is opened: reading a pipe waits for a writer,
    /// and a very long file is no declaration.
    fn declaration(&self, at: &str) -> Result<String, String> {
        let at = self.config.join(at);
        let unread = |e: std::io::Error| {
            format!("it cannot be read ({e}); make it a text file you can read.")
        };
        let found = std::fs::metadata(&at).map_err(unread)?;
        if !found.is_file() {
            return Err(
                "it is not a file; put a text file of this name here, or take it away.".to_string(),
            );
        }
        if found.len() > DECLARATION_MAX {
            return Err(format!(
                "it is longer than {DECLARATION_MAX} bytes, which no declaration needs; shorten it \
                 or take it away."
            ));
        }
        std::fs::read_to_string(&at).map_err(unread)
    }

    fn path(&self, written: &str) -> Result<PathBuf, String> {
        ikigai_resolve::expand_home(written, self.user.as_deref()).map_err(|why| why.to_string())
    }

    fn directory(&self, at: &Path) -> Result<(), String> {
        match std::fs::metadata(at) {
            Ok(found) if found.is_dir() => Ok(()),
            Ok(_) => Err("is not a directory".to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err("does not exist".to_string()),
            Err(e) => Err(format!("cannot be opened ({e})")),
        }
    }

    fn is_own_door(&self, socket: &Path) -> bool {
        let doors = self.doors();
        let real = |at: &Path| std::fs::canonicalize(at).ok();
        socket.starts_with(&doors)
            || real(&doors).is_some_and(|doors| socket.parent().and_then(real) == Some(doors))
    }

    fn door(&self, caller: &str) -> PathBuf {
        Homes::door(self, caller)
    }

    fn doors_are_private(&self) -> Result<(), String> {
        check_private(&self.doors())
    }
}

/// That `directory` is one only its owner can enter, or is not there yet.
///
/// # Errors
///
/// The sentence that says what to change.
pub fn check_private(directory: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let shown = directory.to_string_lossy();
    let shown = plain(&shown);
    match std::fs::metadata(directory) {
        Ok(found) if !found.is_dir() => Err(format!(
            "{shown}: the callers' sockets go in a directory of this name; move the file away."
        )),
        Ok(found) if found.permissions().mode() & 0o077 != 0 => Err(format!(
            "{shown}: others on this machine can enter it, and the callers' sockets are in it; \
             run chmod 700 on it."
        )),
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!(
            "{shown}: it cannot be opened ({e}); let its owner read it."
        )),
    }
}
