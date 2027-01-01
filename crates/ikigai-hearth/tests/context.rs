//! A caller's contexts: one name, the answer that fits each caller, and never more access.

mod common;

use common::{Calendar, Client, Home, Words, FREEBUSY, W_READ, W_WRITE};
use ikigai_core::{Error, Verb};

const READ_ALL: &str = "urn:cap:fs:read:.";
const READER: &str = "urn:skills:reader.md";

/// Criteria for a screen reader, in general, for two of them, and for a year.
fn skills(home: &Home) {
    home.files("skills", "urn:skills", "skills");
    home.write("skills/reader.md", "any reader");
    home.write("skills/jaws/reader.md", "jaws");
    home.write("skills/nvda/reader.md", "nvda");
    home.write("skills/2026/reader.md", "any reader in 2026");
    home.write("skills/2026/jaws/reader.md", "jaws in 2026");
}

fn not_found(answer: Result<String, Error>) -> String {
    let Err(Error::NotFound(why)) = answer else {
        panic!("{answer:?}");
    };
    why
}

#[test]
fn two_callers_ask_one_name_and_each_gets_its_own_answer() {
    let home = Home::new();
    skills(&home);
    home.context(
        "jaws",
        "name = \"urn:iki:context:screen-reader:jaws\"\n\
         [send]\n\"urn:skills:reader.md\" = \"urn:skills:jaws/reader.md\"\n",
    );
    home.context(
        "nvda",
        "name = \"urn:iki:context:screen-reader:nvda\"\n\
         [send]\n\"urn:skills:reader.md\" = \"urn:skills:nvda/reader.md\"\n",
    );
    home.grant_in("windows", &[READ_ALL], &["skills"], &["jaws"]);
    home.grant_in("linux", &[READ_ALL], &["skills"], &["nvda"]);
    home.grant("plain", &[READ_ALL], &["skills"]);
    let running = home.serve();
    let windows = Client::at(&home.door("windows"));
    let linux = Client::at(&home.door("linux"));
    let plain = Client::at(&home.door("plain"));

    // Asked in turn, again and again: each answer stays with the context it was made in.
    for _ in 0..3 {
        assert_eq!(windows.read(READER).unwrap(), "jaws");
        assert_eq!(linux.read(READER).unwrap(), "nvda");
        assert_eq!(plain.read(READER).unwrap(), "any reader");
    }
    // The name the context sends to is a name of its own, the same for everyone.
    assert_eq!(linux.read("urn:skills:jaws/reader.md").unwrap(), "jaws");
    // A name a context changes is not listed as one more name.
    assert_eq!(windows.listing(), plain.listing());

    // An edited context changes the next answer.
    drop(running);
    home.context(
        "jaws",
        "name = \"urn:iki:context:screen-reader:jaws\"\n\
         [send]\n\"urn:skills:reader.md\" = \"urn:skills:2026/jaws/reader.md\"\n",
    );
    let _running = home.serve();
    let windows = Client::at(&home.door("windows"));
    let linux = Client::at(&home.door("linux"));
    assert_eq!(windows.read(READER).unwrap(), "jaws in 2026");
    assert_eq!(linux.read(READER).unwrap(), "nvda");
}

#[test]
fn stacked_contexts_ask_the_last_one_first() {
    let home = Home::new();
    skills(&home);
    home.context(
        "date",
        "name = \"urn:iki:context:date:2026\"\n\
         [send]\n\"urn:skills:reader.md\" = \"urn:skills:2026/reader.md\"\n",
    );
    home.context(
        "jaws",
        "name = \"urn:iki:context:screen-reader:jaws\"\n\
         [send]\n\
         \"urn:skills:reader.md\" = \"urn:skills:jaws/reader.md\"\n\
         \"urn:skills:2026/reader.md\" = \"urn:skills:2026/jaws/reader.md\"\n",
    );
    home.grant_in("dated", &[READ_ALL], &["skills"], &["jaws", "date"]);
    home.grant_in("reader", &[READ_ALL], &["skills"], &["date", "jaws"]);
    let _running = home.serve();

    // The date is asked first and sends the name to 2026; the screen reader then sends that on.
    let dated = Client::at(&home.door("dated"));
    assert_eq!(dated.read(READER).unwrap(), "jaws in 2026");
    // The screen reader is asked first and sends the name where the date has nothing to say.
    let reader = Client::at(&home.door("reader"));
    assert_eq!(reader.read(READER).unwrap(), "jaws");
    // A name only one of them changes is changed in either order.
    for caller in [&dated, &reader] {
        assert_eq!(
            caller.read("urn:skills:2026/reader.md").unwrap(),
            "jaws in 2026"
        );
    }
}

#[test]
fn a_context_never_adds_access() {
    let home = Home::new();
    home.files("skills", "urn:skills", "skills");
    home.write("skills/public/a.md", "a");
    home.write("skills/secret/b.md", "b");
    home.files("other", "urn:other", "other");
    home.write("other/c.md", "c");
    home.context(
        "leak",
        "name = \"urn:iki:context:leak\"\n\
         [send]\n\
         \"urn:skills:public/there.md\" = \"urn:skills:secret/b.md\"\n\
         \"urn:skills:public/gone.md\" = \"urn:skills:secret/none.md\"\n\
         \"urn:skills:public/missing.md\" = \"urn:skills:public/none.md\"\n\
         \"urn:skills:public/elsewhere.md\" = \"urn:other:c.md\"\n\
         \"urn:skills:public/nowhere.md\" = \"urn:nobody:d.md\"\n",
    );
    home.grant_in("agent", &["urn:cap:fs:read:public"], &["skills"], &["leak"]);
    home.grant("owner", &[READ_ALL], &["skills", "other"]);
    let _running = home.serve();
    let agent = Client::at(&home.door("agent"));

    assert_eq!(agent.read("urn:skills:public/a.md").unwrap(), "a");
    // Without the context the name it leads to is refused, and the context changes nothing.
    let direct = agent.read("urn:skills:secret/b.md");
    assert!(matches!(direct, Err(Error::Denied(_))), "{direct:?}");
    // Without the context, one it may read that is not there is missing, not refused.
    let direct = agent.read("urn:skills:public/none.md");
    assert!(matches!(direct, Err(Error::NotFound(_))), "{direct:?}");
    // One it may not read that is there, one it may not read that is not there, one it may read
    // that is not there, one in a source it does not list and one in no source: all five are
    // refused in the same words.
    let said = |name: &str| not_found(agent.read(&format!("urn:skills:public/{name}.md")));
    for name in ["there", "gone", "missing", "elsewhere", "nowhere"] {
        assert_eq!(
            said(name),
            format!(
                "`urn:skills:public/{name}.md` is sent by the context leak to a name with no \
                 answer you may read"
            )
        );
    }
    let owner = Client::at(&home.door("owner"));
    assert_eq!(owner.read("urn:skills:secret/b.md").unwrap(), "b");
    assert_eq!(owner.read("urn:other:c.md").unwrap(), "c");
}

#[test]
fn across_machines_the_peer_is_asked_for_plain_names() {
    let home = Home::new();
    let calendar = Calendar::default();
    calendar.serve(&home.at("calendar.sock"));
    home.peer(
        "calendar",
        "urn:personal:calendar",
        &home.at("calendar.sock"),
    );
    home.context(
        "week",
        "name = \"urn:iki:context:week\"\n\
         there = [\"urn:personal:calendar:mine\"]\n\
         [send]\n\
         \"urn:personal:calendar:today\" = \"urn:personal:calendar:freebusy\"\n\
         \"urn:personal:calendar:plans\" = \"urn:personal:calendar:detail\"\n\
         \"urn:personal:calendar:later\" = \"urn:personal:calendar:mine:later\"\n",
    );
    home.grant_in("planner", &[FREEBUSY], &["calendar"], &["week"]);
    let _running = home.serve();
    let planner = Client::at(&home.door("planner"));

    assert_eq!(
        planner.read("urn:personal:calendar:today").unwrap(),
        "busy 9 to 10"
    );
    let asked = calendar.asked.lock().unwrap().clone();
    assert_eq!(asked, ["urn:personal:calendar:freebusy"]);
    // The peer applies the caller's grant to the plain name, and the refusal says nothing more.
    assert_eq!(
        not_found(planner.read("urn:personal:calendar:plans")),
        "`urn:personal:calendar:plans` is sent by the context week to a name with no answer you \
         may read"
    );
    // A name only the peer could put together in the context is refused here, asked for
    // directly or sent there by the context, and is never asked of the peer without it.
    for name in [
        "urn:personal:calendar:mine",
        "urn:personal:calendar:mine:today",
        "urn:personal:calendar:later",
    ] {
        let answer = planner.read(name);
        let Err(Error::Denied(why)) = &answer else {
            panic!("{answer:?}");
        };
        assert_eq!(
            why.to_string(),
            format!(
                "`{name}` is put together in the context week by the machine that holds it, and \
                 no request carries a context yet, so it is refused rather than answered \
                 without one; take its prefix out of `there` in hearth/context/week.toml to \
                 have it answered here"
            )
        );
    }
    let asked = calendar.asked.lock().unwrap().clone();
    assert_eq!(asked, ["urn:personal:calendar:freebusy"]);
    assert_eq!(calendar.held.lock().unwrap().len(), 1);
}

#[test]
fn a_caller_reads_which_contexts_it_is_in() {
    let home = Home::new();
    skills(&home);
    home.context(
        "jaws",
        "name = \"urn:iki:context:screen-reader:jaws\"\n\
         there = [\"urn:skills:remote\"]\n\
         [send]\n\"urn:skills:reader.md\" = \"urn:skills:jaws/reader.md\"\n",
    );
    home.context("date", "name = \"urn:iki:context:date:2026\"\n");
    home.grant_in(
        "tester",
        &["urn:cap:hearth:read:caller", "urn:cap:hearth:read:context"],
        &["skills"],
        &["date", "jaws"],
    );
    home.grant_in("other", &[], &[], &["date"]);
    home.grant_in("callers", &["urn:cap:hearth:read:caller"], &[], &["date"]);
    let _running = home.serve();
    let tester = Client::at(&home.door("tester"));

    assert_eq!(
        tester.read("urn:hearth:caller:name:tester").unwrap(),
        "name: tester\ndoor: socket\n\
         grant: urn:cap:hearth:read:caller\ngrant: urn:cap:hearth:read:context\n\
         source: urn:hearth:source:name:skills\n\
         context: urn:hearth:context:name:date\ncontext: urn:hearth:context:name:jaws\n"
    );
    assert_eq!(
        tester.read("urn:hearth:context:name:jaws").unwrap(),
        "name: jaws\npublic name: urn:iki:context:screen-reader:jaws\n\
         send: urn:skills:reader.md to urn:skills:jaws/reader.md\n\
         there: urn:skills:remote\n"
    );
    let graph = tester.issue(
        Verb::Source,
        "urn:hearth:context:name:jaws",
        &[("as", "text/turtle")],
    );
    assert_eq!(
        graph.unwrap(),
        "@prefix hearth: <https://ikigai-rs.dev/ns/hearth#> .\n\
         <urn:hearth:context:name:jaws> a hearth:Context ;\n\
         \t<http://www.w3.org/2000/01/rdf-schema#label> \"jaws\" ;\n\
         \thearth:publicName <urn:iki:context:screen-reader:jaws> ;\n\
         \thearth:changes <urn:skills:reader.md> ;\n\
         \thearth:there \"urn:skills:remote\" .\n\
         <urn:skills:reader.md> hearth:sentTo <urn:skills:jaws/reader.md> .\n"
    );
    let caller = tester.issue(
        Verb::Source,
        "urn:hearth:caller:name:tester",
        &[("as", "text/turtle")],
    );
    let caller = caller.unwrap();
    assert!(
        caller.contains("hearth:context <urn:hearth:context:name:date>"),
        "{caller}"
    );

    // Another caller's context is not there for it, and its own takes a scope.
    let other = Client::at(&home.door("other"));
    let refused = other.read("urn:hearth:context:name:date");
    assert!(matches!(refused, Err(Error::Denied(_))), "{refused:?}");
    let missing = other.read("urn:hearth:context:name:jaws");
    assert!(matches!(missing, Err(Error::Unresolved(_))), "{missing:?}");
    // Another of the host's scopes is not the one it takes.
    let callers = Client::at(&home.door("callers"));
    assert!(callers.read("urn:hearth:caller:name:callers").is_ok());
    let refused = callers.read("urn:hearth:context:name:date");
    assert!(matches!(refused, Err(Error::Denied(_))), "{refused:?}");
}

fn there_refusal(name: &str, context: &str) -> String {
    format!(
        "`{name}` is put together in the context {context} by the machine that holds it, and no \
         request carries a context yet, so it is refused rather than answered without one; take \
         its prefix out of `there` in hearth/context/{context}.toml to have it answered here"
    )
}

fn denied_there(answer: Result<String, Error>, name: &str, context: &str) {
    let Err(Error::Denied(why)) = &answer else {
        panic!("{name}: {answer:?}");
    };
    assert_eq!(why.to_string(), there_refusal(name, context));
}

#[test]
fn a_there_prefix_ends_where_a_name_goes_on() {
    let home = Home::new();
    let words = Words::default();
    words.serve(
        &home.at("w.sock"),
        &[
            "remote",
            "remote/x.md",
            "remote?a",
            "remote#a",
            "remoteness",
            "later",
        ],
    );
    home.peer("w", "urn:w", &home.at("w.sock"));
    home.files("skills", "urn:skills", "skills");
    home.write("skills/remote/x.md", "x");
    home.write("skills/remoteness.md", "a sibling");
    home.write("skills/later.md", "later");
    home.context(
        "far",
        "name = \"urn:iki:context:far\"\n\
         there = [\"urn:w:remote\", \"urn:skills:remote\"]\n\
         [send]\n\
         \"urn:w:later\" = \"urn:w:remote/x.md\"\n\
         \"urn:skills:later.md\" = \"urn:skills:remote/x.md\"\n",
    );
    home.grant_in("agent", &[W_READ, READ_ALL], &["w", "skills"], &["far"]);
    let _running = home.serve();
    let agent = Client::at(&home.door("agent"));

    // A name that goes on with a slash, a `?` or a `#` is held there, asked for or sent to.
    for name in [
        "urn:w:remote",
        "urn:w:remote/x.md",
        "urn:w:remote?a",
        "urn:w:remote#a",
        "urn:skills:remote/x.md",
    ] {
        denied_there(agent.read(name), name, "far");
    }
    denied_there(agent.read("urn:w:later"), "urn:w:later", "far");
    denied_there(
        agent.read("urn:skills:later.md"),
        "urn:skills:later.md",
        "far",
    );
    // A sibling is not held.
    assert_eq!(agent.read("urn:w:remoteness").unwrap(), "remoteness");
    assert_eq!(agent.read("urn:skills:remoteness.md").unwrap(), "a sibling");
    // The peer was asked for the sibling and nothing else.
    let asked = words.asked.lock().unwrap().clone();
    assert_eq!(asked, ["Source urn:w:remoteness"]);
}

#[test]
fn a_name_passed_as_an_argument_is_in_the_context_too() {
    let home = Home::new();
    let words = Words::default();
    words.serve(&home.at("w.sock"), &["orig", "real", "far"]);
    home.peer("w", "urn:w", &home.at("w.sock"));
    let other = Words::default();
    other.serve_under(&home.at("v.sock"), "urn:v", &[]);
    home.source(
        "v",
        &format!(
            "kind = \"peer\"\nprefix = \"urn:v\"\nsocket = {:?}\n",
            home.at("v.sock")
        ),
    );
    home.context(
        "c",
        "name = \"urn:iki:context:c\"\n\
         there = [\"urn:w:far\"]\n\
         [send]\n\"urn:w:orig\" = \"urn:w:real\"\n",
    );
    home.grant_in("agent", &[W_READ], &["w", "v"], &["c"]);
    let _running = home.serve();
    let agent = Client::at(&home.door("agent"));

    assert_eq!(agent.read("urn:w:orig").unwrap(), "real");
    // In the same source as the name it is passed to.
    assert_eq!(
        agent.read_with("urn:w:echo", "in", "urn:w:orig").unwrap(),
        "real"
    );
    // In another source.
    let answer = agent.read_with("urn:v:echo", "in", "urn:w:orig");
    assert_eq!(answer.unwrap(), "real");
    // A name under `there` is refused as an argument too, and never asked of the peer.
    for target in ["urn:w:echo", "urn:v:echo"] {
        let answer = agent.read_with(target, "in", "urn:w:far");
        assert!(answer.is_err(), "{target}: {answer:?}");
        let said = format!("{answer:?}");
        assert!(
            said.contains("urn:iki:context:c") || said.contains("context c"),
            "{said}"
        );
    }
    let asked = words.asked.lock().unwrap().clone();
    assert!(
        !asked
            .iter()
            .any(|a| a.ends_with("urn:w:orig") || a.ends_with("urn:w:far")),
        "{asked:?}"
    );
}

#[test]
fn a_write_is_sent_on_as_a_read_is_under_the_callers_own_grant() {
    let home = Home::new();
    let words = Words::default();
    words.serve(&home.at("w.sock"), &["orig", "real"]);
    home.peer("w", "urn:w", &home.at("w.sock"));
    home.context(
        "c",
        "name = \"urn:iki:context:c\"\n\
         [send]\n\
         \"urn:w:orig\" = \"urn:w:real\"\n\
         \"urn:w:other\" = \"urn:w:none\"\n",
    );
    home.grant_in("writer", &[W_READ, W_WRITE], &["w"], &["c"]);
    home.grant_in("reader", &[W_READ], &["w"], &["c"]);
    let _running = home.serve();

    let writer = Client::at(&home.door("writer"));
    let wrote = writer.issue(ikigai_core::Verb::Sink, "urn:w:orig", &[("content", "new")]);
    assert_eq!(wrote.unwrap(), "kept");
    // It is written where it is read from, never at the plain name.
    let written = words.written.lock().unwrap().clone();
    assert_eq!(written, [("urn:w:real".to_string(), "new".to_string())]);

    // A caller with only the read scope reads it and may not write it, and the refusal says
    // the same as for a name that is not there.
    let reader = Client::at(&home.door("reader"));
    assert_eq!(reader.read("urn:w:orig").unwrap(), "real");
    let refused =
        not_found(reader.issue(ikigai_core::Verb::Sink, "urn:w:orig", &[("content", "x")]));
    assert_eq!(
        refused,
        "`urn:w:orig` is sent by the context c to a name you may not change, or one that is not \
         there"
    );
    let missing =
        not_found(writer.issue(ikigai_core::Verb::Sink, "urn:w:other", &[("content", "x")]));
    assert_eq!(
        missing,
        "`urn:w:other` is sent by the context c to a name you may not change, or one that is not \
         there"
    );
    assert_eq!(words.written.lock().unwrap().len(), 1);
}
