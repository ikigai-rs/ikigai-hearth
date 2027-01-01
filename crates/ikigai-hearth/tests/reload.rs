//! Declarations read again while the host runs: the next answer is the new one, on a connection
//! already open too; a wrong file keeps the last good state, and `check` and the status say so.

mod common;

use std::time::{Duration, Instant};

use common::{Client, Home};
use ikigai_core::Error;

const READ_ALL: &str = "urn:cap:fs:read:.";
const STATUS: &str = "urn:cap:hearth:read:status";
const READER: &str = "urn:skills:reader.md";

/// Long enough for several polls, which come once a second.
const WAIT: Duration = Duration::from_secs(10);

fn skills(home: &Home) {
    home.files("skills", "urn:skills", "skills");
    home.write("skills/reader.md", "any reader");
    home.write("skills/jaws/reader.md", "jaws");
    home.write("skills/2026/jaws/reader.md", "jaws in 2026");
}

fn jaws(home: &Home, to: &str) {
    home.context(
        "jaws",
        &format!(
            "name = \"urn:iki:context:screen-reader:jaws\"\n\
             [send]\n\"{READER}\" = \"{to}\"\n"
        ),
    );
}

/// Asks until `done` holds, and fails if it does not within [`WAIT`].
fn until<T: std::fmt::Debug>(mut ask: impl FnMut() -> T, done: impl Fn(&T) -> bool) -> T {
    let started = Instant::now();
    loop {
        let answer = ask();
        if done(&answer) {
            return answer;
        }
        assert!(started.elapsed() < WAIT, "still {answer:?}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Lets a few polls pass, for what must not change.
fn after_polls() {
    std::thread::sleep(Duration::from_millis(2_500));
}

/// Whether `answer` is what a name nobody declared gets: not there, and nothing more.
fn not_found(answer: &Result<String, Error>) -> bool {
    matches!(answer, Err(Error::NotFound(_) | Error::Unresolved(_)))
}

#[test]
fn an_edited_context_changes_the_next_answer_on_an_open_connection() {
    let home = Home::new();
    skills(&home);
    jaws(&home, "urn:skills:jaws/reader.md");
    home.grant_in("windows", &[READ_ALL], &["skills"], &["jaws"]);
    home.grant("plain", &[READ_ALL], &["skills"]);
    let _running = home.serve();
    let windows = Client::at(&home.door("windows"));
    let plain = Client::at(&home.door("plain"));
    assert_eq!(windows.read(READER).unwrap(), "jaws");

    jaws(&home, "urn:skills:2026/jaws/reader.md");
    let answer = until(
        || windows.read(READER),
        |a| a.as_deref() == Ok("jaws in 2026"),
    );
    assert_eq!(answer.unwrap(), "jaws in 2026");
    // Another caller's answer is its own still.
    assert_eq!(plain.read(READER).unwrap(), "any reader");
    // A new connection gets the new answer as well.
    let again = Client::at(&home.door("windows"));
    assert_eq!(again.read(READER).unwrap(), "jaws in 2026");
}

#[test]
fn a_wrong_file_keeps_the_last_good_state_and_check_and_the_status_say_so() {
    let home = Home::new();
    skills(&home);
    jaws(&home, "urn:skills:jaws/reader.md");
    home.grant_in("windows", &[READ_ALL, STATUS], &["skills"], &["jaws"]);
    let running = home.serve();
    let windows = Client::at(&home.door("windows"));
    let status = || windows.read("urn:hearth:status:source:skills").unwrap();
    assert!(
        status().ends_with("\ndeclarations current: yes\n"),
        "{}",
        status()
    );

    // A key nobody knows: the file is wrong, and the last good context is answered.
    home.context(
        "jaws",
        &format!(
            "name = \"urn:iki:context:screen-reader:jaws\"\ncolour = \"red\"\n\
             [send]\n\"{READER}\" = \"urn:skills:2026/jaws/reader.md\"\n"
        ),
    );
    let said = until(status, |s| s.contains("declarations current: no"));
    let (before, since) = said
        .split_once("\ndeclarations current: no\ndeclarations wrong since: ")
        .unwrap();
    assert!(before.starts_with("source: urn:hearth:source:name:skills\nanswers: yes\n"));
    assert!(
        since.trim_end().parse::<jiff::Timestamp>().is_ok(),
        "{since}"
    );
    // Which file is wrong is not said: it could be the file of a source this caller does not list.
    assert!(!said.contains("jaws"), "{said}");
    assert_eq!(windows.read(READER).unwrap(), "jaws");
    // The time is when it was first found wrong, not the latest poll.
    after_polls();
    assert!(status().ends_with(since), "{}", status());

    let output = home.run(&["check"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let checked = home.said(&output.stdout);
    assert!(checked.contains("hearth/context/jaws.toml"), "{checked}");
    assert!(
        checked.ends_with(
            "A running ikigai-hearth keeps answering with the declarations it last read without a \
             problem, until these are fixed.\n"
        ),
        "{checked}"
    );

    // Fixed, the file is read, and the status says so.
    jaws(&home, "urn:skills:2026/jaws/reader.md");
    let _ = until(status, |s| s.ends_with("\ndeclarations current: yes\n"));
    assert_eq!(windows.read(READER).unwrap(), "jaws in 2026");

    // `serve` said each once: the problem when it was found, and when it was fixed.
    let later = until(|| running.later(), |said| said.contains("right again"));
    assert_eq!(
        later,
        "The declarations have 1 problem to fix; the last good ones are answered until then. \
         ikigai-hearth check says the same.\n\
         hearth/context/jaws.toml: `colour` is not a key of a context; use name, send or \
         there.\n\
         The declarations are right again, and answered.\n"
    );
}

#[test]
fn a_caller_without_the_scope_is_refused_the_status_after_a_reload_too() {
    let home = Home::new();
    skills(&home);
    jaws(&home, "urn:skills:jaws/reader.md");
    home.grant_in("windows", &[READ_ALL], &["skills"], &["jaws"]);
    let _running = home.serve();
    let windows = Client::at(&home.door("windows"));
    let refused = windows.read("urn:hearth:status:source:skills");
    assert!(matches!(refused, Err(Error::Denied(_))), "{refused:?}");

    jaws(&home, "urn:skills:2026/jaws/reader.md");
    let _ = until(
        || windows.read(READER),
        |a| a.as_deref() == Ok("jaws in 2026"),
    );
    let refused = windows.read("urn:hearth:status:source:skills");
    assert!(matches!(refused, Err(Error::Denied(_))), "{refused:?}");
}

#[test]
fn a_source_added_for_another_caller_is_never_seen() {
    let home = Home::new();
    skills(&home);
    home.files("photos", "urn:photos", "photos");
    home.write("photos/b.txt", "b");
    let hearth = ["urn:cap:hearth:read:source", STATUS];
    let grant = [READ_ALL, hearth[0], hearth[1]];
    home.grant("agent", &grant, &["skills"]);
    home.grant("other", &grant, &["skills"]);
    let _running = home.serve();
    let agent = Client::at(&home.door("agent"));
    let other = Client::at(&home.door("other"));
    let listed = agent.listing();

    // A source added, and listed by the other caller only.
    home.files("albums", "urn:albums", "albums");
    home.write("albums/c.txt", "c");
    home.grant("other", &grant, &["skills", "albums"]);
    let _ = until(|| other.read("urn:albums:c.txt"), |a| a.is_ok());

    for name in [
        "urn:albums:c.txt",
        "urn:hearth:source:name:albums",
        "urn:hearth:status:source:albums",
        "urn:photos:b.txt",
    ] {
        let answer = agent.read(name);
        assert!(not_found(&answer), "{name}: {answer:?}");
        // In the words a name nobody declared gets.
        let nobody = agent.read(&name.replace("albums", "nobody").replace("photos", "nobody"));
        let shown = format!("{answer:?}")
            .replace("albums", "nobody")
            .replace("photos", "nobody");
        assert_eq!(shown, format!("{nobody:?}"), "{name}");
    }
    assert_eq!(agent.listing(), listed);
}

#[test]
fn a_caller_whose_grant_changed_is_answered_nothing_until_a_restart() {
    let home = Home::new();
    skills(&home);
    home.grant("agent", &["urn:cap:fs:read:jaws"], &["skills"]);
    home.grant("keeper", &[READ_ALL], &["skills"]);
    let running = home.serve();
    let agent = Client::at(&home.door("agent"));
    assert_eq!(agent.read("urn:skills:jaws/reader.md").unwrap(), "jaws");
    assert!(matches!(agent.read(READER), Err(Error::Denied(_))));

    // Widened on disk: its door holds the grant it was opened with, so it gets nothing, neither
    // what the old grant allowed nor what the new one does.
    home.grant("agent", &[READ_ALL], &["skills"]);
    let _ = until(|| agent.read("urn:skills:jaws/reader.md"), not_found);
    assert!(not_found(&agent.read(READER)));
    assert!(agent.listing().is_empty(), "{:?}", agent.listing());
    let said = until(|| running.later(), |said| !said.is_empty());
    assert_eq!(
        said,
        "hearth/caller/agent.toml: its grant changed; it is answered nothing until ikigai-hearth \
         is restarted.\n"
    );
    // A caller that did not change is answered as before.
    let keeper = Client::at(&home.door("keeper"));
    assert_eq!(keeper.read(READER).unwrap(), "any reader");

    // Narrowed the same way.
    home.grant("keeper", &["urn:cap:fs:read:jaws"], &["skills"]);
    let _ = until(|| keeper.read("urn:skills:jaws/reader.md"), not_found);

    // A restart opens the door with the new grant.
    drop(running);
    let _running = home.serve();
    let agent = Client::at(&home.door("agent"));
    assert_eq!(agent.read(READER).unwrap(), "any reader");
    let keeper = Client::at(&home.door("keeper"));
    assert!(matches!(keeper.read(READER), Err(Error::Denied(_))));
}

#[test]
fn a_caller_taken_away_is_answered_nothing_and_one_added_waits_for_a_restart() {
    let home = Home::new();
    skills(&home);
    home.grant("agent", &[READ_ALL], &["skills"]);
    home.grant("keeper", &[READ_ALL], &["skills"]);
    let running = home.serve();
    let agent = Client::at(&home.door("agent"));
    assert_eq!(agent.read(READER).unwrap(), "any reader");

    std::fs::remove_file(home.at("config/hearth/caller/agent.toml")).unwrap();
    home.grant("newcomer", &[READ_ALL], &["skills"]);
    let _ = until(|| agent.read(READER), not_found);
    assert!(!home.door("newcomer").exists());
    let later = until(|| running.later(), |said| !said.is_empty());
    assert_eq!(
        later,
        "hearth/caller/agent.toml: it was taken away; it is answered nothing until ikigai-hearth \
         is restarted, which removes its door.\n\
         hearth/caller/newcomer.toml: it gets its door when ikigai-hearth is restarted.\n"
    );
}
