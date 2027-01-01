//! The host: one kernel and one socket for each caller.
//!
//! A caller's kernel holds the sources its declaration lists and nothing else. So a name outside
//! them is not refused, it is not there: no check can be forgotten, and no listing can show it.

use std::collections::BTreeMap;
use std::io;
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex, RwLock};
use std::time::Duration;

use ikigai_core::{
    Capability, EndpointSpace, Fallback, Iri, Kernel, Level, Request, Resolution, Scope, Space,
    SpaceEntry,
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

/// Every caller's kernel, over the same sources.
///
/// Each kernel's names are held behind a swap, so that declarations read again reach every
/// connection, the ones already open too. The kernels, their grants and their doors stay.
pub struct Host(Arc<Live>);

struct Live {
    /// Each caller as its door was opened, and its kernel.
    callers: BTreeMap<String, (Caller, Arc<Kernel>, Arc<Swap>)>,
    /// What is answered now, and the peers it reaches.
    now: Mutex<Now>,
    health: Health,
}

struct Now {
    declared: Declared,
    peers: BTreeMap<String, Arc<Peer>>,
}

impl Host {
    /// Puts together what was declared. Nothing is dialed and nothing is bound.
    ///
    /// # Errors
    ///
    /// The sentence that says which caller could not be given its kernel, and why.
    pub fn new(declared: &Declared) -> Result<Host, String> {
        let health = Health::default();
        let peers = peers(declared, &BTreeMap::new());
        let mut callers = BTreeMap::new();
        for (name, caller) in &declared.callers {
            let root = names(name, caller, declared, &peers, &health)?;
            let swap = Arc::new(Swap(RwLock::new(root)));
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
    /// A caller's grant is fixed when its socket is bound. A caller whose grant
    /// changed, or that was taken away, is answered nothing until the host is restarted; a caller
    /// that was added gets its door at the restart.
    ///
    /// # Errors
    ///
    /// The sentence that says which caller could not be given its names, and why. Nothing has
    /// changed then: the last good declarations are answered.
    pub fn reload(&self, declared: &Declared) -> Result<Vec<String>, String> {
        let live = &self.0;
        let mut now = locked(&live.now);
        live.health.right();
        if now.declared == *declared {
            return Ok(Vec::new());
        }
        let peers = peers(declared, &now.peers);
        let mut roots = Vec::new();
        let mut notes = Vec::new();
        for (name, (opened, _, swap)) in &live.callers {
            let root: Arc<dyn Space> = match declared.callers.get(name) {
                Some(caller) if caller.grant == opened.grant => {
                    names(name, caller, declared, &peers, &live.health)?
                }
                Some(_) => {
                    notes.push(format!(
                        "hearth/caller/{name}.toml: its grant changed; it is answered \
                         nothing until ikigai-hearth is restarted."
                    ));
                    Arc::new(EndpointSpace::new())
                }
                None => {
                    notes.push(format!(
                        "hearth/caller/{name}.toml: it was taken away; it is answered nothing \
                         until ikigai-hearth is restarted, which removes its door."
                    ));
                    Arc::new(EndpointSpace::new())
                }
            };
            roots.push((swap, root));
        }
        for name in declared.callers.keys() {
            if !live.callers.contains_key(name) {
                notes.push(format!(
                    "hearth/caller/{name}.toml: it gets its door when ikigai-hearth is restarted."
                ));
            }
        }
        // All or none: a caller is never answered from new declarations beside an old one.
        for (swap, root) in roots {
            *swap.0.write().unwrap_or_else(|held| held.into_inner()) = root;
        }
        now.declared = declared.clone();
        now.peers = peers;
        Ok(notes)
    }

    /// The declarations on disk are wrong: the last good ones are still answered, and every
    /// source's status says so from `since`, an XSD date and time, until they are right again.
    pub fn keep(&self, since: String) {
        self.0.health.wrong(since);
    }

    /// Reads the declarations again every `every`, for as long as the host runs, and tells `say`
    /// what changed: each problem when the files are wrong, and each thing that waits for a
    /// restart. A poll, because a config home has no change feed yet. What it reads it only reads.
    pub fn watch(&self, homes: Homes, every: Duration, say: fn(&str)) {
        let host = Host(Arc::clone(&self.0));
        std::thread::spawn(move || {
            let mut told: Option<Vec<String>> = None;
            loop {
                std::thread::sleep(every);
                let wrong = match read(&homes) {
                    Ok(declared) => match host.reload(&declared) {
                        Ok(notes) => {
                            for note in &notes {
                                say(note);
                            }
                            if told.take().is_some() {
                                say("The declarations are right again, and answered.");
                            }
                            continue;
                        }
                        Err(problem) => vec![problem],
                    },
                    Err(problems) => problems,
                };
                host.keep(format!("{:.0}", jiff::Timestamp::now()));
                if told.as_ref() != Some(&wrong) {
                    let n = wrong.len();
                    say(&format!(
                        "The declarations have {n} problem{} to fix; the last good ones are \
                         answered until then. ikigai-hearth check says the same.",
                        if n == 1 { "" } else { "s" }
                    ));
                    for problem in &wrong {
                        say(problem);
                    }
                    told = Some(wrong);
                }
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

/// A caller's names, which declarations read again replace whole.
struct Swap(RwLock<Arc<dyn Space>>);

impl Swap {
    fn now(&self) -> Arc<dyn Space> {
        Arc::clone(&self.0.read().unwrap_or_else(|held| held.into_inner()))
    }
}

impl Space for Swap {
    fn resolve(&self, request: &Request, scope: &Scope) -> Resolution {
        self.now().resolve(request, scope)
    }

    fn entries(&self) -> Option<Vec<SpaceEntry>> {
        self.now().entries()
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
) -> Result<Arc<dyn Space>, String> {
    let failed = |e: String| format!("hearth/caller/{name}.toml: {}.", plain(&e));
    names_of(name, caller, declared, peers, health).map_err(failed)
}

fn names_of(
    caller_name: &str,
    caller: &Caller,
    declared: &Declared,
    peers: &BTreeMap<String, Arc<Peer>>,
    health: &Health,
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
        spaces.push(Arc::new(Level::new(level, inside)));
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
