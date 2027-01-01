# Accessibility

How this repository approaches accessibility: what it emits that people read, the standard we
aim at, the evidence that exists today and what it does not cover, the barriers we know about,
and how to report one. It is a working agreement for contributors, maintainers and coding agents.
It is not a conformance claim, an Accessibility Conformance Report or a VPAT, and it is not legal
advice.

Adapted from the [ACCESSIBILITY.md template](https://github.com/mgifford/ACCESSIBILITY.md)
(MIT).

## Project information

| Field | Value |
|---|---|
| Project | ikigai-hearth: a personal host that routes to and caches a person's sources, as a Rust binary that serves pages and prints terminal text |
| Published at | not published |
| Owner | the maintainers of this repository |
| Report a barrier | [a GitHub issue](https://github.com/ikigai-rs/ikigai-hearth/issues/new) |
| Private channel | [private vulnerability reporting](https://github.com/ikigai-rs/ikigai-hearth/security/advisories/new), for anything security-sensitive |
| Target | WCAG 2.2 Level AA, for any page or terminal that presents this output |
| Status | Evaluation in progress. No conformance claim. |
| Last reviewed | 2027-01-01 |
| Next review | when the host first serves a page |

## Commitment

People will use this host's control panel in a browser, read its messages in a terminal, and do both
through a screen reader. The panel decides who may read their information, so a page that carries
its meaning only in layout, color or a symbol would keep someone out of that decision. Every page
will work from the keyboard alone and name what it shows, every sentence the host emits will be
plain words pinned exactly by a test, and this file will say what has not been tested.

## Scope

### In scope

What the host emits today, all of it plain text without color:

- what the program prints in a terminal: its help, its start lines, the result of `check`, and the
  sentences that refuse a declaration, a command line or a socket (`tests/declare.rs`,
  `tests/serve.rs`);
- what it says about itself at `urn:hearth:…`, one fact to a line with its word first
  (`tests/serve.rs`, and `tests/context.rs` for a context and the contexts a caller is in);
- the two sentences that refuse a `file` or `peer` source, or a `socket` door, in a WebAssembly
  build that lacks it, naming the build (`src/rules/declare.rs`, test
  `a_source_or_door_the_build_lacks_is_refused_by_naming_the_build`). A native build never says
  them;
- the one line a WebAssembly build of the program prints, that it has no doors yet. No test pins
  it: the suite runs natively, and no WebAssembly runtime runs in CI;
- the sentences that refuse a context's declaration, and the one that reports sends going round in
  a circle (`tests/declare.rs`);
- the three sentences a caller reads when a context sends its name to one with no answer it may
  read, when it sends a write to a name the caller may not change, or when a name could only be
  put together in its context by another machine (`tests/context.rs`);
- the sentence a caller reads when this host refuses a request or a source is not answering
  (`tests/serve.rs`);
- what `serve` prints when it reads the declarations again: how many problems there are and that
  the last good declarations are answered, each problem, that they are right again, and each
  caller that waits for a restart: one whose grant grew, one that lost a scope or gained an
  exclusion, one taken away and one added; the sentence `check` ends with when anything is wrong;
  and the two lines of a source's status about whether its declarations are current
  (`tests/reload.rs`, `tests/settle.rs`);
- the lines `serve` prints while it runs when a peer or a connection fails. ikigai-resolve and
  ikigai-ipc write them, and no test here pins them.

Not emitted yet, and listed here when they are:

- the control panel's pages and forms, composed with
  [ikigai-ui](https://github.com/ikigai-rs/ikigai-ui). Their draft sentences, keyboard paths
  and tests are in [docs/design/control-panel.md](docs/design/control-panel.md); none is pinned
  until a page is built;
- the guide written for an agent, which a person may read too;
- a caller's grant said source by source, by `check`, at the start of `serve`, at
  `urn:hearth:caller:name:{name}` and in the guide, and the sentences that refuse a grant written
  for no source or for the wrong one. Their drafts are in sections 5 and 6 of
  [docs/design/grant.md](docs/design/grant.md); none is pinned until it is built.

### Not currently in scope

What a source returns: the host passes on a file, an event or a row as its owner wrote it. How the
control panel presents it is in scope once a page exists. A refusal that a module or another host
wrote, such as ikigai-fs on a path outside a directory, is that repository's text.

## The rules that output follows

When output arrives, it follows the rules ikigai's other hosts follow. Pages: every control
reachable and operable from the keyboard with a visible focus; headings in order; every control
and region named; no meaning carried by color alone; contrast at WCAG 2.2 AA in every theme,
under light, dark and more-contrast settings; a region that updates by itself announces the
change without stealing focus; motion honors the reduced-motion setting. Terminal text and
refusals: one sentence per refusal that names what was wrong and what to do; no meaning carried
by color, symbols or alignment alone; no terminal control characters from untrusted input;
American English.

## Conformance status

No conformance claim. The terminal text has been checked by tests only. No page exists.

## Evidence

| Check | Result | Evidence |
|---|---|---|
| Pages checked by axe in every theme | Blocked | no page exists yet |
| Pages operated from the keyboard alone | Blocked | no page exists yet |
| Declaration and command-line sentences pinned by tests | Pass | `tests/declare.rs`; the parts the operating system or the TOML reader words are not pinned |
| Start lines and request refusals pinned by tests | Pass | `tests/serve.rs`; the refusals in a context in `tests/context.rs` |
| What `serve` says when it reads the declarations again, pinned by tests | Pass | `tests/reload.rs`, `tests/settle.rs` |
| Nothing is said about a file cut short or gone for one read | Pass | `a_callers_file_gone_for_one_read_changes_nothing_and_says_nothing` and `a_file_cut_before_its_context_line_for_one_read_changes_nothing` in `tests/settle.rs` |
| Each problem is one line that names the file, the key and the fix | Pass | `tests/declare.rs` |
| Nothing in a declaration reaches the terminal as a control character | Pass | `nothing_a_file_holds_reaches_the_terminal_as_a_command` in `tests/declare.rs`; `src/text.rs` |
| Nothing a peer refuses with reaches the terminal as a control character | Pass | `nothing_a_peer_says_reaches_the_terminal_as_a_command` in `tests/hostile.rs` |
| Help fits a terminal of 80 columns | Pass | `the_command_line_says_what_it_takes` in `tests/declare.rs` |
| Terminal text at 200% and 400% zoom | Blocked | not run: needs a person at a terminal |
| Terminal text read by a screen reader | Blocked | no screen-reader session has been run |
| Pages read by a screen reader | Blocked | no page exists yet |

## Known limitations

- `check` prints every problem in one list. It cannot be asked for one file at a time.
- A long path is printed whole and wraps where the terminal wraps it.
- The words an operating system or the TOML reader gives for a failure are passed on as they are,
  and some are terse.
- The lines `serve` prints when a peer fails are long and use the words of ikigai's modules, not
  this program's.

## Contributor requirements

A pull request that adds output people read lists it under "In scope" above, pins it in a test,
and fills the pull request's `## Accessibility` section with a result for every check: Pass, Fail
or Blocked, with its evidence.

## Reporting a barrier

[Open an issue](https://github.com/ikigai-rs/ikigai-hearth/issues/new) and put "accessibility"
in its title. Useful details: what you were trying to do, what happened and what you expected,
whether you found a way around it, and your tools and any assistive technology, if you are
comfortable sharing them. You never need to disclose a disability.

Anything security-sensitive, or anything you would rather not post publicly, goes through
[private vulnerability reporting](https://github.com/ikigai-rs/ikigai-hearth/security/advisories/new).
If neither route works for you, say so in whichever you can reach and we will find another.

## Ownership and review

The maintainers of this repository own this file and review it whenever the output people read
changes.

### Change history

- 2027-01-01: declarations read again while the host runs. The lines `serve` prints when a file
  is wrong, fixed, or waits for a restart, the sentence `check` ends with, and the status's
  `declarations current` and `declarations wrong since`, each pinned in `tests/reload.rs`. Second
  round: the sentences for a grant that grew and for one that lost a scope or gained an exclusion,
  pinned in `tests/reload.rs`; a read that two polls do not agree on says nothing, and the time
  the files were first found wrong does not move, pinned in `tests/settle.rs`.
- 2027-01-01: contexts, second round. The sentence a caller reads when a context sends a write to
  a name it may not change, pinned by `a_write_is_sent_on_as_a_read_is_under_the_callers_own_grant`.

- 2027-01-01: contexts. The sentences that refuse a context's declaration, the two a caller reads
  when a context refuses a name, and the lines of `urn:hearth:context:name:{name}` and the
  contexts a caller is in, each pinned by a test.
- 2027-01-01: the design of a grant for each source, with the draft sentences that `check`,
  `serve` and the caller's page would say. No output changed.
- 2027-01-01: the control panel's design, with its draft sentences and how each keyboard path
  will be tested. No output changed.
- 2026-12-31: the first terminal text, the host's own names and the refusals are in scope, with
  their tests.
- 2026-12-31: first version, for the scaffold.

## References

- [WCAG 2.2](https://www.w3.org/TR/WCAG22/)
- [ikigai-cli's ACCESSIBILITY.md](https://github.com/ikigai-rs/ikigai-cli/blob/main/ACCESSIBILITY.md), the model this file follows
