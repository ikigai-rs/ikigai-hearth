//! The sentences that refuse a declaration, exactly, from the program a person runs.

mod common;

use common::Home;

/// A host with one of each source and a caller, and nothing wrong with it.
fn good() -> Home {
    let home = Home::new();
    home.files("notes", "urn:notes", "notes");
    home.peer(
        "calendar",
        "urn:personal:calendar",
        "/tmp/nobody.sock".as_ref(),
    );
    home.grant("planner", &["urn:cap:fs:read:."], &["notes", "calendar"]);
    home
}

/// What `check` says last when anything is wrong.
const KEPT: &str = "A running ikigai-hearth keeps answering with the declarations it last read \
                    without a problem, until these are fixed.";

/// What `check` says, after its first line, about a host that is good but for `change`.
fn problems(change: impl FnOnce(&Home)) -> Vec<String> {
    let home = good();
    change(&home);
    let output = home.run(&["check"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let said = home.said(&output.stdout);
    let mut lines = said.lines().map(str::to_string);
    let first = lines.next().unwrap();
    let mut problems: Vec<String> = lines.collect();
    assert_eq!(problems.pop().as_deref(), Some(KEPT), "{said}");
    let s = if problems.len() == 1 { "" } else { "s" };
    assert_eq!(
        first,
        format!("HOME/config/hearth: {} problem{s} to fix.", problems.len())
    );
    problems
}

fn one(change: impl FnOnce(&Home)) -> String {
    let problems = problems(change);
    assert_eq!(problems.len(), 1, "{problems:#?}");
    problems.into_iter().next().unwrap()
}

fn source(text: &'static str) -> String {
    one(|home| home.source("notes", text))
}

fn caller(text: &'static str) -> String {
    one(|home| home.caller("planner", text))
}

#[test]
fn check_says_there_is_nothing_to_fix() {
    let home = good();
    let output = home.run(&["check"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        home.said(&output.stdout),
        "HOME/config/hearth: 2 sources and 1 caller. Nothing to fix.\n"
    );
    assert!(!home.at("data").exists(), "check made something");
}

#[test]
fn a_source_is_refused_by_file_key_and_fix() {
    assert_eq!(
        source("kind = \"file\"\nprefix = \"urn:notes\"\ndirectory = \"/tmp\"\ndirecory = \"/\""),
        "hearth/source/notes.toml: `direcory` is not a key of a file source; use kind, prefix, \
         directory or copy."
    );
    assert_eq!(
        source("kind = \"peer\"\nprefix = \"urn:notes\"\nsocket = \"/s\"\npeer = \"office-mac\""),
        "hearth/source/notes.toml: `peer` is not a key of a peer source; use kind, prefix, socket \
         or copy."
    );
    assert_eq!(
        source("kind = \"folder\"\nprefix = \"urn:notes\""),
        "hearth/source/notes.toml: `kind` is \"folder\", which is not a kind of source; use \
         \"file\" or \"peer\"."
    );
    for later in ["repo", "database", "api", "content", "pod"] {
        let text = format!("kind = \"{later}\"\nprefix = \"urn:notes\"");
        assert_eq!(
            one(|home| home.source("notes", &text)),
            format!(
                "hearth/source/notes.toml: `kind` is \"{later}\", which is not built yet; use \
                 \"file\" or \"peer\"."
            )
        );
    }
    assert_eq!(
        source("prefix = \"urn:notes\""),
        "hearth/source/notes.toml: `kind` is missing; add it, such as kind = \"file\"."
    );
    assert_eq!(
        source("kind = \"file\"\nprefix = 3\ndirectory = \"/tmp\""),
        "hearth/source/notes.toml: `prefix` must be text in quotes, such as prefix = \"urn:notes\"."
    );
    assert_eq!(
        source("kind = \"file\"\nprefix = \"urn:notes\"\ndirectory = \"\""),
        "hearth/source/notes.toml: `directory` is empty; write one, such as directory = \
         \"~/notes\"."
    );
    assert_eq!(
        source("kind = \"file\"\nprefix = \"urn:notes\"\ndirectory = \"notes\""),
        "hearth/source/notes.toml: `directory` is \"notes\", which depends on where the host is \
         started; begin it with / or ~/."
    );
    assert_eq!(
        source("kind = \"file\"\nprefix = \"urn:notes\"\ndirectory = \"/tmp/not-there-at-all\""),
        "hearth/source/notes.toml: `directory` is \"/tmp/not-there-at-all\", which does not exist; \
         name a directory that is there."
    );
    assert_eq!(
        source("kind = \"file\"\nprefix = \"urn:notes\"\ndirectory = \"/etc/hosts\""),
        "hearth/source/notes.toml: `directory` is \"/etc/hosts\", which is not a directory; name a \
         directory that is there."
    );
}

#[test]
fn only_the_copy_rule_never_is_built() {
    let with = |rule: &str| {
        let text = format!(
            "kind = \"file\"\nprefix = \"urn:notes\"\ndirectory = \"/tmp\"\ncopy = \"{rule}\""
        );
        one(|home| home.source("notes", &text))
    };
    for later in ["forever", "until-told", "ask", "up-to"] {
        assert_eq!(
            with(later),
            format!(
                "hearth/source/notes.toml: `copy` is \"{later}\", which is not built yet; use \
                 \"never\", the only rule built so far."
            )
        );
    }
    assert_eq!(
        with("always"),
        "hearth/source/notes.toml: `copy` is \"always\", which is not a copy rule; use \"never\", \
         the only rule built so far."
    );
    let home = good();
    home.source(
        "notes",
        "kind = \"file\"\nprefix = \"urn:notes\"\ndirectory = \"/tmp\"\ncopy = \"never\"",
    );
    assert!(home.run(&["check"]).status.success());
}

#[test]
fn a_prefix_is_a_name_of_its_own() {
    let with = |prefix: &str| {
        let text = format!("kind = \"file\"\nprefix = \"{prefix}\"\ndirectory = \"/tmp\"");
        one(|home| home.source("notes", &text))
    };
    assert_eq!(
        with("urn:notes:"),
        "hearth/source/notes.toml: `prefix` is \"urn:notes:\", which ends in a colon; write \
         \"urn:notes\"."
    );
    for not_one in [
        "notes",
        "urn",
        "urn::notes",
        "urn:my notes",
        "https://example.com",
        "urn:{a}",
    ] {
        assert_eq!(
            with(not_one),
            format!(
                "hearth/source/notes.toml: `prefix` is \"{not_one}\", which is not a name; write \
                 urn: and then letters, digits and colons, such as \"urn:notes\"."
            )
        );
    }
    for ours in ["urn:hearth", "urn:hearth:source"] {
        assert_eq!(
            with(ours),
            format!(
                "hearth/source/notes.toml: `prefix` is \"{ours}\", and urn:hearth holds this \
                 host's own names; choose another, such as \"urn:notes\"."
            )
        );
    }
    assert_eq!(
        with("urn:kernel:catalog"),
        "hearth/source/notes.toml: `prefix` is \"urn:kernel:catalog\", and urn:kernel holds the \
         kernel's own names; choose another, such as \"urn:notes\"."
    );
    assert_eq!(
        with("urn:personal:calendar:work"),
        "hearth/source/notes.toml: `prefix` is \"urn:personal:calendar:work\", which overlaps \
         \"urn:personal:calendar\" in hearth/source/calendar.toml; give one of them another prefix."
    );
    // The same letters, and another name.
    let home = good();
    home.files("notes", "urn:personal:calendars", "notes");
    assert!(home.run(&["check"]).status.success());
}

#[test]
fn a_caller_is_refused_by_file_key_and_fix() {
    let line = |grant: &str, source: &str| {
        let text = format!("door = \"socket\"\ngrant = {grant}\nsource = {source}");
        one(|home| home.caller("planner", &text))
    };
    assert_eq!(
        caller("door = \"socket\"\ngrant = []\nsource = []\ntool = []"),
        "hearth/caller/planner.toml: `tool` is not a key of a caller; use door, grant, source or \
         context."
    );
    assert_eq!(
        caller("door = \"quic\"\ngrant = []\nsource = []"),
        "hearth/caller/planner.toml: `door` is \"quic\", which is not built yet; use \"socket\"."
    );
    assert_eq!(
        caller("door = \"window\"\ngrant = []\nsource = []"),
        "hearth/caller/planner.toml: `door` is \"window\", which is not a door; use \"socket\"."
    );
    assert_eq!(
        caller("door = \"socket\"\nsource = []"),
        "hearth/caller/planner.toml: `grant` is missing; add it, such as grant = \
         [\"urn:cap:fs:read:.\"]."
    );
    assert_eq!(
        line("\"urn:cap:fs:read:.\"", "[]"),
        "hearth/caller/planner.toml: `grant` must be a list of texts in quotes, such as grant = \
         [\"urn:cap:fs:read:.\"]."
    );
    assert_eq!(
        line("[]", "[\"notes\", \"photos\"]"),
        "hearth/caller/planner.toml: `source` lists \"photos\", which nobody declared; add \
         hearth/source/photos.toml or take \"photos\" out."
    );
    assert_eq!(
        line("[]", "[\"notes\", \"notes\"]"),
        "hearth/caller/planner.toml: `source` lists \"notes\" more than once; keep one of them."
    );
    for not_one in ["fs:read", "urn:cap:", "urn:cap:fs:read:", "urn:cap:fs read"] {
        assert_eq!(
            line(&format!("[\"{not_one}\"]"), "[]"),
            format!(
                "hearth/caller/planner.toml: `grant` lists \"{not_one}\", which is not a scope; \
                 write one whole, such as \"urn:cap:fs:read:.\"."
            )
        );
    }
    assert_eq!(
        line("[\"urn:cap:*\"]", "[]"),
        "hearth/caller/planner.toml: `grant` lists \"urn:cap:*\", and a grant names each scope; \
         write the ones you mean in place of the star."
    );
    assert_eq!(
        line("[\"urn:cap:principal:urn:hearth:caller:name:other\"]", "[]"),
        "hearth/caller/planner.toml: `grant` lists \
         \"urn:cap:principal:urn:hearth:caller:name:other\", and only the door says who a caller \
         is; take it out."
    );
}

#[test]
fn a_file_in_the_wrong_place_or_with_the_wrong_name_is_refused() {
    let text = "kind = \"file\"\nprefix = \"urn:more\"\ndirectory = \"/tmp\"";
    assert_eq!(
        one(|home| home.source("My Notes", text)),
        "hearth/source/My Notes.toml: `My Notes` is not a name; rename the file with lowercase \
         letters, digits and single hyphens, such as source-1.toml."
    );
    assert_eq!(
        one(|home| drop(home.write("config/hearth/source/more.tml", text))),
        "hearth/source/more.tml: a declaration is a file ending in .toml; rename it or take it \
         away."
    );
    assert_eq!(
        one(|home| drop(home.write("config/hearth/sources/more.toml", text))),
        "hearth/sources: nothing reads this; move it into hearth/source, hearth/context or \
         hearth/caller, or take it away."
    );
    // What an editor and a file manager leave behind is not a declaration.
    let home = good();
    for left in [
        ".DS_Store",
        "notes.toml~",
        "#notes.toml#",
        ".notes.toml.swp",
    ] {
        home.write(&format!("config/hearth/source/{left}"), "");
    }
    assert!(home.run(&["check"]).status.success());
}

#[test]
fn a_file_that_is_not_toml_names_its_line() {
    let said = source("kind = \"file\"\nprefix = urn:notes\n");
    assert!(
        said.starts_with("hearth/source/notes.toml: line 2 is not TOML ("),
        "{said}"
    );
    assert!(said.ends_with("); correct it."), "{said}");
    let twice = source("kind = \"file\"\nkind = \"peer\"\n");
    assert_eq!(
        twice,
        "hearth/source/notes.toml: line 2 is not TOML (duplicate key); correct it."
    );
}

#[test]
fn nothing_a_file_holds_reaches_the_terminal_as_a_command() {
    assert_eq!(
        source("kind = \"\\u001b[2Jfile\"\nprefix = \"urn:notes\""),
        "hearth/source/notes.toml: `kind` is \"\\u{1b}[2Jfile\", which is not a kind of source; \
         use \"file\" or \"peer\"."
    );
}

#[test]
fn a_socket_path_the_system_cannot_hold_is_refused() {
    let long = "a".repeat(100);
    let said = one(|home| home.grant(&long, &[], &[]));
    let start = format!("hearth/caller/{long}.toml: `door` needs the socket HOME/data/hearth/caller/{long}.sock, which is ");
    assert!(said.starts_with(&start), "{said}");
    let limit = ikigai_hearth::declare::SOCKET_PATH_MAX;
    assert!(
        said.ends_with(&format!(
            " bytes long, and a Unix socket's path holds {limit}; rename the caller or use a \
             shorter data home."
        )),
        "{said}"
    );
    let text = format!(
        "kind = \"peer\"\nprefix = \"urn:notes\"\nsocket = \"/{}\"",
        "a".repeat(120)
    );
    assert_eq!(
        one(|home| home.source("notes", &text)),
        format!(
            "hearth/source/notes.toml: `socket` is 121 bytes long, and a Unix socket's path holds \
             {limit}; use a shorter path."
        )
    );
}

#[test]
fn a_host_is_not_its_own_peer() {
    assert_eq!(
        one(|home| home.peer("notes", "urn:notes", &home.door("planner"))),
        "hearth/source/notes.toml: `socket` is \"HOME/data/hearth/caller/planner.sock\", one of \
         this host's own doors; name the socket of another host."
    );
}

#[test]
fn a_host_with_nobody_to_serve_does_not_start() {
    let home = Home::new();
    let nobody = "hearth/caller: no caller is declared, so there is nobody to serve; add a file \
                  such as hearth/caller/agent.toml.\n";
    let output = home.run(&["serve"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(home.said(&output.stderr), nobody);
}

#[test]
fn check_reports_everything_at_once_and_serve_refuses_the_same() {
    let wrong = |home: &Home| {
        home.source(
            "notes",
            "kind = \"file\"\nprefix = \"notes\"\nroot = \"/tmp\"",
        );
        home.grant("planner", &["read"], &["photos"]);
    };
    let expected = [
        "hearth/source/notes.toml: `prefix` is \"notes\", which is not a name; write urn: and then \
         letters, digits and colons, such as \"urn:notes\".",
        "hearth/source/notes.toml: `root` is not a key of a file source; use kind, prefix, \
         directory or copy.",
        "hearth/source/notes.toml: `directory` is missing; add it, such as directory = \"~/notes\".",
        "hearth/caller/planner.toml: `grant` lists \"read\", which is not a scope; write one \
         whole, such as \"urn:cap:fs:read:.\".",
        "hearth/caller/planner.toml: `source` lists \"photos\", which nobody declared; add \
         hearth/source/photos.toml or take \"photos\" out.",
    ];
    assert_eq!(problems(wrong), expected);
    let home = good();
    wrong(&home);
    let output = home.run(&["serve"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(home.said(&output.stderr), expected.join("\n") + "\n");
    assert!(!home.at("data").exists(), "it began to start");
}

#[test]
fn the_command_line_says_what_it_takes() {
    let home = Home::new();
    let usage = |words: &[&str]| {
        let output = home.run(words);
        assert_eq!(output.status.code(), Some(2));
        home.said(&output.stderr)
    };
    let more = " Run ikigai-hearth --help to see how it is used.\n";
    assert_eq!(usage(&[]), format!("Give a command: serve or check.{more}"));
    assert_eq!(
        usage(&["start"]),
        format!("`start` is not a command or an option.{more}")
    );
    assert_eq!(
        usage(&["check", "serve"]),
        format!("Give one command.{more}")
    );
    assert_eq!(
        usage(&["--data-home", "/tmp", "check"]),
        format!("--data-home was given twice.{more}")
    );
    let output = home.run(&["--help"]);
    assert!(output.status.success());
    let help = home.said(&output.stdout);
    assert!(help.contains("Usage: ikigai-hearth"), "{help}");
    assert!(
        help.lines().all(|line| line.chars().count() <= 80),
        "{help}"
    );
}

/// `good()`, with the planner in the context `jaws`, written as `text`.
fn context(text: &str) -> Vec<String> {
    problems(|home| {
        home.context("jaws", text);
        home.grant_in("planner", &["urn:cap:fs:read:."], &["notes"], &["jaws"]);
    })
}

#[test]
fn a_context_is_refused_by_file_key_and_fix() {
    let home = good();
    home.context(
        "jaws",
        "name = \"urn:iki:context:screen-reader:jaws\"\nthere = [\"urn:skills\"]\n\
         [send]\n\"urn:notes:a\" = \"urn:notes:b\"\n",
    );
    home.grant_in("planner", &[], &["notes"], &["jaws"]);
    let output = home.run(&["check"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");

    assert_eq!(
        one(|home| home.context("jaws", "name = \"urn:iki:context:jaws\"\n")),
        "hearth/context/jaws.toml: no caller is in this context; add \"jaws\" to `context` in a \
         caller, or take the file away."
    );
    // A caller's file with another problem says nothing about which contexts it is in, and
    // the context is not reported for it.
    assert_eq!(
        one(|home| {
            home.context("jaws", "name = \"urn:iki:context:jaws\"\n");
            home.caller(
                "planner",
                "door = \"mcp\"\ngrant = []\nsource = [\"notes\"]\ncontext = [\"jaws\"]\n",
            );
        }),
        "hearth/caller/planner.toml: `door` is \"mcp\", which is not built yet; use \"socket\"."
    );
    assert_eq!(
        one(|home| home.grant_in("planner", &[], &["notes"], &["jaws"])),
        "hearth/caller/planner.toml: `context` lists \"jaws\", which nobody declared; add \
         hearth/context/jaws.toml or take \"jaws\" out."
    );
    assert_eq!(
        context("name = \"urn:iki:context:jaws\"\n[send]\n\"urn:notes:a\" = \"urn:notes:a\"\n"),
        [
            "hearth/context/jaws.toml: `send` sends \"urn:notes:a\" to itself, which changes \
          nothing; take it out."
        ]
    );
    assert_eq!(
        context("name = \"urn:iki:context:jaws\"\nalias = {}\n"),
        ["hearth/context/jaws.toml: `alias` is not a key of a context; use name, send or there."]
    );
    assert_eq!(
        context("[send]\n"),
        [
            "hearth/context/jaws.toml: `name` is missing; add it, such as name = \
          \"urn:iki:context:screen-reader:jaws\"."
        ]
    );
    assert_eq!(
        context("name = \"jaws\"\n"),
        ["hearth/context/jaws.toml: `name` has \"jaws\", which is not a name; write urn: and then \
          the rest, such as name = \"urn:iki:context:screen-reader:jaws\"."]
    );
    assert_eq!(
        context("name = \"urn:iki:context:jaws\"\nsend = [\"urn:notes:a\"]\n"),
        [
            "hearth/context/jaws.toml: `send` must be a table of names, such as [send] \
          \"urn:skills:reader\" = \"urn:skills:reader:jaws\"."
        ]
    );
    assert_eq!(
        context("name = \"urn:iki:context:jaws\"\n[send]\n\"urn:notes:a\" = 1\n"),
        ["hearth/context/jaws.toml: `send` gives \"urn:notes:a\" something other than a name in \
          quotes; write one, such as [send] \"urn:skills:reader\" = \"urn:skills:reader:jaws\"."]
    );
    assert_eq!(
        context(
            "name = \"urn:iki:context:jaws\"\n[send]\n\
             \"urn:hearth:caller:name:planner\" = \"urn:notes:a\"\n"
        ),
        [
            "hearth/context/jaws.toml: `send` has \"urn:hearth:caller:name:planner\", and \
          urn:hearth holds this host's own names, which no context changes; take it out."
        ]
    );
    assert_eq!(
        context("name = \"urn:iki:context:jaws\"\nthere = [\"urn:notes:\"]\n"),
        [
            "hearth/context/jaws.toml: `there` has \"urn:notes:\", which ends in a colon; write \
          \"urn:notes\"."
        ]
    );
    assert_eq!(
        problems(|home| {
            home.context("jaws", "name = \"urn:iki:context:reader\"\n");
            home.context("nvda", "name = \"urn:iki:context:reader\"\n");
            home.grant_in("planner", &[], &["notes"], &["jaws", "nvda"]);
        }),
        [
            "hearth/context/nvda.toml: `name` is \"urn:iki:context:reader\", which \
          hearth/context/jaws.toml has too; give one of them another name."
        ]
    );
    // A terminal command in a context's name is spelled out.
    assert_eq!(
        context("name = \"urn:iki:\\u001b[2J\"\n"),
        ["hearth/context/jaws.toml: `name` has \"urn:iki:\\u{1b}[2J\", which is not a name; write \
          urn: and then the rest, such as name = \"urn:iki:context:screen-reader:jaws\"."]
    );
    // Each alone is good; together they go round.
    assert_eq!(
        problems(|home| {
            home.context(
                "jaws",
                "name = \"urn:iki:context:jaws\"\n[send]\n\"urn:notes:a\" = \"urn:notes:b\"\n",
            );
            home.context(
                "date",
                "name = \"urn:iki:context:date\"\n[send]\n\"urn:notes:b\" = \"urn:notes:a\"\n",
            );
            home.grant_in("planner", &[], &["notes"], &["jaws", "date"]);
            home.grant_in("reader", &[], &["notes"], &["jaws"]);
            home.grant_in("dated", &[], &["notes"], &["date"]);
        }),
        [
            "hearth/caller/planner.toml: its contexts send \"urn:notes:a\" to \"urn:notes:b\" and \
          back to \"urn:notes:a\", so it would never be answered; take one of those sends out, or \
          one of the contexts."
        ]
    );
}
