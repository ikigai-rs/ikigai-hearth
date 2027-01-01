//! The declarations: one TOML file for each source, each context and each caller, under `hearth/`
//! in the config home.
//!
//! [`parse`] answers every problem it finds, each as one sentence that names the file, the key and
//! the fix. It opens nothing itself: a [`Shelf`] at the edge lists and reads the files, and says
//! what is at a path. So the same rules hold in every build.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ikigai_core::Iri;
use toml::{Table, Value};

use super::text::{either, plain};
use super::Build;

/// The directory of declarations inside the config home.
pub const DIRECTORY: &str = "hearth";

/// The longest path a Unix socket can have here, without its closing NUL.
pub const SOCKET_PATH_MAX: usize = if cfg!(target_os = "linux") { 107 } else { 103 };

/// The prefixes a source may not take, with whose they are.
const TAKEN: [(&str, &str); 3] = [
    (crate::OWN_PREFIX, "this host's own names"),
    ("urn:kernel", "the kernel's own names"),
    ("urn:stream", "the kernel's own names"),
];

/// Everything declared, with nothing wrong with it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Declared {
    /// The sources, by name.
    pub sources: BTreeMap<String, Source>,
    /// The contexts, by name.
    pub contexts: BTreeMap<String, Context>,
    /// The callers, by name.
    pub callers: BTreeMap<String, Caller>,
}

/// One context: a public name, and where it sends each name it changes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Context {
    /// The name others know it by, such as `urn:iki:context:screen-reader:jaws`.
    pub name: String,
    /// Each name it changes, and the name it sends it to.
    pub send: BTreeMap<String, String>,
    /// The prefixes whose names only the machine that answers them can put together in this
    /// context. A request for one is refused: no request carries a context yet.
    pub there: Vec<String>,
}

/// Where a caller's contexts send `name`: each context that sends it, and where, in order.
///
/// The last context listed is asked first, and the first that sends the name sends it. The new
/// name is asked again, of every context, until none sends it. Empty when none sends `name`.
///
/// # Errors
///
/// The names in a loop, the first of them again at the end, when the sends lead back to one.
pub fn follow(
    contexts: &[(&str, &Context)],
    name: &str,
) -> Result<Vec<(String, String)>, Vec<String>> {
    let mut trail = Vec::new();
    let mut seen = vec![name.to_string()];
    let mut at = name.to_string();
    loop {
        let sends = contexts.iter().rev().find_map(|(called, context)| {
            let to = context.send.get(&at).filter(|to| **to != at)?;
            Some((called.to_string(), to.clone()))
        });
        let Some((called, to)) = sends else {
            return Ok(trail);
        };
        let looped = seen.contains(&to);
        seen.push(to.clone());
        if looped {
            return Err(seen);
        }
        trail.push((called, to.clone()));
        at = to;
    }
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
    /// The names of the contexts it is in. The last one is asked first.
    pub context: Vec<String>,
}

/// Where the declarations are read from, and what is at a path, as the build's edge sees them.
///
/// Every path a declaration names is only looked at through this, so a build without direct file
/// access still reads its declarations by the same rules.
pub trait Shelf {
    /// The names in a directory under the config home, such as `hearth/source`, unsorted, and a
    /// problem for each that could not be listed. A directory that is not there holds nothing.
    fn listing(&self, inside: &str) -> (Vec<String>, Vec<String>);
    /// The text of the declaration at `at`, under the config home, or what is wrong with it.
    fn declaration(&self, at: &str) -> Result<String, String>;
    /// The path a declaration wrote, with a leading `~` made the user's home.
    fn path(&self, written: &str) -> Result<PathBuf, String>;
    /// That `at` is a directory, or why it is not, such as "does not exist".
    fn directory(&self, at: &Path) -> Result<(), String>;
    /// Whether `socket` is in this host's own directory of doors, by any way there.
    fn is_own_door(&self, socket: &Path) -> bool;
    /// Where one caller's socket would be.
    fn door(&self, caller: &str) -> PathBuf;
    /// That the callers' sockets are in a directory only its owner can enter.
    fn doors_are_private(&self) -> Result<(), String>;
}

/// Reads every declaration on `shelf`, as `build` can serve it.
///
/// # Errors
///
/// Every problem, in a stable order, each as one sentence.
pub fn parse(shelf: &dyn Shelf, build: Build) -> Result<Declared, Vec<String>> {
    let mut reading = Reading {
        shelf,
        build,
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
    let mut contexts = Vec::new();
    for (name, file) in reading.files("context") {
        contexts.push(name.clone());
        if let Some(context) = file.and_then(|file| reading.context(&file)) {
            declared.contexts.insert(name, context);
        }
    }
    reading.public_names_apart(&declared.contexts);
    let mut any_caller = false;
    let mut every_caller_read = true;
    for (name, file) in reading.files("caller") {
        any_caller = true;
        let caller = file.and_then(|file| reading.caller(&name, &file, &named, &contexts));
        match caller {
            Some(caller) => {
                reading.no_loop(&name, &caller, &declared.contexts);
                declared.callers.insert(name, caller);
            }
            None => every_caller_read = false,
        }
    }
    // Which contexts a caller lists is not known while its file has a problem, and saying that
    // nobody is in one then would be false advice.
    if every_caller_read {
        reading.every_context_listed(&contexts, &declared.callers);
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
    shelf: &'a dyn Shelf,
    build: Build,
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
            if !["source", "context", "caller"].contains(&name.as_str()) {
                let shown = format!("{DIRECTORY}/{}", plain(&name));
                self.say(
                    &shown,
                    format_args!(
                        "nothing reads this; move it into {DIRECTORY}/source, \
                         {DIRECTORY}/context or {DIRECTORY}/caller, or take it away."
                    ),
                );
            }
        }
    }

    /// The names in a directory of the config home, sorted, without the ones an editor or a file
    /// manager leaves behind. A directory that does not exist holds nothing.
    fn listing(&mut self, inside: &str) -> Vec<String> {
        let (mut names, problems) = self.shelf.listing(inside);
        for problem in problems {
            self.say(inside, problem);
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
            let text = match self.shelf.declaration(&format!("{inside}/{entry}")) {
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
            .and_then(|prefix| self.prefix(file, "prefix", prefix));
        let copy = self.copy(file);
        let kind = match kind?.as_str() {
            lacked @ ("file" | "peer") if !self.build.has_source(lacked) => {
                self.say(
                    &file.shown,
                    format_args!(
                        "`kind` is \"{lacked}\", which the {} build lacks; declare it on a \
                         native host, and mount that host here.",
                        self.build.word()
                    ),
                );
                return None;
            }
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

    fn caller(
        &mut self,
        name: &str,
        file: &File,
        sources: &[String],
        contexts: &[String],
    ) -> Option<Caller> {
        self.known_keys(file, "a caller", &["door", "grant", "source", "context"]);
        let door = self.text(file, "door", "door = \"socket\"");
        let door = door.filter(|door| match door.as_str() {
            lacked @ "socket" if !self.build.has_door(lacked) => {
                self.say(
                    &file.shown,
                    format_args!(
                        "`door` is \"{lacked}\", which the {} build lacks; serve this caller \
                         from a native host.",
                        self.build.word()
                    ),
                );
                false
            }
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
        let source = source.filter(|listed| self.declared(file, "source", listed, sources));
        let context = match file.table.contains_key("context") {
            true => self.list(file, "context", "context = [\"jaws\"]"),
            false => Some(Vec::new()),
        };
        let context = context.filter(|listed| self.declared(file, "context", listed, contexts));
        door?;
        Some(Caller {
            grant: grant?,
            source: source?,
            context: context?,
        })
    }

    /// Whether every name a caller lists under `key` is declared in the directory of that name.
    fn declared(&mut self, file: &File, key: &str, listed: &[String], declared: &[String]) -> bool {
        let mut good = true;
        for name in listed.iter().filter(|name| !declared.contains(name)) {
            good = false;
            let name = plain(name);
            self.say(
                &file.shown,
                format_args!(
                    "`{key}` lists \"{name}\", which nobody declared; add \
                     {DIRECTORY}/{key}/{name}.toml or take \"{name}\" out."
                ),
            );
        }
        good
    }

    fn context(&mut self, file: &File) -> Option<Context> {
        self.known_keys(file, "a context", &["name", "send", "there"]);
        let example = "name = \"urn:iki:context:screen-reader:jaws\"";
        let name = self.text(file, "name", example);
        let name = name.filter(|name| self.urn(file, "name", name, example));
        let send = self.send(file);
        let there = match file.table.contains_key("there") {
            true => self.list(file, "there", "there = [\"urn:skills\"]"),
            false => Some(Vec::new()),
        };
        let there = there.and_then(|there| {
            let good = there
                .iter()
                .filter_map(|prefix| self.prefix(file, "there", prefix.clone()));
            let good: Vec<String> = good.collect();
            (good.len() == there.len()).then_some(good)
        });
        Some(Context {
            name: name?,
            send: send?,
            there: there?,
        })
    }

    /// The `send` table: each name a context changes, and where it sends it.
    fn send(&mut self, file: &File) -> Option<BTreeMap<String, String>> {
        const EXAMPLE: &str = "[send] \"urn:skills:reader\" = \"urn:skills:reader:jaws\"";
        let Some(value) = file.table.get("send") else {
            return Some(BTreeMap::new());
        };
        let Some(table) = value.as_table() else {
            self.say(
                &file.shown,
                format_args!("`send` must be a table of names, such as {EXAMPLE}."),
            );
            return None;
        };
        let mut send = BTreeMap::new();
        let mut good = true;
        for (from, to) in table {
            let Some(to) = to.as_str() else {
                self.say(
                    &file.shown,
                    format_args!(
                        "`send` gives \"{}\" something other than a name in quotes; write one, \
                         such as {EXAMPLE}.",
                        plain(from)
                    ),
                );
                good = false;
                continue;
            };
            let both = self.urn(file, "send", from, EXAMPLE) & self.urn(file, "send", to, EXAMPLE);
            if both && from == to {
                self.say(
                    &file.shown,
                    format_args!(
                        "`send` sends \"{}\" to itself, which changes nothing; take it out.",
                        plain(from)
                    ),
                );
            }
            good &= both && from != to;
            send.insert(from.clone(), to.to_string());
        }
        good.then_some(send)
    }

    /// Whether `name`, written under `key`, is a whole URN that is not this host's or the
    /// kernel's.
    fn urn(&mut self, file: &File, key: &str, name: &str, example: &str) -> bool {
        let shown = plain(name).into_owned();
        let whole = name.strip_prefix("urn:").is_some_and(|rest| {
            !rest.is_empty() && !rest.ends_with(':') && ikigai_core::is_iri_safe(name)
        });
        if !whole || Iri::parse(name).is_err() {
            self.say(
                &file.shown,
                format_args!(
                    "`{key}` has \"{shown}\", which is not a name; write urn: and then the rest, \
                     such as {example}."
                ),
            );
            return false;
        }
        if let Some((taken, whose)) = TAKEN.iter().find(|(taken, _)| overlap(taken, name)) {
            self.say(
                &file.shown,
                format_args!(
                    "`{key}` has \"{shown}\", and {taken} holds {whose}, which no context \
                     changes; take it out."
                ),
            );
            return false;
        }
        true
    }

    /// Two contexts with one public name would be one context to anyone who is told it.
    fn public_names_apart(&mut self, contexts: &BTreeMap<String, Context>) {
        let all: Vec<_> = contexts.iter().collect();
        for (i, (name, context)) in all.iter().enumerate() {
            let Some((other, _)) = all[..i]
                .iter()
                .find(|(_, before)| before.name == context.name)
            else {
                continue;
            };
            self.say(
                &format!("{DIRECTORY}/context/{name}.toml"),
                format_args!(
                    "`name` is \"{}\", which {DIRECTORY}/context/{other}.toml has too; give one \
                     of them another name.",
                    context.name
                ),
            );
        }
    }

    /// A caller whose contexts send a name around in a circle would never get an answer.
    fn no_loop(&mut self, name: &str, caller: &Caller, contexts: &BTreeMap<String, Context>) {
        let listed: Vec<(&str, &Context)> = caller
            .context
            .iter()
            .filter_map(|listed| Some((listed.as_str(), contexts.get(listed)?)))
            .collect();
        let sent = listed.iter().flat_map(|(_, context)| context.send.keys());
        let mut loops: Vec<Vec<String>> = Vec::new();
        for from in sent {
            let Err(mut circle) = follow(&listed, from) else {
                continue;
            };
            // One loop is said once, from the name it is first seen at.
            let last = circle.pop().unwrap_or_default();
            let start = circle.iter().position(|at| *at == last).unwrap_or(0);
            let mut circle = circle.split_off(start);
            let least = (0..circle.len()).min_by_key(|&i| &circle[i]).unwrap_or(0);
            circle.rotate_left(least);
            if !loops.contains(&circle) {
                loops.push(circle);
            }
        }
        for circle in loops {
            let first = circle.first().cloned().unwrap_or_default();
            let names: Vec<String> = circle
                .iter()
                .map(|at| format!("\"{}\"", plain(at)))
                .collect();
            self.say(
                &format!("{DIRECTORY}/caller/{name}.toml"),
                format_args!(
                    "its contexts send {} and back to \"{}\", so it would never be answered; take \
                     one of those sends out, or one of the contexts.",
                    names.join(" to "),
                    plain(&first)
                ),
            );
        }
    }

    /// A context no caller is in is read by nobody.
    fn every_context_listed(&mut self, contexts: &[String], callers: &BTreeMap<String, Caller>) {
        for name in contexts {
            if callers.values().any(|caller| caller.context.contains(name)) {
                continue;
            }
            self.say(
                &format!("{DIRECTORY}/context/{}.toml", plain(name)),
                format_args!(
                    "no caller is in this context; add \"{name}\" to `context` in a caller, or \
                     take the file away."
                ),
            );
        }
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

    /// A prefix written under `key`: a whole name, with no colon at the end.
    fn prefix(&mut self, file: &File, key: &str, prefix: String) -> Option<String> {
        let shown = plain(&prefix).into_owned();
        // `prefix` holds one; a list holds several.
        let is = if key == "prefix" { "is" } else { "has" };
        if let Some(short) = prefix.strip_suffix(':') {
            self.say(
                &file.shown,
                format_args!(
                    "`{key}` {is} \"{shown}\", which ends in a colon; write \"{}\".",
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
                    "`{key}` {is} \"{shown}\", which is not a name; write urn: and then letters, \
                     digits and colons, such as \"urn:notes\"."
                ),
            );
            return None;
        }
        if let Some((taken, whose)) = TAKEN.iter().find(|(taken, _)| overlap(taken, &prefix)) {
            self.say(
                &file.shown,
                format_args!(
                    "`{key}` {is} \"{shown}\", and {taken} holds {whose}; choose another, such as \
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
        match self.shelf.path(&written) {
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
        let Err(why) = self.shelf.directory(&at) else {
            return Some(at);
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
        if self.shelf.is_own_door(&at) {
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

    /// Whether the operating system can bind this caller's socket.
    fn door_fits(&mut self, name: &str, file: &File) -> bool {
        let door = self.shelf.door(name);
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
        if let Err(problem) = self.shelf.doors_are_private() {
            self.problems.push(problem);
        }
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    use super::{parse, Shelf};
    use crate::rules::Build;

    /// Declarations held in memory, as a build with no direct file access reads them.
    struct Held(BTreeMap<&'static str, &'static str>);

    impl Shelf for Held {
        fn listing(&self, inside: &str) -> (Vec<String>, Vec<String>) {
            let names = self.0.keys().filter_map(|at| {
                let (directory, name) = at.rsplit_once('/')?;
                let top = at
                    .split_once('/')
                    .map(|(top, rest)| (top, rest.split('/').next()));
                match (directory == inside, inside == super::DIRECTORY, top) {
                    (true, _, _) => Some(name.to_string()),
                    (_, true, Some((_, Some(kind)))) => Some(kind.to_string()),
                    _ => None,
                }
            });
            let mut names: Vec<String> = names.collect();
            names.dedup();
            (names, Vec::new())
        }

        fn declaration(&self, at: &str) -> Result<String, String> {
            self.0
                .get(at)
                .map(|text| text.to_string())
                .ok_or_else(|| "gone".to_string())
        }

        fn path(&self, written: &str) -> Result<PathBuf, String> {
            Ok(PathBuf::from(written))
        }

        fn directory(&self, _: &Path) -> Result<(), String> {
            Ok(())
        }

        fn is_own_door(&self, _: &Path) -> bool {
            false
        }

        fn door(&self, caller: &str) -> PathBuf {
            PathBuf::from(format!("/d/{caller}.sock"))
        }

        fn doors_are_private(&self) -> Result<(), String> {
            Ok(())
        }
    }

    fn held(source_kind: &'static str) -> Held {
        let source = match source_kind {
            "file" => "kind = \"file\"\nprefix = \"urn:notes\"\ndirectory = \"/n\"\n",
            _ => "kind = \"peer\"\nprefix = \"urn:notes\"\nsocket = \"/p.sock\"\n",
        };
        Held(BTreeMap::from([
            ("hearth/source/notes.toml", source),
            (
                "hearth/caller/planner.toml",
                "door = \"socket\"\ngrant = [\"urn:cap:fs:read:.\"]\nsource = [\"notes\"]\n",
            ),
        ]))
    }

    #[test]
    fn a_native_build_reads_the_same_declarations_from_memory() {
        for kind in ["file", "peer"] {
            let declared = parse(&held(kind), Build::Native).expect("the declarations are good");
            assert_eq!(declared.sources["notes"].kind.word(), kind);
            assert_eq!(declared.callers["planner"].source, ["notes"]);
        }
    }

    #[test]
    fn a_source_or_door_the_build_lacks_is_refused_by_naming_the_build() {
        for build in [Build::Wasi, Build::Browser] {
            for kind in ["file", "peer"] {
                let problems = parse(&held(kind), build).expect_err("the build lacks them");
                let word = build.word();
                assert_eq!(
                    problems,
                    [
                        format!(
                            "hearth/source/notes.toml: `kind` is \"{kind}\", which the {word} \
                             build lacks; declare it on a native host, and mount that host here."
                        ),
                        format!(
                            "hearth/caller/planner.toml: `door` is \"socket\", which the {word} \
                             build lacks; serve this caller from a native host."
                        ),
                    ]
                );
            }
        }
    }
}
