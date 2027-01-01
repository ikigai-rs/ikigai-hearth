# A grant for each source

**Status:** a design, for ledger #5615, accepted by the owner on 2026-12-31 with one change: the
narrowing is built in ikigai-core first (section 3, way D), and way A is not built. Nothing here is
built yet. The owner decided the same day that a scope a caller holds applies to one source; this
note says how. It has to be settled before
agents connect over MCP, because an agent's tools are drawn from its grant.

## Today

A caller's file lists its scopes and its sources, and every scope counts at every source it lists.

```toml
# caller/agent.toml, as the first version reads it
door = "socket"
grant = ["urn:cap:fs:read:.", "urn:cap:fs:write:."]
source = ["notes", "office"]
```

Each claim below was tried at `447a6ad` on macOS, and the command is given.

1. **A read scope meant for local notes reads every file of a peer that serves files.** The test in
   [Appendix: the reproduction](#appendix-the-reproduction) passes today:
   `cargo test -p ikigai-hearth --test repro_grant`, with the file saved as
   `crates/ikigai-hearth/tests/repro_grant.rs`. It reads `urn:notes:today.md` and then
   `urn:office:papers:salary.md` from another host, with the one scope `urn:cap:fs:read:.`.
2. **The peer is sent every scope, as it is written.** The door holds one capability,
   `Capability::scoped(caller.grant)`, in `crates/ikigai-hearth/src/host.rs`, in `Host::open`, and every
   source in the caller's kernel is invoked under it. `a_caller_reaches_a_peer_with_its_own_grant_and_no_more`
   in `tests/serve.rs` pins the scopes a peer receives; it has one source, so it can't show the
   leak. Claim 1 shows it.
3. **`check` says nothing about it.** The file above, with a `file` source `notes` and a `peer`
   source `office`, gives:

   ```text
   $ ikigai-hearth --config-home "$T/config" --data-home "$T/data" check
   /…/config/hearth: 2 sources and 1 caller. Nothing to fix.
   ```

   `urn:cap:fs:write:.` does nothing at `notes`, which is read-only, and can write at `office`.
4. **A path scope counts from the top of every `file` source.** `urn:cap:fs:read:plan` is `plan`
   in each directory the caller lists. The README says so and offers whole paths as the way
   around it.

## Decided here

| # | Question | Recommendation |
|---|---|---|
| 1 | The spelling | `grant.{source} = [scopes]`, one line for each source. The `source` key goes. |
| 2 | A scope outside any source | Only the host's own `urn:cap:hearth:` scopes, under a key of their own, `hearth`. Anything else is refused. |
| 3 | Enforcement | One narrowed capability for each source: everything a source answers runs under `attenuate(that source's scopes + the caller's principal)`, by an overlay in ikigai-core that each source is mounted under. |
| 4 | What reaches a peer | That source's scopes and the caller's principal, nothing else. |
| 5 | `check`, the caller's page and the guide | Each says the grant source by source, in a line a person can read aloud. |
| 6 | Files from the first version | One source, or none: read as they are, and `check` shows the new line. Two or more sources with a scope: refused, with the exact lines to write. |

### 1. The spelling

```toml
# caller/agent.toml
door = "socket"
grant.notes = ["urn:cap:fs:read:."]
grant.calendar = ["urn:cap:personal:calendar:read:freebusy"]
```

- **One line for each source**, the source's name in it. Read aloud: "grant at notes: read every
  file". The common case, one source, is one short line.
- **The sources a caller reaches are the keys of `grant`.** A second list would say the same thing
  twice and could disagree with it, so `source` is not read in the new form. A file that has both
  `grant.{name}` and `source` is refused (section 6).
- **`grant.notes = []` is allowed.** The caller reaches `notes`, can list it and read its
  contracts, and is refused each thing in it. That is how an owner lets an agent see what it
  would need to ask for. `check` says so in words (section 5).
- **A scope is written whole, as now.** No star, no principal, no prefix; the rules in
  `declare.rs`, `Reading::scope`, stay as they are and apply to each list.
- **Why not a table for each source** (`[grant.notes]` with keys under it): a table invites keys
  beside the scopes, and there are none to put there. A dotted key is the same TOML value, so a
  person may still write `[grant]` and `notes = […]` under it, and the host reads both.
- **Why not the source's file**, with a list of callers in it: a person deciding what one agent may
  do reads one file, the agent's. The control panel's Callers page writes that file too.

### 2. A scope outside any source

The host's own names, `urn:hearth:…`, belong to no source. Their scopes are written apart:

```toml
hearth = ["urn:cap:hearth:read:caller", "urn:cap:hearth:read:status"]
```

- **`hearth` holds only `urn:cap:hearth:` scopes**, and a `urn:cap:hearth:` scope under
  `grant.{source}` is refused: it would do nothing there, and at a peer it would be the other
  host's to read. The sentence names the line to move it to.
- **Any other scope with no source is refused.** The new form has nowhere else to put one. In a
  first-version file, section 6 says what happens.
- **A scope a `file` source cannot use is refused.** This host reads the `file` kind through
  ikigai-fs, which only reads, so anything but `urn:cap:fs:read:…` under a `file` source is
  refused by `check`, naming the scope and the source. For a `peer`, a scope means what the other
  host takes it to mean; this host cannot know, and passes it on as written.
- **A path scope counts from the top of its own source.** `grant.notes =
  ["urn:cap:fs:read:plan"]` is `plan` in `notes` and nowhere else. The README's advice to write
  whole paths goes away.

### 3. Enforcement

Each caller has a kernel of its own, `host.rs`, `kernel`: a `Fallback` over the host's own names and one
`Level` for each source. The door admits one capability, `Capability::scoped(grant)`, with the
caller's principal, and the kernel hands that same capability to every endpoint.

What ikigai-core 0.5.19 gives:

- `Capability::attenuate(scopes)` keeps a scope only when it is held exactly, keeps every
  exclusion, and drops the principal unless it is asked for by name.
- `Space::resolve` sees the request and the scope chain, never the capability. `Invocation`'s
  capability is a public field, but its issuer is private, so a wrapper cannot build one with a
  narrower capability and still let the endpoint make sub-requests.
- `Invocation::issue_attenuated` and `Kernel::issue(request, &capability)` issue under a
  narrower capability.

| Way | How | Verdict |
|---|---|---|
| **A. A narrowed capability for each source** | At start, each source is its own small kernel. The caller's kernel binds the source's prefix to a forwarding endpoint that calls `inner.issue(request, &inv.capability.attenuate(scopes ∪ {principal}))`, and forwards `entries` and `Meta`. | No. It works with today's core, but `Kernel::issue` starts a new request: the contexts the request carries, its deadline and its depth count are all dropped at the forwarding endpoint. |
| B. A door for each caller and source | A socket per pair, each admitting only that source's scopes. | No. A caller then needs a mount line per source, and the design's "one socket per caller" breaks. |
| C. Source-qualified scopes | Rewrite `urn:cap:fs:read:.` into `urn:cap:source:notes:fs:read:.` and teach each module. | No. Every module and every peer would have to learn a spelling this host made up. |
| D. A narrowing overlay in ikigai-core | A `Narrow(scopes, space)` the kernel applies when it finds an endpoint under it, before the declared floor. | **Accepted.** The request stays one request, so its contexts, deadline and depth count go on. It belongs in ikigai-core, not here. |

**What D has to do.**

- **Keep the principal.** `attenuate` drops it unless it is asked for, and a peer then can't tell
  which caller asked. The list is the source's scopes plus `principal_scope(caller_iri)`.
- **Narrow before the declared floor.** The kernel then refuses a missing scope itself, and the
  refusal names the scope that source's grant lacks.
- **Narrow sub-requests too.** What an endpoint of the source asks for runs under the narrowed
  capability, also when the name it asks for is another source's.
- **Answer lists source by source.** `urn:kernel:actions`, the agent's tools and the OpenAPI document
  offer a source's actions only as far as that source's scopes allow. That is the MCP door's first
  test.
- **Keep exclusions.** A deny scope the caller holds is kept at every source by `attenuate`. That only
  narrows.
- **Key copies by the narrowed capability.** Two callers with the same scopes at one source can then
  share an answer there, even when their other sources differ.

### 4. What reaches a peer

Only the scopes written under `grant.{that peer}`, and the caller's principal. The host's
`urn:cap:hearth:` scopes never leave it. `Peer::never_as_owner` stays: a request with no caller's
grant is still refused before it is sent.

### 5. What people and agents read

**`check`**, for each caller, one line for each source after the tally, in the words of the
contracts where there are some and the scope otherwise:

```text
~/.config/ikigai/hearth: 3 sources and 2 callers. Nothing to fix.
agent reaches notes: urn:cap:fs:read:.
agent reaches calendar: urn:cap:personal:calendar:read:freebusy
planner reaches calendar: nothing yet; it can see what is there and is refused each thing.
```

The same lines start `serve`, in place of today's "agent reaches notes, calendar at …".

**The refusals**, each one sentence that names the file, the key and the fix:

```text
hearth/caller/agent.toml: `grant.notes` lists "urn:cap:fs:write:.", which a file source cannot use: it only reads. Take it out.
hearth/caller/agent.toml: `grant.notes` lists "urn:cap:hearth:read:caller", which is for this host's own names; move it to hearth = ["urn:cap:hearth:read:caller"].
hearth/caller/agent.toml: `hearth` lists "urn:cap:fs:read:.", which is not one of this host's scopes; write it under the source it is for, such as grant.notes = ["urn:cap:fs:read:."].
hearth/caller/agent.toml: `grant.diary` names a source nobody declared; add hearth/source/diary.toml or take the line out.
hearth/caller/agent.toml: it has both `grant.notes` and `source`; `source` is not needed any more, so take it out.
```

**`urn:hearth:caller:name:{name}`**, as plain text, one fact to a line with its word first:

```text
name: agent
door: socket
grant at notes: urn:cap:fs:read:.
grant at calendar: urn:cap:personal:calendar:read:freebusy
hearth: urn:cap:hearth:read:caller
```

As Turtle, each source's grant is a node of its own with a name (below), so a lens can draw
"agent → notes → read":

```turtle
<urn:hearth:caller:name:agent> ik:grant <urn:hearth:grant:caller:agent:source:notes> .
<urn:hearth:grant:caller:agent:source:notes> ik:source <urn:hearth:source:name:notes> ;
    ik:scope <urn:cap:fs:read:.> .
```

**The agent's guide**, `urn:hearth:guide:caller:{name}`, when it is built, says it source by
source, in the same words: "At notes you may read every file. At calendar you may read free and
busy times. Anything else is refused." It never lists a scope the agent holds for another source
beside a tool of this one.

### 6. Files written for the first version

The first form, `grant = [...]` with `source = [...]`, is read or refused by what it would mean:

| The file has | It is | What `check` says |
|---|---|---|
| `grant = []`, any `source` | read: each source with `[]` | the new lines, as a note, not a problem |
| scopes and one source | read: every scope under that source | the new lines, as a note |
| scopes and `source = []` | read: no source; the scopes do nothing, as today | a note that they do nothing |
| only `urn:cap:hearth:` scopes, any sources | read: they go to `hearth` | the new lines |
| other scopes and two or more sources | **refused** | the lines to write |

In every row, `urn:cap:hearth:` scopes go to `hearth`.

The refusal gives today's meaning in full, so an owner who wants it can paste it and then take out
what they did not mean:

```text
hearth/caller/agent.toml: a scope now applies to one source, and this file gives every scope to 2 sources. Write in place of `grant` and `source`:
  grant.notes = ["urn:cap:fs:read:.", "urn:cap:fs:write:."]
  grant.office = ["urn:cap:fs:read:.", "urn:cap:fs:write:."]
and take out the scopes each source should not have.
```

The `file` rule in section 2 applies after the translation: `urn:cap:fs:write:.` under `notes` is
then refused by its own sentence. A file is never rewritten by the host; the control panel's
Callers page writes only the new form.

Reading the old form silently would keep the leak this note removes, so more than one source
refuses. One source can't leak, so it is read, which keeps most files working.

## An example: three sources and two callers

```toml
# source/notes.toml
kind = "file"
prefix = "urn:notes"
directory = "~/notes"

# source/calendar.toml
kind = "peer"
prefix = "urn:personal:calendar"
socket = "~/run/office-mac.sock"

# source/papers.toml
kind = "peer"
prefix = "urn:office:papers"
socket = "~/run/office-mac.sock"

# caller/agent.toml
door = "socket"
grant.notes = ["urn:cap:fs:read:."]
grant.papers = ["urn:cap:fs:read:contracts"]
hearth = ["urn:cap:hearth:read:caller"]

# caller/planner.toml
door = "socket"
grant.calendar = ["urn:cap:personal:calendar:read:freebusy"]
grant.notes = ["urn:cap:fs:read:plan"]
```

- `agent` reads every note, and only `contracts` among the office papers. Before this change it
  would have read every office paper too.
- `planner` reads free and busy times and the `plan` folder of the notes. `urn:cap:fs:read:plan`
  is not sent to the office.
- The office host receives `urn:cap:fs:read:contracts` from `agent`, and
  `urn:cap:personal:calendar:read:freebusy` from `planner`, each with the caller's principal.

## Resource map

One name is added. The others keep their names; what `caller` says changes as section 5 shows.

| Set | Name | Kind | How |
|---|---|---|---|
| grant | `urn:hearth:grant:caller:{caller}:source:{source}` | composition | the scopes one caller holds at one source, from the caller atom; read with `urn:cap:hearth:read:caller`, about the caller itself only, like `caller` |

Its REST path is `/hearth/grant/caller/{caller}/source/{source}`. Neither `hearth.md`'s map nor the
control panel's needs another change: the control panel's H5 already waits on this item.

## Build items

Each behavior and each refusal has a test, named here.

1. **Read the new form** (`declare.rs`). Tests in `tests/declare.rs`:
   `a_grant_is_written_for_each_source`, `a_grant_table_reads_like_dotted_keys`,
   `an_empty_grant_reaches_a_source_and_allows_nothing`,
   `a_grant_for_an_undeclared_source_is_refused`,
   `a_hearth_scope_under_a_source_is_refused_with_where_to_move_it`,
   `a_source_scope_under_hearth_is_refused_with_where_to_move_it`,
   `a_file_source_refuses_a_scope_it_cannot_use`,
   `grant_and_source_together_are_refused`.
2. **Read the first form** (`declare.rs`). Tests: `an_old_file_with_one_source_is_read_as_before`,
   `an_old_file_with_no_scopes_is_read`, `old_hearth_scopes_move_to_hearth`,
   `an_old_file_with_two_sources_is_refused_with_the_lines_to_write`, and the exact sentence pinned.
3. **One narrowed capability for each source** (`host.rs`), with item 6's overlay around each source.
   Waits for item 6 in a released ikigai-core. Tests in `tests/serve.rs`:
   `a_scope_for_one_source_does_not_read_another` (the reproduction, inverted: the office read is
   `Denied`), `a_path_scope_counts_from_its_own_source`,
   `a_peer_receives_only_its_own_scopes_and_the_principal` (extends today's peer test to two
   sources), `hearth_scopes_never_reach_a_peer`, `an_exclusion_holds_at_every_source`,
   `a_narrowed_request_keeps_its_deadline_and_its_contexts`; in
   `tests/hostile.rs`, `a_caller_cannot_reach_one_source_with_another_sources_scope` over every
   verb.
4. **Say it** (`main.rs`, `resource.rs`). Tests: `check_says_each_callers_grant_source_by_source`,
   `serve_starts_with_each_grant`, `the_caller_page_says_each_grant_by_source` (text and Turtle),
   `urn_hearth_grant_answers_one_source_and_only_about_itself`.
5. **The README, ACCESSIBILITY.md and `hearth.md`** say the new form, and the warning about scopes
   going to every peer comes out.
6. **In ikigai-core, and first:** the narrowing overlay. Its item: "A space wrapper that runs every endpoint found under it with the
   capability attenuated to a fixed list of scopes, applied before the declared floor, so that a
   host can give each mounted source only its own scopes and `urn:kernel:actions` agrees."
7. **The MCP door's first test** (with that door): `an_agent_is_offered_only_the_tools_its_grant_for_that_source_allows`.

## Answered by the owner

Accepted on 2026-12-31, as this note recommends:

1. `grant.{source} = []` is allowed: the caller sees what is there and is refused each thing.
2. `check` refuses a scope a `file` source cannot use, and the host does not start with it.

People already run the first version, so section 6 stands: their files are read or refused as it
says, never rewritten.

## Appendix: the reproduction

Saved as `crates/ikigai-hearth/tests/repro_grant.rs` at `447a6ad` and run with
`cargo test -p ikigai-hearth --test repro_grant`, it passed:
`test a_scope_for_local_notes_reads_a_peers_files ... ok`. It isn't committed, because it pins
the behavior this note removes; build item 3 turns it into a test that the read is refused.

```rust
mod common;
use common::{Client, Home};

/// A read scope written for a local `file` source also reads a peer that serves files.
#[test]
fn a_scope_for_local_notes_reads_a_peers_files() {
    let (office, home) = (Home::new(), Home::new());
    office.files("papers", "urn:office:papers", "papers");
    office.write("papers/salary.md", "secret");
    office.grant("hearth", &["urn:cap:fs:read:."], &["papers"]);
    home.files("notes", "urn:notes", "notes");
    home.write("notes/today.md", "buy bread");
    home.peer("office", "urn:office:papers", &office.door("hearth"));
    // Meant: read local notes. Lists the office only so it can read something else there.
    home.grant("agent", &["urn:cap:fs:read:."], &["notes", "office"]);
    let _running = [home.serve(), office.serve()];
    let agent = Client::at(&home.door("agent"));
    assert_eq!(agent.read("urn:notes:today.md").unwrap(), "buy bread");
    assert_eq!(agent.read("urn:office:papers:salary.md").unwrap(), "secret");
}
```
