//! The host: one kernel and one socket for each caller.
//!
//! A caller's kernel holds the sources its declaration lists and nothing else. So a name outside
//! them is not refused, it is not there: no check can be forgotten, and no listing can show it.

use std::collections::BTreeMap;
use std::io;
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::sync::{mpsc, Arc};

use ikigai_core::{Capability, EndpointSpace, Fallback, Iri, Kernel, Level, Space};
use ikigai_ipc::{Admission, Limits};

use super::file;
use super::peer::{Peer, PeerSpace};
use super::read::{check_private, Homes};
use crate::declare::{Caller, Context, Declared, Kind, Source};
use crate::rules::context::Contexts;
use crate::rules::resource::{self, Probe};
use crate::rules::text::plain;
use crate::{caller_iri, source_iri, OWN_PREFIX};

/// Every caller's kernel, over the same sources.
pub struct Host {
    callers: BTreeMap<String, (Caller, Arc<Kernel>)>,
}

impl Host {
    /// Puts together what was declared. Nothing is dialed and nothing is bound.
    ///
    /// # Errors
    ///
    /// The sentence that says which caller could not be given its kernel, and why.
    pub fn new(declared: &Declared) -> Result<Host, String> {
        let peers: BTreeMap<&str, Arc<Peer>> = declared
            .sources
            .iter()
            .filter_map(|(name, source)| match &source.kind {
                Kind::Peer { socket } => {
                    Some((name.as_str(), Arc::new(Peer::new(name, socket.clone()))))
                }
                Kind::File { .. } => None,
            })
            .collect();
        let mut callers = BTreeMap::new();
        for (name, caller) in &declared.callers {
            let kernel = kernel(name, caller, declared, &peers)
                .map_err(|e| format!("hearth/caller/{name}.toml: {}.", plain(&e)))?;
            callers.insert(name.clone(), (caller.clone(), Arc::new(kernel)));
        }
        Ok(Host { callers })
    }

    /// One caller's kernel.
    pub fn kernel(&self, caller: &str) -> Option<&Arc<Kernel>> {
        self.callers.get(caller).map(|(_, kernel)| kernel)
    }

    /// Binds every caller's socket, all or none.
    ///
    /// # Errors
    ///
    /// The sentence that says which socket could not be bound, and why.
    pub fn open(self, homes: &Homes) -> Result<Doors, String> {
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
        for (name, (caller, kernel)) in self.callers {
            let socket = homes.door(&name);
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
            let admission = Admission::bounded(grant, Some(caller_iri(&name)))
                .map_err(|e| format!("hearth/caller/{name}.toml: {e}."))?;
            open.push(Door {
                caller: name,
                source: caller.source,
                socket,
                listener,
                kernel,
                admission,
            });
        }
        Ok(Doors(open))
    }
}

/// The sources one caller lists, and what this host says about them.
fn kernel(
    name: &str,
    caller: &Caller,
    declared: &Declared,
    peers: &BTreeMap<&str, Arc<Peer>>,
) -> Result<Kernel, String> {
    let sources: &BTreeMap<String, Source> = &declared.sources;
    let contexts: Arc<dyn Space> = Arc::new(Contexts::new(caller, &declared.contexts)?);
    let mut own = resource::bind_caller(EndpointSpace::new(), name, caller);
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
        let peer = peers.get(name.as_str());
        let probe: Option<Arc<dyn Probe>> = match (&source.kind, peer) {
            (Kind::File { directory }, _) => Some(Arc::new(file::Probed(directory.clone()))),
            (Kind::Peer { .. }, Some(peer)) => Some(Arc::clone(peer) as Arc<dyn Probe>),
            (Kind::Peer { .. }, None) => None,
        };
        own = resource::bind_source(own, name, source, probe);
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
    let root: Arc<dyn Space> = Arc::new(Fallback::new(spaces));
    Kernel::with_meta_renderer(root, Arc::new(ikigai_vocab::TurtleRenderer))
        .try_with_sealed([format!("{OWN_PREFIX}:")])
        .map_err(|e| e.to_string())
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
