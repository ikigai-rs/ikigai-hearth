//! A caller's contexts, at work: a name a context sends is answered as the name it is sent to,
//! under the caller's own grant, and a name only the machine that holds it could put together in
//! a context is refused.
//!
//! ikigai-core's `Alias` rewrites a name too, and is not used here. It refuses a rewritten name
//! the caller may not read with words that differ from a name that is not there, so a caller would
//! learn from its own context that a name exists. What is here answers both alike.

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use ikigai_core::{
    Bindings, Description, Endpoint, Error, Expiry, Invocation, Iri, Representation, Request,
    Resolution, Resolved, Result, Scope, Space, SpaceEntry, Verb,
};

use crate::declare::{follow, Caller, Context, DIRECTORY};

/// The names one caller's contexts change, each bound to what answers it.
pub(crate) struct Contexts {
    sent: BTreeMap<String, Arc<dyn Endpoint>>,
    /// Each prefix of `there`, with the context that lists it, the last one listed first.
    there: Vec<(String, String)>,
}

impl Contexts {
    /// What the contexts `caller` is in change.
    ///
    /// # Errors
    ///
    /// A context the caller lists that is not declared, or sends that go round in a circle. The
    /// declarations are read with both refused, so this is for a host put together by hand.
    pub(crate) fn new(
        caller: &Caller,
        declared: &BTreeMap<String, Context>,
    ) -> std::result::Result<Contexts, String> {
        let mut listed: Vec<(&str, &Context)> = Vec::new();
        for name in &caller.context {
            let context = declared
                .get(name)
                .ok_or_else(|| format!("nobody declared the context {name}"))?;
            listed.push((name, context));
        }
        let there: Vec<(String, String)> = listed
            .iter()
            .rev()
            .flat_map(|(name, context)| {
                let prefixes = context.there.iter();
                prefixes.map(|prefix| (prefix.clone(), name.to_string()))
            })
            .collect();
        let mut sent: BTreeMap<String, Arc<dyn Endpoint>> = BTreeMap::new();
        for (_, context) in &listed {
            for from in context.send.keys() {
                let trail = follow(&listed, from).map_err(|circle| {
                    format!(
                        "its contexts send {} round in a circle",
                        circle.join(" to ")
                    )
                })?;
                let (Some((first, _)), Some((_, to))) = (trail.first(), trail.last()) else {
                    continue;
                };
                let answers: Arc<dyn Endpoint> = match held_there(&there, to) {
                    Some(context) => Arc::new(There {
                        context: context.to_string(),
                    }),
                    None => Arc::new(Sent {
                        to: Iri::parse(to.as_str()).map_err(|e| e.to_string())?,
                        context: first.clone(),
                    }),
                };
                sent.insert(from.clone(), answers);
            }
        }
        Ok(Contexts { sent, there })
    }
}

/// The context whose `there` holds `name`, if one does. A `:`, `/`, `?` or `#` ends a prefix, so
/// `urn:x:mine` holds `urn:x:mine/a` and `urn:x:mine:a`, and not `urn:x:mineral`.
fn held_there<'a>(there: &'a [(String, String)], name: &str) -> Option<&'a str> {
    let holds = |prefix: &str| {
        name.strip_prefix(prefix)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with([':', '/', '?', '#']))
    };
    there
        .iter()
        .find(|(prefix, _)| holds(prefix))
        .map(|(_, context)| context.as_str())
}

impl Space for Contexts {
    fn resolve(&self, request: &Request, _: &Scope) -> Resolution {
        let name = request.target.as_str();
        if let Some(answers) = self.sent.get(name) {
            return Resolution::Hit(Resolved::new(Arc::clone(answers), Bindings::new()));
        }
        match held_there(&self.there, name) {
            Some(context) => Resolution::Hit(Resolved::new(
                Arc::new(There {
                    context: context.to_string(),
                }),
                Bindings::new(),
            )),
            None => Resolution::Miss,
        }
    }

    /// Nothing: a name a context changes is the name it is sent to, and that one is listed
    /// where it is, if the caller may read it.
    fn entries(&self) -> Option<Vec<SpaceEntry>> {
        Some(Vec::new())
    }

    fn id(&self) -> Option<Iri> {
        None
    }
}

/// A name a context sends to another.
struct Sent {
    to: Iri,
    /// The first context that sent it.
    context: String,
}

impl Sent {
    /// The one sentence for a sent name the caller may not reach and one that is not there.
    fn refused(&self, inv: &Invocation<'_>) -> String {
        let target = &inv.request.target;
        let context = &self.context;
        match inv.request.verb {
            Verb::Source | Verb::Exists | Verb::Meta => format!(
                "`{target}` is sent by the context {context} to a name with no answer you may read"
            ),
            _ => format!(
                "`{target}` is sent by the context {context} to a name you may not change, or \
                 one that is not there"
            ),
        }
    }
}

#[async_trait]
impl Endpoint for Sent {
    async fn invoke(&self, inv: &Invocation<'_>) -> Result<Representation> {
        let mut request = inv.request.clone();
        request.target = self.to.clone();
        // The same verb, a write too, under the caller's own capability and in the same run: a
        // context adds no access, and a caller never reads one name and writes another.
        match inv.issue(request).await {
            Ok(mut answer) => {
                // Kept for no other name and no other context.
                answer.expiry = Expiry::Always;
                Ok(answer)
            }
            // A name the caller may not reach, and one that is not there, are refused alike.
            Err(Error::Denied(_) | Error::Unresolved(_) | Error::NotFound(_) | Error::Gone(_)) => {
                Err(Error::NotFound(self.refused(inv)))
            }
            Err(other) => Err(other),
        }
    }

    fn name(&self) -> &str {
        "hearth-context-send"
    }

    /// The same for every name a context sends, so that it says nothing about where.
    fn describe(&self) -> Description {
        Description::new("hearth-context-send")
            .title("A name a context sends to another")
            .summary(
                "Answered as the name the caller's contexts send it to, a read or a write, under \
                 the caller's own grant. A name the caller may not reach is refused alike, \
                 whether it is there or not.",
            )
            .verb(Verb::Source)
            .verb(Verb::Exists)
            .verb(Verb::Sink)
            .verb(Verb::Delete)
            .verb(Verb::Meta)
    }
}

/// A name that only the machine holding it could put together in a context.
struct There {
    context: String,
}

#[async_trait]
impl Endpoint for There {
    async fn invoke(&self, inv: &Invocation<'_>) -> Result<Representation> {
        Err(Error::Denied(
            format!(
                "`{}` is put together in the context {} by the machine that holds it, and no \
                 request carries a context yet, so it is refused rather than answered without \
                 one; take its prefix out of `there` in {DIRECTORY}/context/{}.toml to have it \
                 answered here",
                inv.request.target, self.context, self.context
            )
            .into(),
        ))
    }

    fn name(&self) -> &str {
        "hearth-context-there"
    }

    fn describe(&self) -> Description {
        Description::new("hearth-context-there")
            .title("A name put together in a context elsewhere")
            .summary(
                "Refused: only the machine that holds it could put it together in the caller's \
                 context, and no request carries a context yet.",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ikigai_core::{Capability, EndpointSpace, Exact, Fallback, FnEndpoint, Kernel};

    /// No source here answers `Gone` over a socket, so this one is put together by hand.
    #[test]
    fn a_name_that_is_gone_is_refused_as_one_that_is_not_there() {
        let mut send = BTreeMap::new();
        send.insert("urn:w:old".to_string(), "urn:w:gone".to_string());
        send.insert("urn:w:other".to_string(), "urn:w:none".to_string());
        let context = Context {
            name: "urn:iki:context:c".to_string(),
            send,
            there: Vec::new(),
        };
        let declared = BTreeMap::from([("c".to_string(), context)]);
        let caller = Caller {
            grant: Vec::new(),
            source: Vec::new(),
            context: vec!["c".to_string()],
        };
        let contexts = Contexts::new(&caller, &declared).unwrap();
        let gone = FnEndpoint::new("gone", |_| Err(Error::Gone("it was here once".into())));
        let source = EndpointSpace::new().bind(Exact::new("urn:w:gone"), gone);
        let root: Arc<dyn Space> = Arc::new(Fallback::new(vec![
            Arc::new(contexts) as Arc<dyn Space>,
            Arc::new(source),
        ]));
        let kernel = Kernel::new(root);
        let ask = |name: &str| {
            let request = Request::new(Verb::Source, Iri::parse(name).unwrap());
            futures::executor::block_on(kernel.issue(request, &Capability::root()))
        };
        assert!(matches!(ask("urn:w:gone"), Err(Error::Gone(_))));
        let said = |name: &str| match ask(name) {
            Err(Error::NotFound(why)) => why.replace(name, "NAME"),
            other => panic!("{other:?}"),
        };
        assert_eq!(said("urn:w:old"), said("urn:w:other"));
    }
}
