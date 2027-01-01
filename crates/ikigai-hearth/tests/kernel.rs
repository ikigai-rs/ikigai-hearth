//! What a caller's kernel refuses even when the declarations and the door are out of the way.

mod common;

use common::{Calendar, Home, FREEBUSY};
use futures::executor::block_on;
use ikigai_core::{Capability, Error, Iri, Request, Verb};
use ikigai_hearth::declare::{Caller, Context, Declared, Kind, Source};
use ikigai_hearth::host::Host;

fn with(prefix: &str, kind: Kind) -> Declared {
    let mut declared = Declared::default();
    let source = Source {
        prefix: prefix.to_string(),
        kind,
    };
    declared.sources.insert("one".to_string(), source);
    let caller = Caller {
        grant: Vec::new(),
        source: vec!["one".to_string()],
        context: Vec::new(),
    };
    declared.callers.insert("agent".to_string(), caller);
    declared
}

fn read(host: &Host, name: &str, capability: &Capability) -> Result<Vec<u8>, Error> {
    let request = Request::new(Verb::Source, Iri::parse(name).unwrap());
    let answer = block_on(host.kernel("agent").unwrap().issue(request, capability));
    answer.map(|answer| answer.bytes)
}

/// `declare::read` refuses these prefixes. This is what holds if it ever did not.
#[test]
fn no_source_answers_a_name_of_the_hosts_own() {
    let home = Home::new();
    let calendar = Calendar::default();
    calendar.serve(&home.at("calendar.sock"));
    home.write("files/planted", "planted");
    let peer = Kind::Peer {
        socket: home.at("calendar.sock"),
    };
    let files = Kind::File {
        directory: home.at("files"),
    };
    let every = Capability::scoped([FREEBUSY, "urn:cap:fs:read:."]);
    for kind in [peer, files] {
        // Refused when it is put together, or not found when it is asked.
        if let Ok(host) = Host::new(&with("urn:hearth:source:name", kind.clone())) {
            let answer = read(&host, "urn:hearth:source:name:planted", &every);
            let refused = match &answer {
                Err(Error::Unresolved(_)) => true,
                Err(Error::Endpoint(why)) => why.starts_with("sealed name "),
                _ => false,
            };
            assert!(refused, "{answer:?}");
        }
    }
    assert!(calendar.held.lock().unwrap().is_empty());
}

/// No door asks with no limits. A mistake that did would be refused before it left.
#[test]
fn a_peer_is_never_asked_as_its_owner() {
    let home = Home::new();
    let calendar = Calendar::default();
    calendar.serve(&home.at("calendar.sock"));
    let peer = Kind::Peer {
        socket: home.at("calendar.sock"),
    };
    let host = Host::new(&with("urn:personal:calendar", peer)).unwrap();
    let name = "urn:personal:calendar:freebusy";
    let answer = read(&host, name, &Capability::root());
    assert!(matches!(answer, Err(Error::Denied(_))), "{answer:?}");
    assert!(calendar.held.lock().unwrap().is_empty());
    assert!(read(&host, name, &Capability::scoped([FREEBUSY])).is_ok());
}

/// `declare::read` refuses both. This is what holds for a host put together by hand.
#[test]
fn a_context_that_is_missing_or_goes_round_is_refused_when_put_together() {
    let home = Home::new();
    let files = Kind::File {
        directory: home.at(""),
    };
    let mut declared = with("urn:notes", files);
    let agent = declared.callers.get_mut("agent").unwrap();
    agent.context = vec!["jaws".to_string()];
    let missing = Host::new(&declared).err().unwrap();
    assert_eq!(
        missing,
        "hearth/caller/agent.toml: nobody declared the context jaws."
    );
    let mut round = Context {
        name: "urn:iki:context:jaws".to_string(),
        ..Context::default()
    };
    round
        .send
        .insert("urn:notes:a".into(), "urn:notes:b".into());
    round
        .send
        .insert("urn:notes:b".into(), "urn:notes:a".into());
    declared.contexts.insert("jaws".to_string(), round);
    let circle = Host::new(&declared).err().unwrap();
    assert_eq!(
        circle,
        "hearth/caller/agent.toml: its contexts send urn:notes:a to urn:notes:b to urn:notes:a \
         round in a circle."
    );
}
