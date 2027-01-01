//! A poll acts only on what two reads in a row agree on, and the time the files were first found wrong does not move. In one process, poll by poll.

mod common;

use common::Home;
use futures::executor::block_on;
use ikigai_core::{Capability, Error, Iri, Request, Verb};
use ikigai_hearth::declare::{self, Declared, Homes};
use ikigai_hearth::host::Host;

const READ_ALL: &str = "urn:cap:fs:read:.";
const STATUS: &str = "urn:cap:hearth:read:status";
const READER: &str = "urn:skills:reader.md";

fn homes(home: &Home) -> Homes {
    Homes {
        config: home.at("config"),
        data: home.at("data"),
        user: None,
    }
}

fn on_disk(home: &Home) -> Result<Declared, Vec<String>> {
    declare::read(&homes(home))
}

fn read(host: &Host, caller: &str, name: &str, scopes: &[&str]) -> Result<String, Error> {
    let request = Request::new(Verb::Source, Iri::parse(name).unwrap());
    let capability = Capability::scoped(scopes.iter().copied());
    let answer = block_on(host.kernel(caller).unwrap().issue(request, &capability))?;
    Ok(String::from_utf8(answer.bytes).unwrap())
}

fn skills(home: &Home) {
    home.files("skills", "urn:skills", "skills");
    home.write("skills/reader.md", "any reader");
    home.write("skills/jaws/reader.md", "jaws");
    home.write("skills/2026/jaws/reader.md", "jaws in 2026");
}

fn jaws(home: &Home) {
    home.context(
        "jaws",
        &format!(
            "name = \"urn:iki:context:screen-reader:jaws\"\n\
             [send]\n\"{READER}\" = \"urn:skills:jaws/reader.md\"\n"
        ),
    );
}

#[test]
fn a_callers_file_gone_for_one_read_changes_nothing_and_says_nothing() {
    let home = Home::new();
    skills(&home);
    home.grant("agent", &[READ_ALL], &["skills"]);
    home.grant("keeper", &[READ_ALL], &["skills"]);
    let host = Host::new(&on_disk(&home).unwrap()).unwrap();
    let at = "2027-01-01T00:00:00Z";
    assert!(host.poll(on_disk(&home), at).is_empty());

    // An editor renames a file over it: for one read, it is not there.
    let file = home.at("config/hearth/caller/agent.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert!(host.poll(on_disk(&home), at).is_empty());
    assert_eq!(
        read(&host, "agent", READER, &[READ_ALL]).unwrap(),
        "any reader"
    );
    std::fs::write(&file, text).unwrap();
    for _ in 0..3 {
        assert!(host.poll(on_disk(&home), at).is_empty());
        assert_eq!(
            read(&host, "agent", READER, &[READ_ALL]).unwrap(),
            "any reader"
        );
    }

    // Gone for two reads in a row, it is gone.
    std::fs::remove_file(&file).unwrap();
    assert!(host.poll(on_disk(&home), at).is_empty());
    assert_eq!(
        host.poll(on_disk(&home), at),
        [
            "hearth/caller/agent.toml: it was taken away; it is answered nothing until \
          ikigai-hearth is restarted, which removes its door."
        ]
    );
    assert!(read(&host, "agent", READER, &[READ_ALL]).is_err());
    assert_eq!(
        read(&host, "keeper", READER, &[READ_ALL]).unwrap(),
        "any reader"
    );
}

#[test]
fn a_file_cut_before_its_context_line_for_one_read_changes_nothing() {
    let home = Home::new();
    skills(&home);
    jaws(&home);
    home.grant_in("windows", &[READ_ALL], &["skills"], &["jaws"]);
    home.grant_in("mac", &[READ_ALL], &["skills"], &["jaws"]);
    let host = Host::new(&on_disk(&home).unwrap()).unwrap();
    let at = "2027-01-01T00:00:00Z";
    assert_eq!(read(&host, "windows", READER, &[READ_ALL]).unwrap(), "jaws");

    // Written part of the way: still a good file, without its context.
    let file = home.at("config/hearth/caller/windows.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    let cut = &text[..text.find("context").unwrap()];
    std::fs::write(&file, cut).unwrap();
    let partial = on_disk(&home);
    assert!(partial.is_ok(), "{partial:?}");
    assert!(host.poll(partial, at).is_empty());
    assert_eq!(read(&host, "windows", READER, &[READ_ALL]).unwrap(), "jaws");

    std::fs::write(&file, &text).unwrap();
    for _ in 0..3 {
        assert!(host.poll(on_disk(&home), at).is_empty());
        assert_eq!(read(&host, "windows", READER, &[READ_ALL]).unwrap(), "jaws");
    }
}

#[test]
fn wrong_since_does_not_move_when_building_fails() {
    let home = Home::new();
    skills(&home);
    home.grant("agent", &[READ_ALL, STATUS], &["skills"]);
    let good = on_disk(&home).unwrap();
    let host = Host::new(&good).unwrap();
    let status = || read(&host, "agent", "urn:hearth:status:source:skills", &[STATUS]).unwrap();
    let first = "2027-01-01T00:00:01Z";
    let later = "2027-01-01T00:00:09Z";

    let wrong: Result<Declared, Vec<String>> = Err(vec!["hearth/caller/agent.toml: wrong.".into()]);
    assert!(host.poll(wrong.clone(), first).is_empty());
    assert_eq!(host.poll(wrong, first).len(), 2);
    assert!(
        status().ends_with(&format!("declarations wrong since: {first}\n")),
        "{}",
        status()
    );

    // Declarations that read well and cannot be built: `declare::read` refuses a caller that
    // lists a source nobody declared, so they are made by hand here.
    let mut unbuilt = good.clone();
    unbuilt
        .callers
        .get_mut("agent")
        .unwrap()
        .source
        .push("nobody".to_string());
    assert!(host.poll(Ok(unbuilt.clone()), later).is_empty());
    let said = host.poll(Ok(unbuilt.clone()), later);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[1].contains("nobody"), "{said:?}");
    assert!(host.poll(Ok(unbuilt), later).is_empty());
    assert!(
        status().ends_with(&format!("declarations wrong since: {first}\n")),
        "{}",
        status()
    );
    assert_eq!(
        read(&host, "agent", READER, &[READ_ALL]).unwrap(),
        "any reader"
    );

    // Right again, it says so.
    assert!(host.poll(Ok(good.clone()), later).is_empty());
    assert_eq!(
        host.poll(Ok(good), later),
        ["The declarations are right again, and answered."]
    );
    assert!(
        status().ends_with("declarations current: yes\n"),
        "{}",
        status()
    );
}
