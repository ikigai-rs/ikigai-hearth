//! The five names this host answers itself: its sources, its contexts, its callers, its routes and
//! whether each source answers. They describe this host's own declarations, so no module can hold them.
//!
//! A caller's kernel binds only the ones about that caller and its sources, each at its exact
//! name. So any other is not found, in the words a name nobody bound is not found, and the
//! caller's listing has every name it may ask about here.

use std::path::Path;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use ikigai_core::{
    media_type_essence, ActionSpec, ArgSpec, Description, Endpoint, EndpointSpace, Error, Exact,
    FailureClass, Invocation, ReprType, Representation, Result, Verb,
};
use oxrdf::{Literal, NamedNode, Triple};
use oxttl::TurtleSerializer;

use super::declare::{Caller, Context, Kind, Source};
use super::text::plain;
use crate::{caller_iri, context_iri, route_iri, source_iri, status_iri};

/// This host's terms, defined in `src/vocabulary.ttl`.
const NS: &str = "https://ikigai-rs.dev/ns/hearth#";
const IK: &str = "https://ikigai-rs.dev/ns#";
const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const RDFS_LABEL: &str = "http://www.w3.org/2000/01/rdf-schema#label";
const XSD: &str = "http://www.w3.org/2001/XMLSchema#";
const TEXT: &str = "text/plain";
const TURTLE: &str = "text/turtle";

/// The one copy rule there is so far.
const COPY: &str = "never";
/// The one door there is so far.
const DOOR: &str = "socket";

/// One statement: the word before it in plain text, its predicate, and its value.
struct Fact {
    word: &'static str,
    predicate: String,
    value: Told,
}

enum Told {
    Text(String),
    Name(String),
    Time(String),
    Yes(bool),
    /// A name a context changes, and the name it sends it to.
    Send(String, String),
}

fn own(word: &'static str, term: &str, value: Told) -> Fact {
    Fact {
        word,
        predicate: format!("{NS}{term}"),
        value,
    }
}

fn label(name: &str) -> Fact {
    Fact {
        word: "name",
        predicate: RDFS_LABEL.to_string(),
        value: Told::Text(name.to_string()),
    }
}

fn prefix(source: &Source) -> Fact {
    Fact {
        word: "prefix",
        predicate: format!("{IK}prefix"),
        value: Told::Text(source.prefix.clone()),
    }
}

/// Binds what this host says about one source: the source, its route and its status.
pub(crate) fn bind_source(
    space: EndpointSpace,
    name: &str,
    source: &Source,
    probe: Option<Arc<dyn Probe>>,
    health: Health,
) -> EndpointSpace {
    let (declared, routed) = (source.clone(), source.clone());
    let (this, route, status) = (name.to_string(), name.to_string(), name.to_string());
    space
        .bind(
            Exact::new(source_iri(name)),
            Record {
                about: &SOURCE,
                facts: Box::new(move || source_facts(&this, &declared)),
            },
        )
        .bind(
            Exact::new(route_iri(&source.prefix)),
            Record {
                about: &ROUTE,
                facts: Box::new(move || route_facts(&route, &routed)),
            },
        )
        .bind(
            Exact::new(status_iri(name)),
            Record {
                about: &STATUS,
                facts: Box::new(move || status_facts(&status, probe.as_deref(), &health)),
            },
        )
}

/// Binds what this host says about one caller.
pub(crate) fn bind_caller(space: EndpointSpace, name: &str, caller: &Caller) -> EndpointSpace {
    let (this, caller) = (name.to_string(), caller.clone());
    space.bind(
        Exact::new(caller_iri(name)),
        Record {
            about: &CALLER,
            facts: Box::new(move || caller_facts(&this, &caller)),
        },
    )
}

/// Binds what this host says about one context.
pub(crate) fn bind_context(space: EndpointSpace, name: &str, context: &Context) -> EndpointSpace {
    let (this, context) = (name.to_string(), context.clone());
    space.bind(
        Exact::new(context_iri(name)),
        Record {
            about: &CONTEXT,
            facts: Box::new(move || context_facts(&this, &context)),
        },
    )
}

fn context_facts(name: &str, context: &Context) -> Vec<Fact> {
    let mut facts = vec![
        label(name),
        own(
            "public name",
            "publicName",
            Told::Name(context.name.clone()),
        ),
    ];
    facts.extend(
        context
            .send
            .iter()
            .map(|(from, to)| own("send", "changes", Told::Send(from.clone(), to.clone()))),
    );
    facts.extend(
        context
            .there
            .iter()
            .map(|prefix| own("there", "there", Told::Text(prefix.clone()))),
    );
    facts
}

fn source_facts(name: &str, source: &Source) -> Vec<Fact> {
    let path = |path: &Path| Told::Text(path.to_string_lossy().into_owned());
    let place = match &source.kind {
        Kind::File { directory } => own("directory", "directory", path(directory)),
        Kind::Peer { socket } => own("socket", "socket", path(socket)),
    };
    vec![
        label(name),
        own("kind", "kind", Told::Text(source.kind.word().to_string())),
        prefix(source),
        place,
        own("copy", "copy", Told::Text(COPY.to_string())),
    ]
}

fn route_facts(name: &str, source: &Source) -> Vec<Fact> {
    vec![
        prefix(source),
        own("source", "source", Told::Name(source_iri(name))),
        // The word for the finder that reads an address its owner wrote in a file.
        own("found by", "finder", Told::Text("file".to_string())),
        own("copy", "copy", Told::Text(COPY.to_string())),
    ]
}

fn caller_facts(name: &str, caller: &Caller) -> Vec<Fact> {
    let mut facts = vec![
        label(name),
        own("door", "door", Told::Text(DOOR.to_string())),
    ];
    facts.extend(caller.grant.iter().map(|scope| Fact {
        word: "grant",
        predicate: format!("{IK}scope"),
        value: Told::Name(scope.clone()),
    }));
    let sources = caller.source.iter();
    facts.extend(sources.map(|name| own("source", "source", Told::Name(source_iri(name)))));
    let contexts = caller.context.iter();
    facts.extend(contexts.map(|name| own("context", "context", Told::Name(context_iri(name)))));
    facts
}

/// Whether a source answers, as the edge that reaches it finds out.
pub(crate) trait Probe: Send + Sync {
    /// Whether it answers now, or why not.
    fn probe(&self) -> std::result::Result<(), String>;
    /// When it last answered, as an XSD date and time to the second.
    fn last_answered(&self) -> Option<String>;
}

/// Whether the declarations being answered are the ones on disk. Shared by every caller's status,
/// and changed when the declarations are read again.
#[derive(Clone, Debug, Default)]
pub(crate) struct Health(Arc<Mutex<Option<String>>>);

impl Health {
    /// The files on disk are wrong, since `since`, an XSD date and time to the second; the last
    /// good declarations are answered. Only the first time is kept until they are right again.
    pub(crate) fn wrong(&self, since: String) {
        let mut wrong = self.0.lock().unwrap_or_else(|held| held.into_inner());
        wrong.get_or_insert(since);
    }

    /// The files on disk are what is answered.
    pub(crate) fn right(&self) {
        *self.0.lock().unwrap_or_else(|held| held.into_inner()) = None;
    }

    /// Since when the files on disk are wrong, if they are.
    pub(crate) fn wrong_since(&self) -> Option<String> {
        self.0
            .lock()
            .unwrap_or_else(|held| held.into_inner())
            .clone()
    }
}

fn status_facts(name: &str, probe: Option<&dyn Probe>, health: &Health) -> Vec<Fact> {
    let (answer, last) = match probe {
        Some(probe) => (probe.probe(), probe.last_answered()),
        None => (Err("it is not mounted".to_string()), None),
    };
    let mut facts = vec![
        own("source", "source", Told::Name(source_iri(name))),
        own("answers", "answers", Told::Yes(answer.is_ok())),
    ];
    facts.extend(
        answer
            .err()
            .map(|why| own("reason", "reason", Told::Text(why))),
    );
    facts.extend(last.map(|at| own("last answered", "lastAnswered", Told::Time(at))));
    // Which file is wrong is not said: it can be the file of a source this caller does not list.
    // `ikigai-hearth check` says it to the owner.
    let wrong = health.wrong_since();
    facts.push(own(
        "declarations current",
        "declarationsCurrent",
        Told::Yes(wrong.is_none()),
    ));
    facts.extend(wrong.map(|at| {
        own(
            "declarations wrong since",
            "declarationsWrongSince",
            Told::Time(at),
        )
    }));
    facts
}

/// What the endpoints of one type share.
struct About {
    id: &'static str,
    class: &'static str,
    title: &'static str,
    summary: &'static str,
    scope: &'static str,
}

const SOURCE: About = About {
    id: "hearth-source",
    class: "Source",
    title: "A source this host answers for",
    summary: "One declaration: what kind of source it is, the prefix of its names, where it is \
              and how long a copy may be kept.",
    scope: "urn:cap:hearth:read:source",
};

const CALLER: About = About {
    id: "hearth-caller",
    class: "Caller",
    title: "A caller this host answers",
    summary: "The door you came in by, the scopes you hold, the sources you can reach and the \
              contexts you are in.",
    scope: "urn:cap:hearth:read:caller",
};

const CONTEXT: About = About {
    id: "hearth-context",
    class: "Context",
    title: "A context a caller is in",
    summary: "One declaration: the context's public name, each name it changes and the name it \
              sends it to, and the prefixes only the machine that holds them could put together \
              in it.",
    scope: "urn:cap:hearth:read:context",
};

const ROUTE: About = About {
    id: "hearth-route",
    class: "Route",
    title: "Where a prefix leads",
    summary: "Which source answers for the names under a prefix, how it was found and how long a \
              copy may be kept.",
    scope: "urn:cap:hearth:read:route",
};

const STATUS: About = About {
    id: "hearth-status",
    class: "Status",
    title: "Whether a source answers",
    summary: "Asks the source now, and says whether it answered, why not, and when it last did \
              since this host started; and whether the declarations answered are the ones on \
              disk, or the last good ones because a file is wrong.",
    scope: "urn:cap:hearth:read:status",
};

struct Record {
    about: &'static About,
    facts: Box<dyn Fn() -> Vec<Fact> + Send + Sync>,
}

#[async_trait]
impl Endpoint for Record {
    async fn invoke(&self, inv: &Invocation<'_>) -> Result<Representation> {
        if inv.request.verb != Verb::Source {
            return Err(Error::Denied(
                format!(
                    "`{}` can only be read; what it says is written in this host's declarations",
                    inv.request.target
                )
                .into(),
            ));
        }
        let asked = inv.inline_str("as").unwrap_or(TEXT);
        match media_type_essence(asked.trim()).as_str() {
            TEXT => Ok(Representation::new(
                ReprType::new(TEXT).with_param("charset", "utf-8"),
                as_text(&(self.facts)()).into_bytes(),
            )),
            TURTLE => {
                let subject = inv.request.target.as_str();
                let turtle = as_turtle(subject, self.about.class, &(self.facts)())?;
                Ok(Representation::new(ReprType::new(TURTLE), turtle))
            }
            other => Err(Error::InvalidArgument {
                name: "as".to_string(),
                detail: format!("`{other}` is not a face of this; ask for {TEXT} or {TURTLE}"),
            }),
        }
    }

    fn name(&self) -> &str {
        self.about.id
    }

    fn describe(&self) -> Description {
        Description::new(self.about.id)
            .title(self.about.title)
            .summary(self.about.summary)
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .action(
                ActionSpec::new(Verb::Source)
                    .summary(self.about.summary)
                    .requires(self.about.scope)
                    .input(
                        ArgSpec::new("as")
                            .summary("the face: lines of plain text, or a graph")
                            .class(format!("{XSD}string"))
                            .one_of([TEXT, TURTLE])
                            .default_value(TEXT)
                            .optional(),
                    )
                    .output("text/plain;charset=utf-8")
                    .output(TURTLE)
                    .fails(FailureClass::Permanent),
            )
    }
}

/// One fact to a line, its word first, so that it reads in order aloud.
fn as_text(facts: &[Fact]) -> String {
    let line = |fact: &Fact| {
        let value = match &fact.value {
            Told::Text(text) | Told::Name(text) | Told::Time(text) => plain(text).into_owned(),
            Told::Yes(yes) => if *yes { "yes" } else { "no" }.to_string(),
            Told::Send(from, to) => format!("{} to {}", plain(from), plain(to)),
        };
        format!("{}: {value}\n", fact.word)
    };
    facts.iter().map(line).collect()
}

fn as_turtle(subject: &str, class: &str, facts: &[Fact]) -> Result<Vec<u8>> {
    let named = |iri: &str| {
        NamedNode::new(iri).map_err(|e| Error::Endpoint(format!("`{iri}` is not an IRI: {e}")))
    };
    let subject = named(subject)?;
    let mut triples = vec![Triple::new(
        subject.clone(),
        named(RDF_TYPE)?,
        named(&format!("{NS}{class}"))?,
    )];
    // What is said about another subject, after everything about this one.
    let mut later = Vec::new();
    for fact in facts {
        let typed = |text: &str, datatype: &str| -> Result<Literal> {
            let datatype = named(&format!("{XSD}{datatype}"))?;
            Ok(Literal::new_typed_literal(text, datatype))
        };
        let predicate = named(&fact.predicate)?;
        let triple = match &fact.value {
            Told::Text(text) => Triple::new(
                subject.clone(),
                predicate,
                Literal::new_simple_literal(text),
            ),
            Told::Name(iri) => Triple::new(subject.clone(), predicate, named(iri)?),
            Told::Time(at) => Triple::new(subject.clone(), predicate, typed(at, "dateTime")?),
            Told::Yes(yes) => Triple::new(
                subject.clone(),
                predicate,
                typed(&yes.to_string(), "boolean")?,
            ),
            // Two statements, so that no node is left without a name: the context changes the
            // one, and in this context the one is sent to the other.
            Told::Send(from, to) => {
                later.push(Triple::new(
                    named(from)?,
                    named(&format!("{NS}sentTo"))?,
                    named(to)?,
                ));
                Triple::new(subject.clone(), predicate, named(from)?)
            }
        };
        triples.push(triple);
    }
    triples.extend(later);
    let failed = |e: std::io::Error| Error::Endpoint(format!("writing Turtle: {e}"));
    // One prefix: the serializer writes several in no fixed order, and the same facts are to be the
    // same bytes.
    let mut writer = TurtleSerializer::new()
        .with_prefix("hearth", NS)
        .map_err(|e| Error::Endpoint(format!("`{NS}` is not an IRI: {e}")))?
        .for_writer(Vec::new());
    for triple in &triples {
        writer.serialize_triple(triple).map_err(failed)?;
    }
    writer.finish().map_err(failed)
}
