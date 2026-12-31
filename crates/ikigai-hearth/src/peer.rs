//! A `peer` source: another ikigai host, over its Unix socket, at one prefix.
//!
//! ikigai-resolve's `MountedRemote` does the mounting and ikigai-ipc the talking. What is here is
//! what a host that starts before its peers, and outlives them, has to add: dial on first use,
//! say within a second that a peer is down, and use it again as soon as it is back.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use ikigai_core::{
    Capability, Error, Iri, Representation, Request, Resolution, Scope, Space, SpaceEntry, Verb,
};
use ikigai_ipc::{HelloMode, IpcResolver};
use ikigai_resolve::{CacheStatus, MountedRemote, Resolver, RunContext};
use jiff::Timestamp;

/// How long a peer has to say hello before it counts as down: with the rest of a read, under the
/// second a caller is promised.
const HELLO: Duration = Duration::from_millis(700);

/// How long a peer that let us in and then said nothing is left alone. One that refuses the
/// connection costs nothing to ask again, so it has no such wait.
const SILENT_FOR: Duration = Duration::from_secs(5);

/// How long a peer has to describe a name: less than the 30 seconds the caller waits for us.
const DESCRIBE: Duration = Duration::from_secs(20);

/// Connections kept open between calls. More are opened when more calls run at once.
const IDLE_MAX: usize = 8;

/// A connection to another host, shared by every caller that may use the source.
///
/// It holds no authority. Each call carries the capability of the caller it is for.
pub(crate) struct Peer {
    /// The source's name, which is what a caller reads when the peer is down. The path of the
    /// socket is in the source's own resource, for those who may read that.
    source: String,
    socket: PathBuf,
    idle: Mutex<Vec<IpcResolver>>,
    seen: Mutex<Seen>,
}

#[derive(Default)]
struct Seen {
    failures: u64,
    silent_until: Option<Instant>,
    answered: Option<Timestamp>,
}

impl Peer {
    pub(crate) fn new(source: &str, socket: PathBuf) -> Peer {
        Peer {
            source: source.to_string(),
            socket,
            idle: Mutex::default(),
            seen: Mutex::default(),
        }
    }

    /// Asks the peer to say hello, now.
    pub(crate) fn probe(&self) -> Result<(), String> {
        match ikigai_ipc::connect_with(&self.socket, Some(HELLO), HelloMode::Verbatim) {
            Ok(_) => {
                self.answered();
                Ok(())
            }
            Err(e) => {
                let silent = matches!(
                    e.kind(),
                    std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                );
                let mut seen = locked(&self.seen);
                seen.failures += 1;
                seen.silent_until = silent.then(|| Instant::now() + SILENT_FOR);
                Err(e.to_string())
            }
        }
    }

    /// When the peer last answered this host, since this host started.
    pub(crate) fn last_answered(&self) -> Option<Timestamp> {
        locked(&self.seen).answered
    }

    fn answered(&self) {
        let mut seen = locked(&self.seen);
        seen.silent_until = None;
        seen.answered = Some(Timestamp::now());
    }

    fn failures(&self) -> u64 {
        locked(&self.seen).failures
    }

    fn down(&self) -> Error {
        Error::Unavailable(format!(
            "the source {} is not answering; it is used again as soon as it does",
            self.source
        ))
    }

    /// An open connection, or a new one.
    fn connection(&self) -> Result<IpcResolver, Error> {
        let silent = locked(&self.seen).silent_until;
        if silent.is_some_and(|until| Instant::now() < until) {
            return Err(self.down());
        }
        if let Some(open) = locked(&self.idle).pop() {
            return Ok(open);
        }
        // The timeout given to a connection is also the longest silence it allows in every later
        // call, so a short hello is asked for on a connection of its own.
        self.probe().map_err(|_| self.down())?;
        ikigai_ipc::connect(&self.socket)
            .map(|open| open.with_describe_timeout(Some(DESCRIBE)))
            .map_err(|_| self.down())
    }

    /// Makes one call, and tells a peer that is gone from a peer that said no.
    fn call<T>(&self, ask: impl FnOnce(&IpcResolver) -> Result<T, Error>) -> Result<T, Error> {
        let open = self.connection()?;
        let answer = ask(&open);
        // These are what a broken connection looks like, and also what a peer may answer.
        if let Err(Error::Unavailable(_) | Error::Endpoint(_) | Error::Timeout(_)) = &answer {
            drop(open);
            return match self.probe() {
                Ok(()) => answer,
                Err(_) => Err(self.down()),
            };
        }
        self.answered();
        let mut idle = locked(&self.idle);
        if idle.len() < IDLE_MAX {
            idle.push(open);
        }
        answer
    }

    /// Refuses to ask a peer anything as its owner, except what a name's contract is: the mount
    /// reads contracts that way, to refuse a caller by them. No door here has an owner, so any
    /// other request that arrives with no limits is a mistake, and it stops here.
    fn never_as_owner(request: &Request, capability: &Capability) -> Result<(), Error> {
        if capability.is_root() && request.verb != Verb::Meta {
            return Err(Error::Denied(
                format!(
                    "`{}` was asked for with no caller's grant, and this host never lends its own",
                    request.target
                )
                .into(),
            ));
        }
        Ok(())
    }
}

impl Resolver for Peer {
    fn issue(&self, request: Request) -> Result<(Representation, CacheStatus), Error> {
        self.issue_as(request, &Capability::root())
    }

    fn issue_as(
        &self,
        request: Request,
        capability: &Capability,
    ) -> Result<(Representation, CacheStatus), Error> {
        self.issue_as_in_run(request, capability, &RunContext::default())
    }

    fn issue_as_in_run(
        &self,
        request: Request,
        capability: &Capability,
        run: &RunContext,
    ) -> Result<(Representation, CacheStatus), Error> {
        Peer::never_as_owner(&request, capability)?;
        self.call(|open| open.issue_as_in_run(request, capability, run))
    }

    fn is_cached(&self, _: &Request, _: &Capability) -> bool {
        false
    }

    fn entries(&self) -> Option<Vec<SpaceEntry>> {
        self.try_entries().ok().flatten()
    }

    fn try_entries(&self) -> Result<Option<Vec<SpaceEntry>>, Error> {
        self.call(IpcResolver::try_entries)
    }

    fn transport(&self) -> String {
        "a Unix socket".to_string()
    }
}

/// The peer's names under one prefix.
pub(crate) struct PeerSpace {
    prefix: String,
    origin: String,
    peer: Arc<Peer>,
    mounted: Mutex<(u64, Arc<MountedRemote>)>,
}

impl PeerSpace {
    pub(crate) fn new(prefix: &str, origin: String, peer: Arc<Peer>) -> PeerSpace {
        let first = PeerSpace::mount(prefix, &origin, &peer);
        PeerSpace {
            prefix: prefix.to_string(),
            origin,
            peer,
            mounted: Mutex::new((0, first)),
        }
    }

    fn mount(prefix: &str, origin: &str, peer: &Arc<Peer>) -> Arc<MountedRemote> {
        let peer: Arc<dyn Resolver> = Arc::clone(peer) as Arc<dyn Resolver>;
        Arc::new(MountedRemote::overriding(peer, prefix, origin))
    }

    /// The mount, made new after the peer was down. A mount remembers for 30 seconds that its
    /// peer did not describe itself, which would leave a peer that is back unlisted that long.
    fn mounted(&self) -> Arc<MountedRemote> {
        let failures = self.peer.failures();
        let mut mounted = locked(&self.mounted);
        if mounted.0 != failures {
            *mounted = (
                failures,
                PeerSpace::mount(&self.prefix, &self.origin, &self.peer),
            );
        }
        Arc::clone(&mounted.1)
    }

    /// Whether `name` is the prefix or below it. A mount compares only the spelling, so
    /// `urn:notes` would take `urn:notesbook` too.
    fn holds(&self, name: &str) -> bool {
        name.strip_prefix(&self.prefix)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
    }
}

impl Space for PeerSpace {
    fn resolve(&self, request: &Request, scope: &Scope) -> Resolution {
        match self.holds(request.target.as_str()) {
            true => self.mounted().resolve(request, scope),
            false => Resolution::Miss,
        }
    }

    fn entries(&self) -> Option<Vec<SpaceEntry>> {
        let mut entries = self.mounted().entries()?;
        entries.retain(|entry| self.holds(&entry.pattern));
        Some(entries)
    }

    fn id(&self) -> Option<Iri> {
        None
    }
}

/// A lock no panic elsewhere takes away: what each one holds is whole at every step.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
