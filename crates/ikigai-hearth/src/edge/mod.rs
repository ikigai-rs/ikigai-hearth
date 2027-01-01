//! The edge of a native build: where declarations are read from, the doors, and the connection to
//! a peer. Each needs direct file access or a Unix socket, so it is built only where those are.

pub(crate) mod file;
pub mod host;
pub(crate) mod peer;
pub(crate) mod read;
