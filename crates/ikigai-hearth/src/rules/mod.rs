//! The rules every build shares: declarations, callers, grants, contexts, routes and what this
//! host says about them. Nothing here opens a file or a socket, or starts a thread: the edge
//! hands it what it needs, so the rules compile for `wasm32-unknown-unknown` and `wasm32-wasip2`.

pub(crate) mod context;
pub mod declare;
pub(crate) mod resource;
pub(crate) mod text;

/// What a host was built to run in, which says what it lacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    /// macOS or Linux: every door and every source.
    Native,
    /// A WASI runtime. WASI is WebAssembly too, so it is told apart by its system, not its family.
    Wasi,
    /// A page, or its worker.
    Browser,
}

impl Build {
    /// This build.
    pub const THIS: Build = if cfg!(target_os = "wasi") {
        Build::Wasi
    } else if cfg!(all(target_family = "wasm", target_os = "unknown")) {
        Build::Browser
    } else {
        Build::Native
    };

    /// The word a sentence names it by.
    pub fn word(self) -> &'static str {
        match self {
            Build::Native => "native",
            Build::Wasi => "wasi",
            Build::Browser => "browser",
        }
    }

    /// Whether it can serve a source of this kind. A `file` and a `peer` source need direct file
    /// access and a Unix socket, which only a native build has so far.
    pub fn has_source(self, kind: &str) -> bool {
        matches!(kind, "file" | "peer") && self == Build::Native
    }

    /// Whether it can open a door of this kind. The socket door is a Unix socket.
    pub fn has_door(self, door: &str) -> bool {
        door == "socket" && self == Build::Native
    }
}

#[cfg(test)]
mod tests {
    use super::Build;

    #[test]
    fn this_build_is_named_by_its_system() {
        let expected = if cfg!(target_os = "wasi") {
            "wasi"
        } else if cfg!(target_family = "wasm") {
            "browser"
        } else {
            "native"
        };
        assert_eq!(Build::THIS.word(), expected);
    }

    #[test]
    fn only_a_native_build_has_the_sources_and_the_socket_door() {
        for kind in ["file", "peer"] {
            assert!(Build::Native.has_source(kind));
            assert!(!Build::Wasi.has_source(kind));
            assert!(!Build::Browser.has_source(kind));
        }
        assert!(Build::Native.has_door("socket"));
        assert!(!Build::Wasi.has_door("socket"));
        assert!(!Build::Browser.has_door("socket"));
    }
}
