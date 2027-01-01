//! The declarations: one TOML file for each source and each caller, under `hearth/` in the
//! config home.
//!
//! [`read`] answers every problem it finds, each as one sentence that names the file, the key and
//! the fix. It opens files and changes none.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ikigai_core::Iri;
use toml::{Table, Value};

use crate::text::{either, plain};

/// The directory of declarations inside the config home.
pub const DIRECTORY: &str = "hearth";

/// The longest path a Unix socket can have here, without its closing NUL.
pub const SOCKET_PATH_MAX: usize = if cfg!(target_os = "linux") { 107 } else { 103 };

/// The longest declaration that is read, in bytes. One of a few hundred is long already.
const DECLARATION_MAX: u64 = 65_536;

/// The prefixes a source may not take, with whose they are.
const TAKEN: [(&str, &str); 3] = [
    (crate::OWN_PREFIX, "this host's own names"),
    ("urn:kernel", "the kernel's own names"),
    ("urn:stream", "the kernel's own names"),
];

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

/// Everything declared, with nothing wrong with it.
#[derive(Clone, Debug, Default)]
pub struct Declared {
    /// The sources, by name.
    pub sources: BTreeMap<String, Source>,
    /// The callers, by name.
    pub callers: BTreeMap<String, Caller>,
}

/// One source: a prefix, and what answers under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    /// The name every resource of this source begins with, such as `urn:notes`.
    pub prefix: String,
    /// What answers.
    pub kind: Kind,
}

/// What answers for a source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The files of one directory, read-only.
    File {
        /// The directory.
        directory: PathBuf,
    },
    /// Another ikigai host.
    Peer {
        /// The Unix socket it listens on.
        socket: PathBuf,
    },
}

impl Kind {
    /// The word a declaration uses.
    pub fn word(&self) -> &'static str {
        match self {
            Kind::File { .. } => "file",
            Kind::Peer { .. } => "peer",
        }
    }
}

/// One caller: what it may do, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    /// The scopes it holds. Nothing it asks is resolved under more than these.
    pub grant: Vec<String>,
    /// The names of the sources it can reach.
    pub source: Vec<String>,
}

/// Reads every declaration.
///
/// # Errors
///
/// Every problem, in a stable order, each as one sentence.
pub fn read(homes: &Homes) -> Result<Declared, Vec<String>> {
    let mut reading = Reading {
        homes,
        problems: Vec::new(),
    };
    let mut declared = Declared::default();
    reading.only_known_directories();
    let mut named = Vec::new();
    for (name, file) in reading.files("source") {
        named.push(name.clone());
        if let Some(source) = file.and_then(|file| reading.source(&file)) {
            declared.sources.insert(name, source);
        }
    }
    reading.prefixes_apart(&declared.sources);
    let mut any_caller = false;
    for (name, file) in reading.files("caller") {
        any_caller = true;
        if let Some(caller) = file.and_then(|file| reading.caller(&name, &file, &named)) {
            declared.callers.insert(name, caller);
        }
    }
    if !any_caller {
        reading.problems.push(format!(
            "{DIRECTORY}/caller: no caller is declared, so there is nobody to serve; add a file \
             such as {DIRECTORY}/caller/agent.toml."
        ));
    }
    reading.doors_are_private();
    match reading.problems.is_empty() {
        true => Ok(declared),
        false => Err(reading.problems),
    }
}

struct Reading<'a> {
    homes: &'a Homes,
    problems: Vec<String>,
}

/// One declaration file, parsed.
struct File {
    /// Its path from the config home, as a sentence names it.
    shown: String,
    table: Table,
}

impl Reading<'_> {
    fn say(&mut self, file: &str, problem: impl std::fmt::Display) {
        self.problems.push(format!("{file}: {problem}"));
    }

    /// `hearth/sources/` would otherwise be a directory of declarations nobody reads.
    fn only_known_directories(&mut self) {
        for name in self.listing(DIRECTORY) {
            if name != "source" && name != "caller" {
                let shown = format!("{DIRECTORY}/{}", plain(&name));
                self.say(
                    &shown,
                    format_args!(
                        "nothing reads this; move it into {DIRECTORY}/source or \
                         {DIRECTORY}/caller, or take it away."
                    ),
                );
            }
        }
    }

    /// The names in a directory of the config home, sorted, without the ones an editor or a file
    /// manager leaves behind. A directory that does not exist holds nothing.
    fn listing(&mut self, inside: &str) -> Vec<String> {
        let entries = match std::fs::read_dir(self.homes.config.join(inside)) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
            Err(e) => {
                self.say(
                    inside,
                    format_args!("it cannot be listed ({e}); let its owner read it."),
                );
                return Vec::new();
            }
        };
        let mut names = Vec::new();
        for entry in entries {
            match entry {
                Ok(entry) => names.push(entry.file_name().to_string_lossy().into_owned()),
                Err(e) => self.say(
                    inside,
                    format_args!("it cannot be listed ({e}); try again."),
                ),
            }
        }
        names.retain(|name| !name.starts_with(['.', '#']) && !name.ends_with('~'));
        names.sort();
        names
    }

    /// The files of one type by the name each declares, without the content of one that could not
    /// be read: it is still declared, so a caller that lists it is not wrong too.
    fn files(&mut self, of: &str) -> Vec<(String, Option<File>)> {
        let inside = format!("{DIRECTORY}/{of}");
        let mut files = Vec::new();
        for entry in self.listing(&inside) {
            let shown = format!("{inside}/{}", plain(&entry));
            let Some(name) = entry.strip_suffix(".toml") else {
                self.say(
                    &shown,
                    "a declaration is a file ending in .toml; rename it or take it away.",
                );
                continue;
            };
            if !is_name(name) {
                self.say(
                    &shown,
                    format_args!(
                        "`{}` is not a name; rename the file with lowercase letters, digits and \
                         single hyphens, such as {of}-1.toml.",
                        plain(name)
                    ),
                );
                continue;
            }
            let text = match declaration(&self.homes.config.join(&inside).join(&entry)) {
                Ok(text) => text,
                Err(problem) => {
                    self.say(&shown, problem);
                    files.push((name.to_string(), None));
                    continue;
                }
            };
            let table = match text.parse::<Table>() {
                Ok(table) => Some(table),
                Err(e) => {
                    let before = e.span().and_then(|span| text.get(..span.start));
                    let line = before.map_or(1, |before| before.matches('\n').count() + 1);
                    let said = e.message().lines().collect::<Vec<_>>().join(", ");
                    self.say(
                        &shown,
                        format_args!("line {line} is not TOML ({}); correct it.", plain(&said)),
                    );
                    None
                }
            };
            files.push((name.to_string(), table.map(|table| File { shown, table })));
        }
        files
    }

    fn source(&mut self, file: &File) -> Option<Source> {
        const KINDS: &str = "use \"file\" or \"peer\".";
        let kind = self.text(file, "kind", "kind = \"file\"");
        let prefix = self
            .text(file, "prefix", "prefix = \"urn:notes\"")
            .and_then(|prefix| self.prefix(file, prefix));
        let copy = self.copy(file);
        let kind = match kind?.as_str() {
            "file" => {
                self.known_keys(
                    file,
                    "a file source",
                    &["kind", "prefix", "directory", "copy"],
                );
                let directory = self.path(file, "directory", "directory = \"~/notes\"");
                Kind::File {
                    directory: directory.and_then(|at| self.directory(file, at))?,
                }
            }
            "peer" => {
                self.known_keys(file, "a peer source", &["kind", "prefix", "socket", "copy"]);
                let socket = self.path(file, "socket", "socket = \"/run/office-mac.sock\"");
                Kind::Peer {
                    socket: socket.and_then(|at| self.peer_socket(file, at))?,
                }
            }
            later @ ("repo" | "database" | "api" | "content" | "pod") => {
                self.say(
                    &file.shown,
                    format_args!("`kind` is \"{later}\", which is not built yet; {KINDS}"),
                );
                return None;
            }
            other => {
                self.say(
                    &file.shown,
                    format_args!(
                        "`kind` is \"{}\", which is not a kind of source; {KINDS}",
                        plain(other)
                    ),
                );
                return None;
            }
        };
        copy?;
        Some(Source {
            prefix: prefix?,
            kind,
        })
    }

    fn caller(&mut self, name: &str, file: &File, sources: &[String]) -> Option<Caller> {
        self.known_keys(file, "a caller", &["door", "grant", "source"]);
        let door = self.text(file, "door", "door = \"socket\"");
        let door = door.filter(|door| match door.as_str() {
            "socket" => self.door_fits(name, file),
            later @ ("mcp" | "quic" | "rest") => {
                self.say(
                    &file.shown,
                    format_args!("`door` is \"{later}\", which is not built yet; use \"socket\"."),
                );
                false
            }
            other => {
                self.say(
                    &file.shown,
                    format_args!(
                        "`door` is \"{}\", which is not a door; use \"socket\".",
                        plain(other)
                    ),
                );
                false
            }
        });
        let grant = self.list(file, "grant", "grant = [\"urn:cap:fs:read:.\"]");
        let grant = grant.filter(|grant| {
            let good = grant.iter().filter(|scope| self.scope(file, scope));
            good.count() == grant.len()
        });
        let source = self.list(file, "source", "source = [\"notes\"]");
        let source = source.filter(|listed| {
            let mut good = true;
            for name in listed.iter().filter(|name| !sources.contains(name)) {
                good = false;
                let name = plain(name);
                self.say(
                    &file.shown,
                    format_args!(
                        "`source` lists \"{name}\", which nobody declared; add \
                         {DIRECTORY}/source/{name}.toml or take \"{name}\" out."
                    ),
                );
            }
            good
        });
        door?;
        Some(Caller {
            grant: grant?,
            source: source?,
        })
    }

    fn known_keys(&mut self, file: &File, what: &str, known: &[&str]) {
        for key in file
            .table
            .keys()
            .filter(|key| !known.contains(&key.as_str()))
        {
            self.say(
                &file.shown,
                format_args!(
                    "`{}` is not a key of {what}; use {}.",
                    plain(key),
                    either(known)
                ),
            );
        }
    }

    /// A key whose value is text. `example` is the line that would be right.
    fn text(&mut self, file: &File, key: &str, example: &str) -> Option<String> {
        match file.table.get(key) {
            Some(Value::String(text)) if !text.is_empty() => return Some(text.clone()),
            Some(Value::String(_)) => self.say(
                &file.shown,
                format_args!("`{key}` is empty; write one, such as {example}."),
            ),
            Some(_) => self.say(
                &file.shown,
                format_args!("`{key}` must be text in quotes, such as {example}."),
            ),
            None => self.say(
                &file.shown,
                format_args!("`{key}` is missing; add it, such as {example}."),
            ),
        }
        None
    }

    /// A key whose value is a list of texts, each there once.
    fn list(&mut self, file: &File, key: &str, example: &str) -> Option<Vec<String>> {
        let Some(value) = file.table.get(key) else {
            self.say(
                &file.shown,
                format_args!("`{key}` is missing; add it, such as {example}."),
            );
            return None;
        };
        let texts = value.as_array().and_then(|items| {
            let texts = items.iter().map(|item| item.as_str().map(str::to_string));
            texts.collect::<Option<Vec<String>>>()
        });
        let Some(texts) = texts else {
            self.say(
                &file.shown,
                format_args!("`{key}` must be a list of texts in quotes, such as {example}."),
            );
            return None;
        };
        let mut once: Vec<String> = Vec::new();
        for text in texts {
            if once.contains(&text) {
                self.say(
                    &file.shown,
                    format_args!(
                        "`{key}` lists \"{}\" more than once; keep one of them.",
                        plain(&text)
                    ),
                );
                return None;
            }
            once.push(text);
        }
        Some(once)
    }

    /// The copy rule. Left out, it is `never`.
    fn copy(&mut self, file: &File) -> Option<()> {
        if !file.table.contains_key("copy") {
            return Some(());
        }
        let rule = self.text(file, "copy", "copy = \"never\"")?;
        let why = match rule.as_str() {
            "never" => return Some(()),
            "forever" | "until-told" | "ask" | "up-to" => "is not built yet",
            _ => "is not a copy rule",
        };
        self.say(
            &file.shown,
            format_args!(
                "`copy` is \"{}\", which {why}; use \"never\", the only rule built so far.",
                plain(&rule)
            ),
        );
        None
    }

    fn prefix(&mut self, file: &File, prefix: String) -> Option<String> {
        let shown = plain(&prefix).into_owned();
        if let Some(short) = prefix.strip_suffix(':') {
            self.say(
                &file.shown,
                format_args!(
                    "`prefix` is \"{shown}\", which ends in a colon; write \"{}\".",
                    plain(short.trim_end_matches(':'))
                ),
            );
            return None;
        }
        let part = |part: &str| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-._".contains(c))
        };
        let names = prefix.strip_prefix("urn:");
        if !names.is_some_and(|names| names.split(':').all(part)) {
            self.say(
                &file.shown,
                format_args!(
                    "`prefix` is \"{shown}\", which is not a name; write urn: and then letters, \
                     digits and colons, such as \"urn:notes\"."
                ),
            );
            return None;
        }
        if let Some((taken, whose)) = TAKEN.iter().find(|(taken, _)| overlap(taken, &prefix)) {
            self.say(
                &file.shown,
                format_args!(
                    "`prefix` is \"{shown}\", and {taken} holds {whose}; choose another, such as \
                     \"urn:notes\"."
                ),
            );
            return None;
        }
        Some(prefix)
    }

    /// Two sources that answer for one name would leave it to chance which one does.
    fn prefixes_apart(&mut self, sources: &BTreeMap<String, Source>) {
        let all: Vec<_> = sources.iter().collect();
        for (i, (name, source)) in all.iter().enumerate() {
            let Some((other, theirs)) = all[..i]
                .iter()
                .find(|(_, before)| overlap(&before.prefix, &source.prefix))
            else {
                continue;
            };
            self.say(
                &format!("{DIRECTORY}/source/{name}.toml"),
                format_args!(
                    "`prefix` is \"{}\", which overlaps \"{}\" in {DIRECTORY}/source/{other}.toml; \
                     give one of them another prefix.",
                    source.prefix, theirs.prefix
                ),
            );
        }
    }

    fn path(&mut self, file: &File, key: &str, example: &str) -> Option<PathBuf> {
        let written = self.text(file, key, example)?;
        let home = self.homes.user.as_deref();
        match ikigai_resolve::expand_home(&written, home) {
            Ok(path) if path.is_absolute() => Some(path),
            Ok(_) => {
                self.say(
                    &file.shown,
                    format_args!(
                        "`{key}` is \"{}\", which depends on where the host is started; begin it \
                         with / or ~/.",
                        plain(&written)
                    ),
                );
                None
            }
            Err(why) => {
                self.say(&file.shown, format_args!("`{key}`: {}.", plain(&why)));
                None
            }
        }
    }

    fn directory(&mut self, file: &File, at: PathBuf) -> Option<PathBuf> {
        let why = match std::fs::metadata(&at) {
            Ok(found) if found.is_dir() => return Some(at),
            Ok(_) => "is not a directory".to_string(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => "does not exist".to_string(),
            Err(e) => format!("cannot be opened ({e})"),
        };
        self.say(
            &file.shown,
            format_args!(
                "`directory` is \"{}\", which {why}; name a directory that is there.",
                plain(&at.to_string_lossy())
            ),
        );
        None
    }

    fn peer_socket(&mut self, file: &File, at: PathBuf) -> Option<PathBuf> {
        let shown = at.to_string_lossy().into_owned();
        if self.is_own_door(&at) {
            self.say(
                &file.shown,
                format_args!(
                    "`socket` is \"{}\", one of this host's own doors; name the socket of \
                     another host.",
                    plain(&shown)
                ),
            );
            return None;
        }
        let long = at.as_os_str().len();
        if long > SOCKET_PATH_MAX {
            self.say(
                &file.shown,
                format_args!(
                    "`socket` is {long} bytes long, and a Unix socket's path holds \
                     {SOCKET_PATH_MAX}; use a shorter path."
                ),
            );
            return None;
        }
        Some(at)
    }

    /// Whether `socket` is in this host's own directory of doors, by any way there: a link, or
    /// `..`.
    fn is_own_door(&self, socket: &Path) -> bool {
        let doors = self.homes.doors();
        let real = |at: &Path| std::fs::canonicalize(at).ok();
        socket.starts_with(&doors)
            || real(&doors).is_some_and(|doors| socket.parent().and_then(real) == Some(doors))
    }

    /// Whether the operating system can bind this caller's socket.
    fn door_fits(&mut self, name: &str, file: &File) -> bool {
        let door = self.homes.door(name);
        let long = door.as_os_str().len();
        if long <= SOCKET_PATH_MAX {
            return true;
        }
        self.say(
            &file.shown,
            format_args!(
                "`door` needs the socket {}, which is {long} bytes long, and a Unix socket's path \
                 holds {SOCKET_PATH_MAX}; rename the caller or use a shorter data home.",
                plain(&door.to_string_lossy())
            ),
        );
        false
    }

    /// A scope a caller can hold. The door adds the principal itself.
    fn scope(&mut self, file: &File, scope: &str) -> bool {
        let shown = plain(scope).into_owned();
        let whole = scope.strip_prefix("urn:cap:").is_some_and(|rest| {
            !rest.is_empty() && !rest.ends_with(':') && ikigai_core::is_iri_safe(scope)
        });
        let why = if !whole || Iri::parse(scope).is_err() {
            "which is not a scope; write one whole, such as \"urn:cap:fs:read:.\"."
        } else if scope.ends_with('*') {
            "and a grant names each scope; write the ones you mean in place of the star."
        } else if scope.starts_with(ikigai_core::PRINCIPAL_SCOPE_PREFIX) {
            "and only the door says who a caller is; take it out."
        } else {
            return true;
        };
        self.say(
            &file.shown,
            format_args!("`grant` lists \"{shown}\", {why}"),
        );
        false
    }

    /// A socket directory others can enter would let them reach a door.
    fn doors_are_private(&mut self) {
        let doors = self.homes.doors();
        if let Err(problem) = check_private(&doors) {
            self.problems.push(problem);
        }
    }
}

/// The text of a declaration, or what is wrong with the file. Its kind and length are looked at
/// before it is opened: reading a pipe waits for a writer, and a very long file is no declaration.
fn declaration(at: &Path) -> Result<String, String> {
    let unread =
        |e: std::io::Error| format!("it cannot be read ({e}); make it a text file you can read.");
    let found = std::fs::metadata(at).map_err(unread)?;
    if !found.is_file() {
        return Err(
            "it is not a file; put a text file of this name here, or take it away.".to_string(),
        );
    }
    if found.len() > DECLARATION_MAX {
        return Err(format!(
            "it is longer than {DECLARATION_MAX} bytes, which no declaration needs; shorten it or \
             take it away."
        ));
    }
    std::fs::read_to_string(at).map_err(unread)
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

/// A name a file, a URN and a sentence can all hold: `notes`, `office-mac`.
fn is_name(name: &str) -> bool {
    let part = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    };
    name.split('-').all(part)
}

/// Whether one prefix is the other, or holds it.
fn overlap(a: &str, b: &str) -> bool {
    let holds = |a: &str, b: &str| b.strip_prefix(a).is_some_and(|rest| rest.starts_with(':'));
    a == b || holds(a, b) || holds(b, a)
}
