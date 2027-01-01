//! A personal ikigai host: one place that finds, routes to and caches a person's files,
//! repositories, machines, databases and APIs, for people, agents and other ikigai hosts.
//!
//! What is built so far: declarations read from the config home, `file` and `peer` sources,
//! contexts, and one local socket per caller. The README has the keys; `docs/design/hearth.md` is the design.
//!
//! The host is a composition. ikigai-fs reads the files, ikigai-resolve and ikigai-ipc reach the
//! peers, and ikigai-ipc serves the callers. What is written here is the part no module can hold:
//!
//! - [`declare`] reads the files a person writes and says what is wrong with them.
//! - `host` gives each caller a kernel holding only its own sources, behind its own socket, and
//!   reads the declarations again while it runs.
//! - A caller's contexts send a name it asks for to another, under its own grant.
//! - The five names under `urn:hearth:` that describe *this* host's declarations and routes.
#![forbid(unsafe_code)]

// The line the design draws: one set of rules in every build, and the edge that differs.
#[cfg(unix)]
mod edge;
// What only the native edge uses so far is unused in a WebAssembly build, until its edge lands.
#[cfg_attr(not(unix), allow(dead_code))]
mod rules;

pub use rules::Build;

#[cfg(unix)]
pub use edge::host;

/// The declarations: one TOML file for each source, each context and each caller, under `hearth/`
/// in the config home. The rules are in every build; reading them from files is at the edge.
pub mod declare {
    pub use crate::rules::declare::*;

    #[cfg(unix)]
    pub use crate::edge::read::{check_private, read, Homes};
}

/// The names this host answers itself. Sealed: no source and no peer can answer under it.
pub const OWN_PREFIX: &str = "urn:hearth";

/// The name of a source, as a resource.
///
/// ```
/// assert_eq!(ikigai_hearth::source_iri("notes"), "urn:hearth:source:name:notes");
/// ```
pub fn source_iri(name: &str) -> String {
    format!("{OWN_PREFIX}:source:name:{name}")
}

/// The name of a caller, as a resource and as the principal its door mints.
///
/// ```
/// assert_eq!(ikigai_hearth::caller_iri("planner"), "urn:hearth:caller:name:planner");
/// ```
pub fn caller_iri(name: &str) -> String {
    format!("{OWN_PREFIX}:caller:name:{name}")
}

/// The name of a context, as a resource.
///
/// ```
/// assert_eq!(ikigai_hearth::context_iri("jaws"), "urn:hearth:context:name:jaws");
/// ```
pub fn context_iri(name: &str) -> String {
    format!("{OWN_PREFIX}:context:name:{name}")
}

/// The name of the route for a prefix.
///
/// ```
/// assert_eq!(ikigai_hearth::route_iri("urn:notes"), "urn:hearth:route:prefix:urn:notes");
/// ```
pub fn route_iri(prefix: &str) -> String {
    format!("{OWN_PREFIX}:route:prefix:{prefix}")
}

/// The name of a source's status.
///
/// ```
/// assert_eq!(ikigai_hearth::status_iri("notes"), "urn:hearth:status:source:notes");
/// ```
pub fn status_iri(source: &str) -> String {
    format!("{OWN_PREFIX}:status:source:{source}")
}
