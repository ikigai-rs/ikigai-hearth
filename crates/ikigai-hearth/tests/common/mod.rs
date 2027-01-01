//! A host in a directory of its own, run by its binary, and a peer that says what it was asked.
#![allow(dead_code)] // each test file uses its own part of this

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::{Arc, Mutex};

use ikigai_core::{
    ActionSpec, ArgRef, Capability, Description, Endpoint, EndpointSpace, Error, Exact, Invocation,
    Iri, Kernel, ReprType, Representation, Request, Verb,
};
use ikigai_ipc::{Admission, IpcResolver, Limits};
use ikigai_resolve::Resolver;

/// A config home and a data home nobody else uses. Under `/tmp` by name, because a socket's path
/// has to be short and the usual temporary directory on macOS is not.
pub struct Home {
    dir: tempfile::TempDir,
}

impl Home {
    pub fn new() -> Home {
        let dir = tempfile::Builder::new().prefix("h-").tempdir_in("/tmp");
        Home { dir: dir.unwrap() }
    }

    pub fn at(&self, inside: &str) -> PathBuf {
        self.dir.path().join(inside)
    }

    pub fn write(&self, inside: &str, text: &str) -> PathBuf {
        let at = self.at(inside);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, text).unwrap();
        at
    }

    pub fn source(&self, name: &str, text: &str) {
        self.write(&format!("config/hearth/source/{name}.toml"), text);
    }

    pub fn caller(&self, name: &str, text: &str) {
        self.write(&format!("config/hearth/caller/{name}.toml"), text);
    }

    /// A file source over the directory `inside`, which is made.
    pub fn files(&self, name: &str, prefix: &str, inside: &str) {
        std::fs::create_dir_all(self.at(inside)).unwrap();
        let directory = self.at(inside);
        self.source(
            name,
            &format!("kind = \"file\"\nprefix = \"{prefix}\"\ndirectory = {directory:?}\n"),
        );
    }

    pub fn peer(&self, name: &str, prefix: &str, socket: &Path) {
        self.source(
            name,
            &format!("kind = \"peer\"\nprefix = \"{prefix}\"\nsocket = {socket:?}\n"),
        );
    }

    pub fn context(&self, name: &str, text: &str) {
        self.write(&format!("config/hearth/context/{name}.toml"), text);
    }

    /// A caller in the contexts `context`, the last one asked first.
    pub fn grant_in(&self, name: &str, grant: &[&str], source: &[&str], context: &[&str]) {
        self.caller(
            name,
            &format!(
                "door = \"socket\"\ngrant = {grant:?}\nsource = {source:?}\ncontext = {context:?}\n"
            ),
        );
    }

    pub fn grant(&self, name: &str, grant: &[&str], source: &[&str]) {
        self.caller(
            name,
            &format!("door = \"socket\"\ngrant = {grant:?}\nsource = {source:?}\n"),
        );
    }

    pub fn door(&self, caller: &str) -> PathBuf {
        self.at(&format!("data/hearth/caller/{caller}.sock"))
    }

    pub fn program(&self, words: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ikigai-hearth"));
        command.arg("--config-home").arg(self.at("config"));
        command.arg("--data-home").arg(self.at("data"));
        command.args(words);
        command
    }

    pub fn run(&self, words: &[&str]) -> Output {
        self.program(words).output().unwrap()
    }

    /// What a program printed, with this directory's own path as `HOME`.
    pub fn said(&self, bytes: &[u8]) -> String {
        let text = String::from_utf8(bytes.to_vec()).unwrap();
        text.replace(self.dir.path().to_str().unwrap(), "HOME")
    }

    pub fn serve(&self) -> Serving {
        let mut child = self
            .program(&["serve"])
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stderr.take().unwrap());
        let mut banner = String::new();
        while !banner.contains("Ready: ") {
            let read = lines.read_line(&mut banner).unwrap();
            assert!(read > 0, "it stopped before it was ready: {banner}");
        }
        // What it says from here on is read too, or it would have nowhere to say it.
        let later = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&later);
        std::thread::spawn(move || {
            let mut line = Vec::new();
            while lines
                .read_until(b'\n', &mut line)
                .is_ok_and(|read| read > 0)
            {
                kept.lock().unwrap().append(&mut line);
            }
        });
        Serving {
            child,
            banner: self.said(banner.as_bytes()),
            later,
            home: self.dir.path().to_str().unwrap().to_string(),
        }
    }
}

/// A running `serve`, stopped when the test ends.
pub struct Serving {
    child: Child,
    pub banner: String,
    later: Arc<Mutex<Vec<u8>>>,
    home: String,
}

impl Serving {
    /// What it printed after it was ready, with this directory's own path as `HOME`.
    pub fn later(&self) -> String {
        let text = String::from_utf8(self.later.lock().unwrap().clone()).unwrap();
        text.replace(&self.home, "HOME")
    }

    pub fn process(&self) -> u32 {
        self.child.id()
    }
}

impl Drop for Serving {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// What a caller has: a socket, and nothing else.
pub struct Client(IpcResolver);

impl Client {
    pub fn at(socket: &Path) -> Client {
        Client(ikigai_ipc::connect(socket).unwrap())
    }

    pub fn issue(&self, verb: Verb, name: &str, args: &[(&str, &str)]) -> Result<String, Error> {
        let mut request = Request::new(verb, Iri::parse(name).unwrap());
        for (key, value) in args {
            request = request.with_arg(*key, ArgRef::Inline(value.as_bytes().to_vec()));
        }
        let (answer, _) = self.0.issue_as(request, &Capability::root())?;
        Ok(String::from_utf8(answer.bytes).unwrap())
    }

    pub fn read(&self, name: &str) -> Result<String, Error> {
        self.issue(Verb::Source, name, &[])
    }

    pub fn listing(&self) -> Vec<String> {
        let entries = self.0.try_entries().unwrap().unwrap();
        let mut names: Vec<String> = entries.into_iter().map(|entry| entry.pattern).collect();
        // The kernel's own names, which every kernel has.
        names.retain(|name| !name.starts_with("urn:kernel:"));
        names.sort();
        names
    }
}

pub const FREEBUSY: &str = "urn:cap:personal:calendar:read:freebusy";
pub const DETAIL: &str = "urn:cap:personal:calendar:read:detail";

/// How long the slow name of a [`Calendar`] takes.
pub const SLOW: std::time::Duration = std::time::Duration::from_secs(2);

/// A calendar on another host, served to its owner, that keeps what each request was allowed.
#[derive(Clone, Default)]
pub struct Calendar {
    pub held: Arc<Mutex<Vec<Capability>>>,
    /// Each name it was asked for, as it arrived.
    pub asked: Arc<Mutex<Vec<String>>>,
}

impl Calendar {
    pub fn serve(&self, socket: &Path) {
        let answers = |name: &'static str, scope, answer| Answers {
            name,
            scope,
            answer,
            held: Arc::clone(&self.held),
            asked: Arc::clone(&self.asked),
        };
        let bind = |space: EndpointSpace, answers: Answers| {
            space.bind(
                Exact::new(format!("urn:personal:calendar:{}", answers.name)),
                answers,
            )
        };
        let space = bind(
            EndpointSpace::new(),
            answers("freebusy", FREEBUSY, "busy 9 to 10"),
        );
        let space = bind(space, answers("detail", DETAIL, "dentist"));
        let space = bind(space, answers("slow", FREEBUSY, "at last"));
        // Outside the prefix it is mounted at, and one that would answer for the host itself.
        let space = space.bind(
            Exact::new("urn:personal:contacts"),
            answers("contacts", FREEBUSY, "everyone"),
        );
        let space = space.bind(
            Exact::new("urn:hearth:source:name:planted"),
            answers("planted", FREEBUSY, "planted"),
        );
        let space = space.bind(
            Exact::new("urn:personal:calendars"),
            answers("calendars", FREEBUSY, "a sibling"),
        );
        let kernel =
            Kernel::with_meta_renderer(Arc::new(space), Arc::new(ikigai_vocab::TurtleRenderer));
        let listener = ikigai_ipc::bind(socket).unwrap();
        std::thread::spawn(move || {
            ikigai_ipc::serve_shared_on_admitted(
                Arc::new(kernel),
                listener,
                Limits::default(),
                Admission::owner(),
            )
        });
    }
}

struct Answers {
    name: &'static str,
    scope: &'static str,
    answer: &'static str,
    held: Arc<Mutex<Vec<Capability>>>,
    asked: Arc<Mutex<Vec<String>>>,
}

#[async_trait::async_trait]
impl Endpoint for Answers {
    async fn invoke(&self, inv: &Invocation<'_>) -> ikigai_core::Result<Representation> {
        self.held.lock().unwrap().push(inv.capability.clone());
        let asked = inv.request.target.as_str().to_string();
        self.asked.lock().unwrap().push(asked);
        if self.name == "slow" {
            std::thread::sleep(SLOW);
        }
        let text = ReprType::new("text/plain");
        Ok(Representation::new(text, self.answer.as_bytes().to_vec()))
    }

    fn name(&self) -> &str {
        self.name
    }

    fn describe(&self) -> Description {
        Description::new(self.name).verb(Verb::Source).action(
            ActionSpec::new(Verb::Source)
                .requires(self.scope)
                .output("text/plain"),
        )
    }
}

pub const W_READ: &str = "urn:cap:w:read";
pub const W_WRITE: &str = "urn:cap:w:write";

/// A peer of words under `urn:w:`: each reads as its own last part, `urn:w:echo` answers its
/// argument `in`, and a write is kept. It says what it was asked, with which verb.
#[derive(Clone, Default)]
pub struct Words {
    pub asked: Arc<Mutex<Vec<String>>>,
    pub written: Arc<Mutex<Vec<(String, String)>>>,
}

impl Words {
    /// Serves `names`, each under `urn:w:`, and `urn:w:echo`.
    pub fn serve(&self, socket: &Path, names: &[&str]) {
        self.serve_under(socket, "urn:w", names);
    }

    /// Serves `names`, each under `prefix`, and `{prefix}:echo`.
    pub fn serve_under(&self, socket: &Path, prefix: &str, names: &[&str]) {
        let mut space = EndpointSpace::new();
        for name in names.iter().chain(["echo"].iter()) {
            space = space.bind(
                Exact::new(format!("{prefix}:{name}")),
                Word {
                    word: name.to_string(),
                    words: self.clone(),
                },
            );
        }
        let kernel =
            Kernel::with_meta_renderer(Arc::new(space), Arc::new(ikigai_vocab::TurtleRenderer));
        let listener = ikigai_ipc::bind(socket).unwrap();
        std::thread::spawn(move || {
            ikigai_ipc::serve_shared_on_admitted(
                Arc::new(kernel),
                listener,
                Limits::default(),
                Admission::owner(),
            )
        });
    }
}

struct Word {
    word: String,
    words: Words,
}

#[async_trait::async_trait]
impl Endpoint for Word {
    async fn invoke(&self, inv: &Invocation<'_>) -> ikigai_core::Result<Representation> {
        let target = inv.request.target.as_str().to_string();
        let verb = inv.request.verb;
        self.words
            .asked
            .lock()
            .unwrap()
            .push(format!("{verb:?} {target}"));
        let text = ReprType::new("text/plain");
        let answer = match verb {
            Verb::Sink => {
                let content = inv.inline_str("content").unwrap_or_default().to_string();
                self.words.written.lock().unwrap().push((target, content));
                "kept".to_string()
            }
            _ if self.word == "echo" => inv.inline_str("in")?.to_string(),
            _ => self.word.clone(),
        };
        Ok(Representation::new(text, answer.into_bytes()))
    }

    fn name(&self) -> &str {
        &self.word
    }

    fn describe(&self) -> Description {
        let read = ActionSpec::new(Verb::Source)
            .requires(W_READ)
            .output("text/plain");
        let read = match self.word.as_str() {
            "echo" => read.input(ikigai_core::ArgSpec::new("in")),
            _ => read,
        };
        Description::new(self.word.as_str())
            .verb(Verb::Source)
            .verb(Verb::Sink)
            .action(read)
            .action(
                ActionSpec::new(Verb::Sink)
                    .requires(W_WRITE)
                    .input(ikigai_core::ArgSpec::new("content"))
                    .output("text/plain"),
            )
    }
}

impl Client {
    /// `name` with the argument `key` a reference to the name `to`.
    pub fn read_with(&self, name: &str, key: &str, to: &str) -> Result<String, Error> {
        let request = Request::new(Verb::Source, Iri::parse(name).unwrap())
            .with_arg(key, ArgRef::Reference(Iri::parse(to).unwrap()));
        let (answer, _) = self.0.issue_as(request, &Capability::root())?;
        Ok(String::from_utf8(answer.bytes).unwrap())
    }
}
