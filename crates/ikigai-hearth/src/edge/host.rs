//! The host: one kernel and one socket for each caller.
//!
//! A caller's kernel holds the sources its declaration lists and nothing else. So a name outside
//! them is not refused, it is not there: no check can be forgotten, and no listing can show it.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use ikigai_core::{
    is_deny_scope, Capability, EndpointSpace, Fallback, Iri, Kernel, Level, Space, Swappable,
};
use ikigai_ipc::{Admission, Limits};

use super::file;
use super::peer::{Peer, PeerSpace};
use super::read::{check_private, read, Homes};
use crate::declare::{Caller, Context, Declared, Kind, Source};
use crate::rules::context::Contexts;
use crate::rules::resource::{self, Health, Probe};
use crate::rules::text::plain;
use crate::{caller_iri, source_iri, OWN_PREFIX};

/// The name of the space that holds a caller's names, in that caller's own kernel.
const SWAPPED: &str = "hearth";

/// Every caller's kernel, over the same sources.
///
/// Each kernel's names are held in ikigai-core's [`Swappable`], so that declarations read again
/// reach every connection, the ones already open too, and no answer the kernel kept from the old
/// names outlives the swap. The kernels, their grants and their doors stay.
pub struct Host(Arc<Live>);

struct Live {
    /// Each caller as its door was opened, its kernel, and the space that holds its names.
    callers: BTreeMap<String, (Caller, Arc<Kernel>, Arc<Swappable>)>,
    /// What is answered now, and the peers it reaches.
    now: Mutex<Now>,
    /// What the polls read and said.
    watch: Mutex<Watch>,
    health: Health,
}

struct Now {
    declared: Declared,
    peers: BTreeMap<String, Arc<Peer>>,
}

#[derive(Default)]
struct Watch {
    /// What the last poll read, which the next must agree with before it is acted on.
    seen: Option<Result<Declared, Vec<String>>>,
    /// The problems last said, while the declarations are wrong.
    told: Option<Vec<String>>,
}

/// How a caller's grant on disk stands to the grant its door was opened with.
enum Grant {
    /// The same scopes, in any order.
    Same,
    /// Every scope it was opened with, and more, none of them an exclusion.
    Grew,
    /// A scope was taken away, or an exclusion was added.
    Cut,
}

fn compared(opened: &[String], now: &[String]) -> Grant {
    let opened: BTreeSet<&str> = opened.iter().map(String::as_str).collect();
    let now: BTreeSet<&str> = now.iter().map(String::as_str).collect();
    if opened == now {
        return Grant::Same;
    }
    let added = || now.difference(&opened);
    match opened.is_subset(&now) && !added().any(|scope| is_deny_scope(scope)) {
        true => Grant::Grew,
        false => Grant::Cut,
    }
}

impl Host {
    /// A kernel for each caller, over the sources it lists.
    ///
    /// # Errors
    ///
    /// The sentence that says which caller could not be given its kernel, and why.
    pub fn new(declared: &Declared) -> Result<Host, String> {
        let health = Health::default();
        let peers = peers(declared, &BTreeMap::new());
        let mut callers = BTreeMap::new();
        for (name, caller) in &declared.callers {
            let swap = Swappable::new(SWAPPED);
            let root = names(name, caller, declared, &peers, &health, &swap)?;
            let swap = Arc::new(swap.with_initial(root));
            let kernel = Kernel::with_meta_renderer(
                Arc::clone(&swap) as Arc<dyn Space>,
                Arc::new(ikigai_vocab::TurtleRenderer),
            )
            .try_with_sealed([format!("{OWN_PREFIX}:")])
            .map_err(|e| format!("hearth/caller/{name}.toml: {}.", plain(&e.to_string())))?;
            callers.insert(name.clone(), (caller.clone(), Arc::new(kernel), swap));
        }
        let now = Mutex::new(Now {
            declared: declared.clone(),
            peers,
        });
        Ok(Host(Arc::new(Live {
            callers,
            now,
            watch: Mutex::default(),
            health,
        })))
    }

    /// One caller's kernel.
    pub fn kernel(&self, caller: &str) -> Option<&Arc<Kernel>> {
        self.0.callers.get(caller).map(|(_, kernel, _)| kernel)
    }

    /// Answers with `declared` from now on, on every open connection too, and says what it could
    /// not change without a restart. Nothing changes when the same declarations are read again.
    ///
    /// A caller's grant is fixed when its socket is bound. A caller whose grant only grew is
    /// answered under the grant it was opened with, from the new sources and contexts; a caller
    /// that lost a scope or gained an exclusion, or that was taken away, is answered nothing until
    /// the host is restarted; a caller that was added gets its door at the restart.
    ///
    /// # Errors
    ///
    /// The sentence that says which caller could not be given its names, and why. Nothing has
    /// changed then: the last good declarations are answered, and the status still says since
    /// when the files are wrong.
    pub fn reload(&self, declared: &Declared) -> Result<Vec<String>, String> {
        let live = &self.0;
        let mut now = locked(&live.now);
        if now.declared == *declared {
            live.health.right();
            return Ok(Vec::new());
        }
        let peers = peers(declared, &now.peers);
        let mut roots = Vec::new();
        let mut notes = Vec::new();
        for (name, (opened, kernel, swap)) in &live.callers {
            let build = |caller: &Caller| names(name, caller, declared, &peers, &live.health, swap);
            let root: Arc<dyn Space> = match declared.callers.get(name) {
                Some(caller) => match compared(&opened.grant, &caller.grant) {
                    Grant::Same => build(caller)?,
                    Grant::Grew => {
                        notes.push(format!(
                            "hearth/caller/{name}.toml: its grant grew; the new scopes count \
                             after ikigai-hearth is restarted."
                        ));
                        let mut kept = caller.clone();
                        kept.grant.clone_from(&opened.grant);
                        build(&kept)?
                    }
                    Grant::Cut => {
                        notes.push(format!(
                            "hearth/caller/{name}.toml: its grant lost a scope or gained an \
                             exclusion; it is answered nothing until ikigai-hearth is restarted."
                        ));
                        Arc::new(EndpointSpace::new())
                    }
                },
                None => {
                    notes.push(format!(
                        "hearth/caller/{name}.toml: it was taken away; it is answered nothing \
                         until ikigai-hearth is restarted, which removes its door."
                    ));
                    Arc::new(EndpointSpace::new())
                }
            };
            roots.push((kernel, swap, root));
        }
        for name in declared.callers.keys() {
            if !live.callers.contains_key(name) {
                notes.push(format!(
                    "hearth/caller/{name}.toml: it gets its door when ikigai-hearth is restarted."
                ));
            }
        }
        // All or none: a caller is never answered from new declarations beside an old one. Each
        // swap drops every answer its kernel kept from the old names.
        for (kernel, swap, root) in roots {
            swap.swap(kernel, root);
        }
        now.declared = declared.clone();
        now.peers = peers;
        // Only now: a failure to build keeps the time the files were first found wrong.
        live.health.right();
        Ok(notes)
    }

    /// The declarations on disk are wrong: the last good ones are still answered, and every
    /// source's status says so from `since`, an XSD date and time, until they are right again.
    pub fn keep(&self, since: String) {
        self.0.health.wrong(since);
    }

    /// One poll: `read` is what the declarations on disk are now, and `at` the time, an XSD date
    /// and time. Returns what to say: each problem when the files are wrong, and each thing that
    /// waits for a restart.
    ///
    /// A read is acted on only when the poll before it read the same. An editor may empty a file,
    /// write it and rename it, and a read in that moment can find a file cut short, or gone.
    pub fn poll(&self, read: Result<Declared, Vec<String>>, at: &str) -> Vec<String> {
        let mut watch = locked(&self.0.watch);
        if watch.seen.as_ref() != Some(&read) {
            watch.seen = Some(read);
            return Vec::new();
        }
        let mut said = Vec::new();
        let wrong = match read {
            Ok(declared) => match self.reload(&declared) {
                Ok(notes) => {
                    said.extend(notes);
                    if watch.told.take().is_some() {
                        said.push("The declarations are right again, and answered.".to_string());
                    }
                    return said;
                }
                Err(problem) => vec![problem],
            },
            Err(problems) => problems,
        };
        self.keep(at.to_string());
        if watch.told.as_ref() != Some(&wrong) {
            let n = wrong.len();
            said.push(format!(
                "The declarations have {n} problem{} to fix; the last good ones are answered \
                 until then. ikigai-hearth check says the same.",
                if n == 1 { "" } else { "s" }
            ));
            said.extend(wrong.iter().cloned());
            watch.told = Some(wrong);
        }
        said
    }

    /// Reads the declarations again every `every`, for as long as the host runs, and tells `say`
    /// what [`poll`](Self::poll) says. A poll, because a config home has no change feed yet. What
    /// it reads it only reads.
    pub fn watch(&self, homes: Homes, every: Duration, say: fn(&str)) {
        let host = Host(Arc::clone(&self.0));
        std::thread::spawn(move || loop {
            std::thread::sleep(every);
            let at = format!("{:.0}", jiff::Timestamp::now());
            for said in host.poll(read(&homes), &at) {
                say(&said);
            }
        });
    }

    /// Binds every caller's socket, all or none.
    ///
    /// # Errors
    ///
    /// The sentence that says which socket could not be bound, and why.
    pub fn open(&self, homes: &Homes) -> Result<Doors, String> {
        use std::os::unix::fs::DirBuilderExt;
        let doors = homes.doors();
        let shown = doors.to_string_lossy().into_owned();
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&doors)
            .map_err(|e| format!("{}: it cannot be made ({e}).", plain(&shown)))?;
        check_private(&doors)?;
        let mut open = Vec::new();
        for (name, (caller, kernel, _)) in &self.0.callers {
            let socket = homes.door(name);
            let shown = socket.to_string_lossy().into_owned();
            let failed = |e: io::Error| match e.kind() {
                io::ErrorKind::AddrInUse => format!(
                    "{}: another ikigai-hearth is answering here; stop it first.",
                    plain(&shown)
                ),
                _ => format!("{}: it cannot be bound ({e}).", plain(&shown)),
            };
            let listener = ikigai_ipc::bind(&socket).map_err(failed)?;
            let grant = Capability::scoped(caller.grant.clone());
            // Never `Admission::owner`: what a caller holds is what its declaration says.
            let admission = Admission::bounded(grant, Some(caller_iri(name)))
                .map_err(|e| format!("hearth/caller/{name}.toml: {e}."))?;
            open.push(Door {
                caller: name.clone(),
                source: caller.source.clone(),
                socket,
                listener,
                kernel: Arc::clone(kernel),
                admission,
            });
        }
        Ok(Doors(open))
    }
}

fn locked<T>(held: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    held.lock().unwrap_or_else(|held| held.into_inner())
}

/// A peer for each `peer` source. One whose socket did not change is the one already there, so
/// what it knows about when the peer last answered is kept.
fn peers(declared: &Declared, had: &BTreeMap<String, Arc<Peer>>) -> BTreeMap<String, Arc<Peer>> {
    declared
        .sources
        .iter()
        .filter_map(|(name, source)| match &source.kind {
            Kind::Peer { socket } => {
                let kept = had
                    .get(name)
                    .filter(|peer| peer.socket() == socket.as_path());
                let peer =
                    kept.map_or_else(|| Arc::new(Peer::new(name, socket.clone())), Arc::clone);
                Some((name.clone(), peer))
            }
            Kind::File { .. } => None,
        })
        .collect()
}

/// The sources one caller lists, and what this host says about them.
fn names(
    name: &str,
    caller: &Caller,
    declared: &Declared,
    peers: &BTreeMap<String, Arc<Peer>>,
    health: &Health,
    swap: &Swappable,
) -> Result<Arc<dyn Space>, String> {
    let failed = |e: String| format!("hearth/caller/{name}.toml: {}.", plain(&e));
    names_of(name, caller, declared, peers, health, swap).map_err(failed)
}

fn names_of(
    caller_name: &str,
    caller: &Caller,
    declared: &Declared,
    peers: &BTreeMap<String, Arc<Peer>>,
    health: &Health,
    swap: &Swappable,
) -> Result<Arc<dyn Space>, String> {
    let sources: &BTreeMap<String, Source> = &declared.sources;
    let contexts: Arc<dyn Space> = Arc::new(Contexts::new(caller, &declared.contexts)?);
    let mut own = resource::bind_caller(EndpointSpace::new(), caller_name, caller);
    for name in &caller.context {
        let context: Option<&Context> = declared.contexts.get(name);
        if let Some(context) = context {
            own = resource::bind_context(own, name, context);
        }
    }
    let mut spaces: Vec<Arc<dyn Space>> = Vec::new();
    for name in &caller.source {
        let source = sources
            .get(name)
            .ok_or_else(|| format!("nobody declared the source {name}"))?;
        let peer = peers.get(name);
        let probe: Option<Arc<dyn Probe>> = match (&source.kind, peer) {
            (Kind::File { directory }, _) => Some(Arc::new(file::Probed(directory.clone()))),
            (Kind::Peer { .. }, Some(peer)) => Some(Arc::clone(peer) as Arc<dyn Probe>),
            (Kind::Peer { .. }, None) => None,
        };
        own = resource::bind_source(own, name, source, probe, health.clone());
        let answers: Arc<dyn Space> = match (&source.kind, peer) {
            (Kind::File { directory }, _) => {
                Arc::new(file::space(&source.prefix, directory.clone()))
            }
            (Kind::Peer { .. }, Some(peer)) => Arc::new(PeerSpace::new(
                &source.prefix,
                source_iri(name),
                Arc::clone(peer),
            )),
            (Kind::Peer { .. }, None) => return Err(format!("the peer {name} is not mounted")),
        };
        // A level of its own, so that a source is never the one that answers a sealed name. The
        // contexts stand in front of the source inside it too: a name the source's endpoint
        // reads, such as an argument, is resolved from inside the level and would miss them.
        let inside: Arc<dyn Space> = Arc::new(Fallback::new(vec![Arc::clone(&contexts), answers]));
        let level = Iri::parse(source_iri(name)).map_err(|e| e.to_string())?;
        // Framed, so that what the level answers is dropped at the next swap as well.
        spaces.push(Arc::new(Level::new(level, swap.frame(inside))));
    }
    // A name a context changes is sent on before any source is asked for it.
    spaces.insert(0, contexts);
    spaces.insert(0, Arc::new(own));
    Ok(Arc::new(Fallback::new(spaces)))
}

/// Every caller's socket, bound and not yet answering.
pub struct Doors(Vec<Door>);

/// One caller's socket.
pub struct Door {
    /// The caller it is for.
    pub caller: String,
    /// The sources that caller can reach.
    pub source: Vec<String>,
    /// Where it is.
    pub socket: PathBuf,
    listener: UnixListener,
    kernel: Arc<Kernel>,
    admission: Admission,
}

impl Doors {
    /// The doors, by caller.
    pub fn iter(&self) -> impl Iterator<Item = &Door> {
        self.0.iter()
    }

    /// Answers every caller until a door fails, and says which one did.
    pub fn serve(self) -> String {
        let (tell, stopped) = mpsc::channel();
        for door in self.0 {
            let tell = tell.clone();
            std::thread::spawn(move || {
                let ended = ikigai_ipc::serve_shared_on_admitted(
                    door.kernel,
                    door.listener,
                    Limits::default(),
                    door.admission,
                );
                let why = match ended {
                    Ok(()) => "it closed".to_string(),
                    Err(e) => e.to_string(),
                };
                let _ = tell.send(format!(
                    "The door of the caller {} stopped: {why}.",
                    door.caller
                ));
            });
        }
        drop(tell);
        stopped
            .recv()
            .unwrap_or_else(|_| "Every door stopped.".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::executor::block_on;
    use ikigai_core::{Exact, FnEndpoint, ReprType, Representation, Request, Verb};

    const READ_ALL: &str = "urn:cap:fs:read:.";
    const NOTE: &str = "urn:kept:note";

    fn declared(sources: &[(&str, &std::path::Path)]) -> Declared {
        let mut declared = Declared::default();
        for (name, directory) in sources {
            let source = Source {
                prefix: "urn:kept".to_string(),
                kind: Kind::File {
                    directory: directory.to_path_buf(),
                },
            };
            declared.sources.insert(name.to_string(), source);
        }
        let caller = Caller {
            grant: vec![READ_ALL.to_string()],
            source: sources.iter().map(|(name, _)| name.to_string()).collect(),
            context: Vec::new(),
        };
        declared.callers.insert("agent".to_string(), caller);
        declared
    }

    /// No source declared today lets its answers be kept: a peer's never are, and a file's are
    /// not. This one does, mounted the way a declared source is, in a level framed by the swap.
    fn with_a_kept_source(host: &Host) {
        let (_, kernel, swap) = &host.0.callers["agent"];
        let kept: Arc<dyn Space> = Arc::new(EndpointSpace::new().bind(
            Exact::new(NOTE),
            FnEndpoint::new("note", |_| {
                let bytes = b"kept".to_vec();
                Ok(Representation::new(ReprType::new("text/plain"), bytes).cacheable())
            }),
        ));
        let level = Iri::parse(source_iri("kept")).unwrap();
        let framed: Arc<dyn Space> = Arc::new(Level::new(level, swap.frame(kept)));
        let before = swap.swap(kernel, Arc::new(EndpointSpace::new()));
        swap.swap(kernel, Arc::new(Fallback::new(vec![framed, before])));
    }

    #[test]
    fn an_answer_kept_from_the_old_names_is_not_answered_after_a_reload() {
        let files = tempfile::tempdir().unwrap();
        std::fs::write(files.path().join("note"), "from the file").unwrap();
        let host = Host::new(&declared(&[])).unwrap();
        with_a_kept_source(&host);
        let kernel = host.kernel("agent").unwrap();
        let capability = Capability::scoped([READ_ALL]);
        let request = || Request::new(Verb::Source, Iri::parse(NOTE).unwrap());
        let read = || {
            let answer = block_on(kernel.issue(request(), &capability)).unwrap();
            String::from_utf8(answer.bytes).unwrap()
        };
        assert_eq!(read(), "kept");
        assert!(kernel.is_cached(&request(), &capability));

        // The declaration changes: the file source now answers the name.
        let notes = host.reload(&declared(&[("kept", files.path())])).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        assert!(!kernel.is_cached(&request(), &capability));
        assert_eq!(read(), "from the file");
    }
}
