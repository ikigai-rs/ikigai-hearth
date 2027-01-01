//! A peer that freezes, a peer that answers with terminal commands, and a declaration that is not
//! an ordinary file.

mod common;

use std::io::{Read, Write};
use std::os::unix::fs::symlink;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use common::{Client, Home};
use ikigai_core::{Error, Verb};

const READ_ALL: &str = "urn:cap:fs:read:.";

fn signal(what: &str, process: u32) {
    let sent = Command::new("kill")
        .args([what, &process.to_string()])
        .status();
    assert!(sent.unwrap().success());
}

/// A peer that stops without closing its connections, as one on a sleeping machine does behind a
/// forwarded socket. The connection this host kept open to it still looks open.
#[test]
fn a_peer_that_freezes_after_it_was_used_is_down_within_a_second() {
    let (far, near) = (Home::new(), Home::new());
    far.files("notes", "urn:notes", "notes");
    far.write("notes/a.md", "a");
    far.grant("near", &[READ_ALL], &["notes"]);
    near.peer("notes", "urn:notes", &far.door("near"));
    near.grant("agent", &[READ_ALL], &["notes"]);
    let peer = far.serve();
    let _running = near.serve();
    let agent = Client::at(&near.door("agent"));
    assert_eq!(agent.read("urn:notes:a.md").unwrap(), "a");

    std::thread::sleep(Duration::from_millis(1500));
    signal("-STOP", peer.process());
    let (tell, told) = std::sync::mpsc::channel();
    let door = near.door("agent");
    std::thread::spawn(move || {
        let asked = Instant::now();
        let answer = Client::at(&door).read("urn:notes:a.md");
        let _ = tell.send((answer, asked.elapsed()));
    });
    let answer = told.recv_timeout(Duration::from_secs(5));
    signal("-CONT", peer.process());
    let (answer, took) = answer.expect("the read was still waiting after five seconds");
    assert!(matches!(answer, Err(Error::Unavailable(_))), "{answer:?}");
    assert!(took < Duration::from_secs(1), "{took:?}");
    // One that let us in and said nothing is left alone for five seconds.
    let again = Instant::now();
    while agent.read("urn:notes:a.md").is_err() {
        assert!(again.elapsed() < Duration::from_secs(8), "it is back");
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn frame(stream: &mut UnixStream) -> Option<Vec<u8>> {
    let mut length = [0; 4];
    stream.read_exact(&mut length).ok()?;
    let mut frame = vec![0; u32::from_be_bytes(length) as usize];
    stream.read_exact(&mut frame).ok()?;
    Some(frame)
}

fn answer(stream: &mut UnixStream, frame: &[u8]) {
    let length = u32::try_from(frame.len()).unwrap().to_be_bytes();
    let _ = stream.write_all(&[&length, frame].concat());
}

/// A peer that says hello and then refuses everything in the words `says`.
fn refuses_everything(socket: &Path, says: &'static str) {
    let listener = UnixListener::bind(socket).unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            std::thread::spawn(move || {
                let hello = frame(&mut stream)?;
                answer(&mut stream, &hello);
                while frame(&mut stream).is_some() {
                    // The wire's plain error: its number, the length of the text, the text.
                    let length = u8::try_from(says.len()).unwrap();
                    answer(&mut stream, &[&[3, length], says.as_bytes()].concat());
                }
                Some(())
            });
        }
    });
}

#[test]
fn nothing_a_peer_says_reaches_the_terminal_as_a_command() {
    let home = Home::new();
    refuses_everything(&home.at("peer.sock"), "\u{1b}[2Jgone\nReady: all is well.");
    home.peer("odd", "urn:odd", &home.at("peer.sock"));
    home.grant("agent", &[READ_ALL], &["odd"]);
    let terminal = home.write("terminal", "");
    let printed = || home.said(&std::fs::read(&terminal).unwrap());
    let mut program = home.program(&["serve"]);
    program.stderr(std::fs::File::create(&terminal).unwrap());
    let mut running = program.spawn().unwrap();
    while !printed().contains("Ready: 1 source and 1 caller.") {
        std::thread::sleep(Duration::from_millis(10));
    }
    let agent = Client::at(&home.door("agent"));
    agent.listing();
    let _ = agent.issue(Verb::Meta, "urn:odd:a", &[]);
    let _ = agent.read("urn:odd:a");
    running.kill().unwrap();
    running.wait().unwrap();
    let said = printed();
    assert!(said.contains("gone"), "it said nothing of it: {said}");
    assert!(!said.contains('\u{1b}'), "{said:?}");
    assert!(!said.contains("\nReady: all is well."), "{said:?}");
}

/// What `check` says of a home, or that it was still at it after five seconds.
fn check(home: &Home) -> String {
    let mut program = home.program(&["check"]);
    let mut running = program.stdout(Stdio::piped()).spawn().unwrap();
    let asked = Instant::now();
    while running.try_wait().unwrap().is_none() {
        if asked.elapsed() > Duration::from_secs(5) {
            running.kill().unwrap();
            running.wait().unwrap();
            panic!("check was still reading after five seconds");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let said = home.said(&running.wait_with_output().unwrap().stdout);
    // What every failed check ends with, which these tests do not need to repeat.
    let kept = "A running ikigai-hearth keeps answering with the declarations it last read \
                without a problem, until these are fixed.\n";
    let told = said.strip_suffix(kept).unwrap_or_else(|| panic!("{said}"));
    told.to_string()
}

fn one_source() -> Home {
    let home = Home::new();
    home.files("notes", "urn:notes", "notes");
    home.grant("agent", &[], &["notes"]);
    home
}

#[test]
fn a_declaration_that_is_not_an_ordinary_file_is_refused() {
    let home = one_source();
    let pipe = home.at("config/hearth/source/pipe.toml");
    assert!(Command::new("mkfifo").arg(pipe).status().unwrap().success());
    std::fs::create_dir(home.at("config/hearth/source/folder.toml")).unwrap();
    assert_eq!(
        check(&home),
        "HOME/config/hearth: 2 problems to fix.\n\
         hearth/source/folder.toml: it is not a file; put a text file of this name here, or take it \
         away.\n\
         hearth/source/pipe.toml: it is not a file; put a text file of this name here, or take it \
         away.\n"
    );
}

#[test]
fn a_declaration_too_long_to_be_one_is_refused() {
    let home = one_source();
    let long = home.write("config/hearth/source/long.toml", "");
    let long = std::fs::File::options().write(true).open(long).unwrap();
    long.set_len(300 << 20).unwrap();
    assert_eq!(
        check(&home),
        "HOME/config/hearth: 1 problem to fix.\n\
         hearth/source/long.toml: it is longer than 65536 bytes, which no declaration needs; \
         shorten it or take it away.\n"
    );
}

#[test]
fn a_host_is_not_its_own_peer_through_a_link_either() {
    let home = one_source();
    drop(home.serve());
    symlink(home.at("data"), home.at("other")).unwrap();
    let doors = ["other", "notes/../data"];
    for way in doors {
        let socket = home.at(&format!("{way}/hearth/caller/agent.sock"));
        home.peer("me", "urn:me", &socket);
        assert_eq!(
            check(&home),
            format!(
                "HOME/config/hearth: 1 problem to fix.\n\
                 hearth/source/me.toml: `socket` is \"HOME/{way}/hearth/caller/agent.sock\", one of \
                 this host's own doors; name the socket of another host.\n"
            )
        );
    }
}

/// The row a mount adds for a peer that is down says that it is, whoever reads it.
#[test]
fn the_row_of_a_peer_that_is_down_says_so() {
    let home = Home::new();
    home.peer("gone", "urn:gone", &home.at("nobody.sock"));
    home.grant("agent", &[], &["gone"]);
    let _running = home.serve();
    let agent = Client::at(&home.door("agent"));
    let row = "urn:gone:ikigai:mount-unavailable";
    assert_eq!(agent.listing(), [row]);
    let said = agent.read(row).unwrap();
    assert!(said.contains("the source gone is not answering"), "{said}");
}
