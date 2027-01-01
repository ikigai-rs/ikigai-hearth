//! What each caller reaches through its own socket, from the program itself.

mod common;

use std::os::unix::fs::{symlink, PermissionsExt};
use std::time::{Duration, Instant};

use common::{Calendar, Client, Home, DETAIL, FREEBUSY, SLOW};
use ikigai_core::{Error, Verb};

const READ_ALL: &str = "urn:cap:fs:read:.";

fn unresolved(answer: Result<String, Error>) {
    assert!(matches!(answer, Err(Error::Unresolved(_))), "{answer:?}");
}

fn denied(answer: Result<String, Error>) {
    assert!(matches!(answer, Err(Error::Denied(_))), "{answer:?}");
}

#[test]
fn a_file_is_read_through_three_hosts() {
    let (first, second, third) = (Home::new(), Home::new(), Home::new());
    first.files("notes", "urn:notes", "notes");
    first.write("notes/plan/today.md", "buy bread");
    first.grant("next", &[READ_ALL], &["notes"]);
    second.peer("notes", "urn:notes", &first.door("next"));
    second.grant("next", &[READ_ALL], &["notes"]);
    third.peer("notes", "urn:notes", &second.door("next"));
    third.grant("agent", &[READ_ALL], &["notes"]);
    let _running = [third.serve(), second.serve(), first.serve()];

    let agent = Client::at(&third.door("agent"));
    assert_eq!(agent.read("urn:notes:plan/today.md").unwrap(), "buy bread");
    assert_eq!(agent.read("urn:notes:").unwrap(), "plan");
    assert!(agent.listing().contains(&"urn:notes:{path}".to_string()));
    let missing = agent.read("urn:notes:nothing.md");
    assert!(matches!(missing, Err(Error::NotFound(_))), "{missing:?}");
}

#[test]
fn a_file_source_reads_its_directory_and_nothing_else() {
    let home = Home::new();
    home.files("notes", "urn:notes", "notes");
    home.write("notes/a.md", "a");
    home.write("notes/deep/b.md", "b");
    home.write("secret.txt", "not yours");
    symlink(home.at("secret.txt"), home.at("notes/link.txt")).unwrap();
    symlink(home.at(""), home.at("notes/up")).unwrap();
    // Every scope there is for a file, so that what refuses a write is the source.
    let every = [READ_ALL, "urn:cap:fs:write:.", "urn:cap:fs:delete:."];
    home.grant("agent", &every, &["notes"]);
    home.grant("partial", &["urn:cap:fs:read:deep"], &["notes"]);
    let _running = home.serve();

    let agent = Client::at(&home.door("agent"));
    assert_eq!(agent.read("urn:notes:deep/b.md").unwrap(), "b");
    let names = agent.issue(Verb::Source, "urn:notes:deep", &[("as", "text/uri-list")]);
    assert_eq!(names.unwrap(), "urn:notes:deep/b.md");
    for outside in [
        "../secret.txt",
        "link.txt",
        "up/secret.txt",
        "/etc/hosts",
        "deep/../a.md",
    ] {
        let answer = agent.read(&format!("urn:notes:{outside}"));
        assert!(
            matches!(answer, Err(Error::InvalidArgument { .. })),
            "{outside}: {answer:?}"
        );
    }
    for verb in [Verb::Sink, Verb::Delete] {
        let answer = agent.issue(verb, "urn:notes:a.md", &[("content", "changed")]);
        let Err(Error::Denied(why)) = &answer else {
            panic!("{answer:?}");
        };
        assert_eq!(
            why.to_string(),
            "`urn:notes:a.md` is in a read-only source: this host reads those files and never \
             changes them"
        );
    }
    let written = agent.issue(Verb::Sink, "urn:notes:new.md", &[("content", "new")]);
    denied(written);
    assert!(!home.at("notes/new.md").exists());
    assert_eq!(std::fs::read(home.at("notes/a.md")).unwrap(), b"a");

    let partial = Client::at(&home.door("partial"));
    assert_eq!(partial.read("urn:notes:deep/b.md").unwrap(), "b");
    denied(partial.read("urn:notes:a.md"));
}

#[test]
fn each_caller_has_its_own_sources_and_its_own_grant() {
    let home = Home::new();
    let calendar = Calendar::default();
    calendar.serve(&home.at("calendar.sock"));
    home.files("notes", "urn:notes", "notes");
    home.write("notes/a.md", "a");
    home.peer(
        "calendar",
        "urn:personal:calendar",
        &home.at("calendar.sock"),
    );
    let own = ["source", "caller", "route", "status"].map(|of| format!("urn:cap:hearth:read:{of}"));
    let mut reader: Vec<&str> = own.iter().map(String::as_str).collect();
    reader.push(READ_ALL);
    home.grant("reader", &reader, &["notes"]);
    home.grant("planner", &[FREEBUSY], &["calendar"]);
    let running = home.serve();
    assert_eq!(
        running.banner,
        "ikigai-hearth 0.1.0\n\
         planner reaches calendar at HOME/data/hearth/caller/planner.sock\n\
         reader reaches notes at HOME/data/hearth/caller/reader.sock\n\
         Ready: 2 sources and 2 callers.\n"
    );

    let reader = Client::at(&home.door("reader"));
    let planner = Client::at(&home.door("planner"));
    assert_eq!(
        reader.listing(),
        [
            "urn:hearth:caller:name:reader",
            "urn:hearth:route:prefix:urn:notes",
            "urn:hearth:source:name:notes",
            "urn:hearth:status:source:notes",
            "urn:notes:{path}",
        ]
    );
    // Only what the grant allows: not the detail, and not this host's own names.
    let free = ["freebusy", "slow"].map(|of| format!("urn:personal:calendar:{of}"));
    assert_eq!(planner.listing(), free);

    // The other's source is not there, and neither is anything about it.
    assert_eq!(reader.read("urn:notes:a.md").unwrap(), "a");
    unresolved(reader.read("urn:personal:calendar:freebusy"));
    unresolved(reader.read("urn:hearth:source:name:calendar"));
    unresolved(reader.read("urn:hearth:status:source:calendar"));
    unresolved(reader.read("urn:hearth:route:prefix:urn:personal:calendar"));
    unresolved(reader.read("urn:hearth:caller:name:planner"));
    unresolved(planner.read("urn:notes:a.md"));
    // Its own are, and take their own scopes.
    denied(planner.read("urn:hearth:source:name:calendar"));
    denied(planner.read("urn:hearth:caller:name:planner"));
    denied(planner.read("urn:hearth:route:prefix:urn:personal:calendar"));
    denied(planner.read("urn:hearth:status:source:calendar"));
    // What the peer has outside its prefix is not here, by neighbor or by name.
    unresolved(planner.read("urn:personal:contacts"));
    unresolved(planner.read("urn:personal:calendars"));
    unresolved(planner.read("urn:hearth:source:name:planted"));
}

#[test]
fn a_caller_reaches_a_peer_with_its_own_grant_and_no_more() {
    let home = Home::new();
    let calendar = Calendar::default();
    calendar.serve(&home.at("calendar.sock"));
    home.peer(
        "calendar",
        "urn:personal:calendar",
        &home.at("calendar.sock"),
    );
    home.grant("planner", &[FREEBUSY], &["calendar"]);
    home.grant("assistant", &[FREEBUSY, DETAIL], &["calendar"]);
    let _running = home.serve();

    let planner = Client::at(&home.door("planner"));
    let free = planner.read("urn:personal:calendar:freebusy");
    assert_eq!(free.unwrap(), "busy 9 to 10");
    denied(planner.read("urn:personal:calendar:detail"));
    let held = calendar.held.lock().unwrap().clone();
    let scopes: Vec<Vec<String>> = held
        .iter()
        .map(|held| held.scopes().unwrap().iter().cloned().collect())
        .collect();
    let scopes: Vec<Vec<&String>> = scopes
        .iter()
        .map(|held| {
            let who = "urn:cap:principal:";
            held.iter()
                .filter(|scope| !scope.starts_with(who))
                .collect()
        })
        .collect();
    assert_eq!(scopes, [[&FREEBUSY.to_string()]], "the peer was lent more");

    // The peer refuses it too: the same grant, asked of the peer with this host out of the way.
    let direct = ikigai_ipc::connect(&home.at("calendar.sock")).unwrap();
    let detail = ikigai_core::Iri::parse("urn:personal:calendar:detail").unwrap();
    let request = ikigai_core::Request::new(Verb::Source, detail);
    let refused = ikigai_resolve::Resolver::issue_as(&direct, request, &held[0]);
    assert!(matches!(refused, Err(Error::Denied(_))), "{refused:?}");

    let assistant = Client::at(&home.door("assistant"));
    let detail = assistant.read("urn:personal:calendar:detail");
    assert_eq!(detail.unwrap(), "dentist");
}

#[test]
fn a_peer_that_is_down_is_said_to_be_and_is_used_when_it_is_back() {
    let (far, near) = (Home::new(), Home::new());
    far.files("notes", "urn:notes", "notes");
    far.write("notes/a.md", "a");
    far.grant("near", &[READ_ALL], &["notes"]);
    near.peer("notes", "urn:notes", &far.door("near"));
    near.files("photos", "urn:photos", "photos");
    near.write("photos/b.txt", "b");
    let grant = [READ_ALL, "urn:cap:hearth:read:status"];
    near.grant("agent", &grant, &["notes", "photos"]);
    let _running = near.serve();
    let agent = Client::at(&near.door("agent"));

    let is_down = || {
        let asked = Instant::now();
        let answer = agent.read("urn:notes:a.md");
        assert!(asked.elapsed() < Duration::from_secs(1), "{answer:?}");
        let Err(Error::Unavailable(why)) = &answer else {
            panic!("{answer:?}");
        };
        assert_eq!(
            why,
            "the source notes is not answering; it is used again as soon as it does"
        );
        assert!(!agent.listing().contains(&"urn:notes:{path}".to_string()));
        // What does answer still does.
        assert_eq!(agent.read("urn:photos:b.txt").unwrap(), "b");
        let status = agent.read("urn:hearth:status:source:notes").unwrap();
        assert!(status.contains("\nanswers: no\nreason: "), "{status}");
        status
    };
    let is_up = || {
        assert_eq!(agent.read("urn:notes:a.md").unwrap(), "a");
        assert!(agent.listing().contains(&"urn:notes:{path}".to_string()));
        let status = agent.read("urn:hearth:status:source:notes").unwrap();
        assert!(
            status.contains("\nanswers: yes\nlast answered: "),
            "{status}"
        );
    };
    // Never there; there; gone; back.
    assert!(!is_down().contains("last answered"));
    let first = far.serve();
    is_up();
    drop(first);
    assert!(is_down().contains("last answered"));
    let _second = far.serve();
    is_up();
}

#[test]
fn a_peer_that_takes_a_connection_and_says_nothing_is_down_too() {
    let home = Home::new();
    let _silent = std::os::unix::net::UnixListener::bind(home.at("silent.sock")).unwrap();
    home.peer("silent", "urn:silent", &home.at("silent.sock"));
    home.grant("agent", &[READ_ALL], &["silent"]);
    let _running = home.serve();
    let agent = Client::at(&home.door("agent"));
    for _ in 0..3 {
        let asked = Instant::now();
        let answer = agent.read("urn:silent:a");
        assert!(matches!(answer, Err(Error::Unavailable(_))), "{answer:?}");
        assert!(asked.elapsed() < Duration::from_secs(1));
    }
}

#[test]
fn what_the_host_says_about_itself_is_text_and_a_graph() {
    let home = Home::new();
    home.files("notes", "urn:notes", "notes");
    home.peer("calendar", "urn:personal:calendar", &home.at("nobody.sock"));
    let own = ["source", "caller", "route", "status"].map(|of| format!("urn:cap:hearth:read:{of}"));
    let own: Vec<&str> = own.iter().map(String::as_str).collect();
    home.grant("owner", &own, &["notes", "calendar"]);
    let _running = home.serve();
    let owner = Client::at(&home.door("owner"));
    let text = |name: &str| home.said(owner.read(name).unwrap().as_bytes());
    let turtle = |name: &str| {
        let graph = owner.issue(Verb::Source, name, &[("as", "text/turtle")]);
        home.said(graph.unwrap().as_bytes())
    };

    assert_eq!(
        text("urn:hearth:source:name:notes"),
        "name: notes\nkind: file\nprefix: urn:notes\ndirectory: HOME/notes\ncopy: never\n"
    );
    assert_eq!(
        text("urn:hearth:source:name:calendar"),
        "name: calendar\nkind: peer\nprefix: urn:personal:calendar\nsocket: HOME/nobody.sock\n\
         copy: never\n"
    );
    assert_eq!(
        text("urn:hearth:route:prefix:urn:notes"),
        "prefix: urn:notes\nsource: urn:hearth:source:name:notes\nfound by: file\ncopy: never\n"
    );
    assert_eq!(
        text("urn:hearth:caller:name:owner"),
        "name: owner\ndoor: socket\n\
         grant: urn:cap:hearth:read:source\ngrant: urn:cap:hearth:read:caller\n\
         grant: urn:cap:hearth:read:route\ngrant: urn:cap:hearth:read:status\n\
         source: urn:hearth:source:name:notes\nsource: urn:hearth:source:name:calendar\n"
    );
    let status = text("urn:hearth:status:source:notes");
    let (said, at) = status.split_once("last answered: ").unwrap();
    assert_eq!(said, "source: urn:hearth:source:name:notes\nanswers: yes\n");
    let (at, current) = at.split_once('\n').unwrap();
    assert!(at.parse::<jiff::Timestamp>().is_ok(), "{at}");
    assert_eq!(current, "declarations current: yes\n");

    let graph = turtle("urn:hearth:source:name:notes");
    assert_eq!(
        graph,
        "@prefix hearth: <https://ikigai-rs.dev/ns/hearth#> .\n\
         <urn:hearth:source:name:notes> a hearth:Source ;\n\
         \t<http://www.w3.org/2000/01/rdf-schema#label> \"notes\" ;\n\
         \thearth:kind \"file\" ;\n\
         \t<https://ikigai-rs.dev/ns#prefix> \"urn:notes\" ;\n\
         \thearth:directory \"HOME/notes\" ;\n\
         \thearth:copy \"never\" .\n"
    );
    for name in [
        "caller:name:owner",
        "route:prefix:urn:notes",
        "status:source:calendar",
    ] {
        let graph = turtle(&format!("urn:hearth:{name}"));
        assert!(!graph.contains("_:") && !graph.contains('['), "{graph}");
    }
    let answer = owner.issue(
        Verb::Source,
        "urn:hearth:source:name:notes",
        &[("as", "text/html")],
    );
    assert!(
        matches!(answer, Err(Error::InvalidArgument { .. })),
        "{answer:?}"
    );
    let answer = owner.issue(
        Verb::Sink,
        "urn:hearth:source:name:notes",
        &[("content", "x")],
    );
    denied(answer);
}

#[test]
fn only_the_owner_can_enter_where_the_sockets_are() {
    let home = Home::new();
    home.grant("agent", &[], &[]);
    let running = home.serve();
    let mode = |inside: &str| {
        let found = std::fs::metadata(home.at(inside)).unwrap();
        found.permissions().mode() & 0o777
    };
    assert_eq!(mode("data/hearth/caller"), 0o700);
    assert_eq!(mode("data/hearth/caller/agent.sock"), 0o600);

    let second = home.run(&["serve"]);
    assert_eq!(second.status.code(), Some(1));
    assert_eq!(
        home.said(&second.stderr),
        "HOME/data/hearth/caller/agent.sock: another ikigai-hearth is answering here; stop it \
         first.\n"
    );
    drop(running);

    let open = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(home.at("data/hearth/caller"), open).unwrap();
    for command in ["serve", "check"] {
        let output = home.run(&[command]);
        assert_eq!(output.status.code(), Some(1));
        let said = home.said(&output.stdout) + &home.said(&output.stderr);
        assert!(
            said.contains(
                "HOME/data/hearth/caller: others on this machine can enter it, and the callers' \
                 sockets are in it; run chmod 700 on it.\n"
            ),
            "{said}"
        );
    }
}

#[test]
fn a_caller_cannot_say_it_is_another_or_ask_for_more() {
    let home = Home::new();
    home.files("notes", "urn:notes", "notes");
    home.write("notes/a.md", "a");
    home.grant("agent", &[], &["notes"]);
    let _running = home.serve();
    // `Client` asks with no limits at all, as an owner would.
    let agent = Client::at(&home.door("agent"));
    denied(agent.read("urn:notes:a.md"));
    unresolved(agent.read("urn:nothing:at:all"));
    assert_eq!(agent.listing(), [""; 0]);
}

#[test]
fn one_slow_answer_does_not_hold_up_another() {
    let home = Home::new();
    Calendar::default().serve(&home.at("calendar.sock"));
    home.peer(
        "calendar",
        "urn:personal:calendar",
        &home.at("calendar.sock"),
    );
    home.grant("planner", &[FREEBUSY], &["calendar"]);
    let _running = home.serve();
    let slow = Client::at(&home.door("planner"));
    let quick = Client::at(&home.door("planner"));
    let began = Instant::now();
    std::thread::scope(|both| {
        let slow = both.spawn(move || slow.read("urn:personal:calendar:slow"));
        std::thread::sleep(SLOW / 4);
        assert!(quick.read("urn:personal:calendar:freebusy").is_ok());
        assert!(began.elapsed() < SLOW, "it waited for the slow one");
        assert_eq!(slow.join().unwrap().unwrap(), "at last");
    });
}
