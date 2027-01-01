//! A `file` source: ikigai-fs over one directory, under the source's own prefix, read-only.
//!
//! ikigai-fs does the reading and every refusal of a path. Three things are this host's:
//! the prefix (ikigai-fs answers at `urn:file:`), leaving out the verbs that write, and naming
//! what a directory lists by the prefix it was asked under.

use async_trait::async_trait;
use ikigai_core::{
    Bindings, Body, Description, Endpoint, EndpointSpace, Error, Grammar, Invocation, Iri,
    Representation, Result, Verb,
};
use ikigai_fs::FileEndpoint;
use std::path::PathBuf;

/// What ikigai-fs begins each name of a `text/uri-list` with, whatever it was mounted under.
const THEIR_PREFIX: &str = "urn:file:";
const URI_LIST: &str = "text/uri-list";

/// The files under `directory`, as `{prefix}:{path}`. `{prefix}:` is the directory itself.
pub(crate) fn space(prefix: &str, directory: PathBuf) -> EndpointSpace {
    let names = Names {
        prefix: format!("{prefix}:"),
    };
    let files = ReadOnly {
        prefix: names.prefix.clone(),
        files: FileEndpoint::new(directory),
    };
    EndpointSpace::new().bind(names, files)
}

struct Names {
    prefix: String,
}

impl Grammar for Names {
    fn match_iri(&self, iri: &Iri) -> Option<Bindings> {
        let path = iri.as_str().strip_prefix(&self.prefix)?;
        let mut bindings = Bindings::new();
        bindings.insert("path", path);
        Some(bindings)
    }

    fn pattern(&self) -> String {
        format!("{}{{path}}", self.prefix)
    }
}

struct ReadOnly {
    prefix: String,
    files: FileEndpoint,
}

impl ReadOnly {
    fn reads(inv: &Invocation<'_>) -> Result<()> {
        match inv.request.verb {
            Verb::Source | Verb::Exists | Verb::Meta => Ok(()),
            _ => Err(Error::Denied(
                format!(
                    "`{}` is in a read-only source: this host reads those files and never \
                     changes them",
                    inv.request.target
                )
                .into(),
            )),
        }
    }

    fn asks_names(inv: &Invocation<'_>) -> bool {
        inv.inline_str("as")
            .is_ok_and(|asked| asked.trim().eq_ignore_ascii_case(URI_LIST))
    }
}

#[async_trait]
impl Endpoint for ReadOnly {
    async fn invoke(&self, inv: &Invocation<'_>) -> Result<Representation> {
        ReadOnly::reads(inv)?;
        let mut answer = self.files.invoke(inv).await?;
        if ReadOnly::asks_names(inv) {
            let theirs = String::from_utf8_lossy(&answer.bytes);
            let ours = |line: &str| match line.strip_prefix(THEIR_PREFIX) {
                Some(path) => format!("{}{path}", self.prefix),
                None => line.to_string(),
            };
            let ours: Vec<String> = theirs.lines().map(ours).collect();
            answer.bytes = ours.join("\n").into_bytes();
        }
        Ok(answer)
    }

    async fn invoke_body(&self, inv: &Invocation<'_>) -> Result<Representation<Body>> {
        ReadOnly::reads(inv)?;
        if ReadOnly::asks_names(inv) {
            return self.invoke(inv).await.map(Representation::into_body);
        }
        self.files.invoke_body(inv).await
    }

    fn name(&self) -> &str {
        self.files.name()
    }

    fn describe(&self) -> Description {
        let theirs = self.files.describe();
        let reads = |verb: &Verb| matches!(verb, Verb::Source | Verb::Exists);
        let mut ours = Description::new(theirs.id)
            .title("Files, read-only")
            .summary(format!(
                "Reads the files of one directory as `{}{{path}}`. A path outside the directory is \
                 refused, through a link too. A directory answers the names in it. Reading takes \
                 `urn:cap:fs:read:<path>`, and a path the grant does not name is refused.",
                self.prefix
            ))
            .verb(Verb::Source)
            .verb(Verb::Exists)
            .verb(Verb::Meta);
        for action in theirs.actions.into_iter().filter(|a| reads(&a.verb)) {
            ours = ours.action(action);
        }
        ours
    }
}

/// Whether a file source's directory can be listed now.
pub(crate) struct Probed(pub(crate) PathBuf);

impl crate::rules::resource::Probe for Probed {
    fn probe(&self) -> std::result::Result<(), String> {
        std::fs::read_dir(&self.0)
            .map(drop)
            .map_err(|e| e.to_string())
    }

    /// A directory that answers now answered now.
    fn last_answered(&self) -> Option<String> {
        self.probe()
            .is_ok()
            .then(|| format!("{:.0}", jiff::Timestamp::now()))
    }
}
