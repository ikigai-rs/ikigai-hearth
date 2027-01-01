# ikigai-hearth: the front and the control panel

**Status:** a design spike, 2027-01-01 (ledger #5577). Nothing here is built. It follows
[hearth.md](hearth.md), whose decision 10 this note works out: the front of this host is
ikigai-ui's lenses, RDF views over what the host knows and serves.

A person needs to see and change what this host serves without editing files, and a person who
edits files must see the same thing here. This note says how, from the names that exist to the
keys a person presses.

## Contents

1. [Start from the kernel debugger](#start-from-the-kernel-debugger)
2. [Resource map](#resource-map)
3. [How a lens reads this host](#how-a-lens-reads-this-host)
4. [The lenses this host brings](#the-lenses-this-host-brings)
5. [What a source serves](#what-a-source-serves)
6. [Where a graph stops being readable](#where-a-graph-stops-being-readable)
7. [The pages](#the-pages)
8. [Previewing a grant](#previewing-a-grant)
9. [The tasks, step by step](#the-tasks-step-by-step)
10. [Writing: the owner's proof, and a file edited meanwhile](#writing-the-owners-proof-and-a-file-edited-meanwhile)
11. [When a machine goes away or comes back](#when-a-machine-goes-away-or-comes-back)
12. [Words](#words)
13. [Accessibility and how each path is tested](#accessibility-and-how-each-path-is-tested)
14. [What ikigai-ui generates today, and what it lacks](#what-ikigai-ui-generates-today-and-what-it-lacks)
15. [Decisions for the owner](#decisions-for-the-owner)
16. [Build items](#build-items)

## Start from the kernel debugger

ikigai-ui's kernel debugger (its README, "The kernel debugger", ledger #4775) is a whole workspace
with no renderer written for it. It has six lenses, each a JSON file and a SPARQL query, and one
workspace file that tiles them. Each lens reads a live kernel readout through
`urn:iki:ui:lens:readout:name:{readout}[:subject:{iri}]`. That read runs under the viewer's
capability and is never cached. One selection role, `name`, links the panes: choosing a name in
one pane focuses the others on it, and `#status` says so once.

This host's front copies that pattern:

- **A lens is data in this repository**: `lens/{name}.json` and `lens/{name}.rq`, mounted under
  `urn:iki:ui:lens:name:hearth-{name}`. No renderer lives here.
- **A page is a workspace**: `lens/workspace/{page}.json` tiles the lenses of one page and links
  them with selection roles (`source`, `caller`, `machine`, `name`).
- **A form comes from a contract**: `urn:iki:ui:form:resource:{iri}` draws a form from a resource's
  own Sink contract. This host writes contracts, not forms.
- **A refusal is words**: a lens whose reads the viewer may not make says so and names the
  missing grant. It never shows an empty table.

The debugger also shows the limits: its readouts are a closed list of six kernel names
(`ikigai_ui::lens::READOUTS`), and a viewer without `urn:cap:kernel:inspect` sees five of its six
panes withheld. This host needs the same live reads over its own names, and it must never hand a
person `urn:cap:kernel:inspect`: that would show every name in the kernel, past every corridor.

## Resource map

Every page composes names that exist or that this note adds, and every write is a write to one of
them. "Built" means the host answers it today.

| Name | Kind | Built | What a page uses it for |
|---|---|---|---|
| `urn:hearth:source:name:{name}` | atom | read | a source's kind, prefix, place and copy rule; the Sources page's form writes it |
| `urn:hearth:caller:name:{name}` | atom | read | a caller's door, grant and sources; the Callers page's form writes it |
| `urn:hearth:topology:name:{name}` | atom | no | which machine answers which names; the Machines page writes it |
| `urn:hearth:approval:digest:{digest}` | atom | no | the owner's yes to one exact project file; written by "Approve" |
| `urn:hearth:project:name:{name}` | composition | no | a repository's file, what it would add, the secrets it names |
| `urn:hearth:peer:name:{name}` | composition | no | a machine: what the finders report, beside what the owner enrolled, with both fingerprints |
| `urn:hearth:peer:finder:{finder}` | composition | no | the machines one finder reports |
| `urn:hearth:route:prefix:{prefix}` | composition | read | which source answers a prefix |
| `urn:hearth:status:source:{name}` | composition, live | read | whether a source answers now |
| `urn:hearth:check:name:{name}` | small function | no | one check and its fix; today `check` runs only on the command line |
| `urn:hearth:guide:caller:{name}` | composition | no | what a caller can read, in plain text |
| **`urn:hearth:graph:caller:{name}`** | composition | new | every declaration, route and check the named caller may read, as one graph |
| **`urn:hearth:refusal:caller:{name}`** | composition, live | new | the last refusals at that caller's door: when, what was asked, what was missing |
| **`urn:hearth:copy:source:{name}`** | composition, live | new | the copies kept for a source: under whose grant, since when, until when; never their content |
| **`urn:hearth:draft:digest:{digest}`** | atom, in memory | new | a declaration not yet saved, held by the digest of its exact bytes so a preview can read under it |
| `urn:hearth:view:page:{page}` | composition | new | the pages, an ikigai-ui `Pages` family; `{page}` is `source`, `caller`, `machine`, `check` or `refusal` |

**Why the new names are here and not in a module.** Each one describes this host's own
declarations, refusals or copies, which no module holds. None is a transport, a protocol face or
a caching mechanism. The lenses, the renderers and the forms stay in ikigai-ui.

**Writes.** The four atoms are the only things a page writes. A source or caller form writes the
same TOML file a person would edit, under `hearth/source/` or `hearth/caller/` in the config home.
"Approve" writes an approval atom. The Machines page writes a topology. A draft is not a write: it
is held in memory for ten minutes and never reaches the config home.

**Scopes.** Reading the new names takes `urn:cap:hearth:read:graph`, `…:read:refusal` and
`…:read:copy`. Writing takes `urn:cap:hearth:write:source`, `…:write:caller`,
`…:write:topology` and `…:write:approval`. A caller holds none of them unless its file says so,
as today.

**The owner is a caller too.** No door serves an unlimited capability by default, so the panel
has no ambient authority either. The owner declares a caller for it, `caller/owner.toml`, with
`door = "rest"`, the hearth scopes above and the sources the owner wants to browse. `check`
warns when no caller holds the write scopes, because then no page can change anything.

## How a lens reads this host

**The host's own resources are live and not in a store.** The declarations are in memory, read
from files. Statuses, refusals and copies are computed when they are asked for. No triple store
holds any of it, and none should: a copy in a store would go stale the moment a file changed.

**How a lens names them.** A lens lists the graphs it reads in `graphs`, and `urn:sparql:*` reads
each under the viewer's capability. This host's names already answer Turtle, with `as=text/turtle`.
The debugger's readout source adds exactly that argument, marks the answer never cached, and
passes a subject. It accepts only the six kernel readouts. So this host needs ikigai-ui to read
any resource's Turtle face the same way, live or cached as the resource's own expiry says
(ikigai-ui item U1 below). Until then a lens over this host cannot be drawn. A second name here
for each resource, answering Turtle by default, would be a private copy of content negotiation,
so this note does not propose one.

**Under whose grant.** Every read runs under the viewer's capability, in the viewer's corridor. A
caller's corridor holds only its own sources and the names that describe them. So a lens drawn
for the planner cannot list the notes source at all: the name is missing, not refused.

**What a query costs.** Three kinds of read cost three different amounts.

| Read | What it costs | How it is kept |
|---|---|---|
| `graph:caller:{name}` | declarations in memory, a few hundred triples for a dozen files | cached and cut when a declaration is reloaded, so a page that draws four lenses over it composes it once |
| `status:source:{name}` | a probe of the source: at once for a folder, a round trip for a machine, up to one second for one that is down | never cached; a page that shows 20 machines asks 20 times, at the same time |
| `refusal:caller:{name}`, `copy:source:{name}` | a bounded list in memory | never cached: it changes with every request |

So the rule is: **the big graph is cheap and cached, and the live graphs are small and per
name.** A lens that needs the status of every source joins the big graph with one status graph per
row, and it is bounded to 50 rows, so a page never waits for more than 50 probes. A lens never
asks for the status of a source the page does not show. A Sources page with 200 sources shows the
first 50 and a search field. This needs ikigai-ui's lens to name graphs per row, from the rows of
another lens (ikigai-ui item U2).

## The lenses this host brings

Each lens is a query, a renderer and the resources it reads. The renderers are ikigai-ui's. The
queries use `hearth:` terms from `crates/ikigai-hearth/src/vocabulary.ttl`, with the terms the
vocabulary must gain listed in build item H2.

| Lens | Question it answers | Reads | Renderer | Row or node |
|---|---|---|---|---|
| `hearth-reach` | who reaches what, through which machine | `graph:caller:{viewer}` | `graph` up to 50 nodes, else `table` | a caller, a source, a machine; edges "can read", "answered by" |
| `hearth-reach-table` | the same, as rows | the same | `table` | caller, source, machine, what it may do |
| `hearth-source` | one source | `source:name:{focus}`, `route:prefix:{prefix}`, `status:source:{focus}`, `copy:source:{focus}` | `table` of two columns | what it is, where, the copy rule, whether it answers, who can read it |
| `hearth-caller` | one caller | `caller:name:{focus}`, `graph:caller:{viewer}` | `table` | how it connects, each source with what it may do there, whether the limit is a boundary or only a rule (below) |
| `hearth-copy` | what is copied and until when | `copy:source:{name}` for each source on the page | `timeline` of expiries | a copy: its source, the caller it was made for, kept since, kept until |
| `hearth-refusal` | what was refused and why | `refusal:caller:{name}` for each caller | `table`, newest first | when, who, what was asked, what was missing, what would allow it |
| `hearth-explain` | why this one read was refused | ikigai-ui's `kernel-explain` query, run in the caller's corridor (see Previewing) | `table` | each step and its answer in words, each permission held or lacked |
| `hearth-machine` | the machines | `peer:name:{name}`, `peer:finder:{finder}` | `table` | name, found by, trusted or not, connected or not, answering or not |
| `hearth-check` | what is wrong | `check:name:{name}` | `list` grouped by file | one problem, its file and its fix |
| `hearth-project` | what a project's file would add | `project:name:{focus}` | `table` | each source it declares, each secret it names by name only |

**"A boundary or only a rule".** The design says the guide and the panel say, for each caller,
whether its grant is a real boundary or only a limit it was given. `hearth-caller` says it in
words: "On this computer as you. It could read your files without asking this host, so this list
is what it is told it may do, not what it is able to do." A caller on another machine, or
confined by a sandbox the owner declares, reads "This is all it can reach."

**Selection roles.** On every page `caller`, `source` and `machine` are roles. Choosing a caller
in `hearth-reach` focuses `hearth-caller` and `hearth-refusal` on it, as the debugger does.

## What a source serves

What a source returns is data, never instructions, and it reaches the lenses for its type the way
any resource does in ikigai-ui:

1. **By its type.** A contact, a pod document or a repository's history that answers RDF carries
   its classes (`@type`, `rdf:type`). `urn:iki:ui:lens:resource:{iri}` lists the lenses for those
   classes (`urn:iki:ui:lens:type:{class}`), and the view's lens chooser offers them. A vCard
   contact answers through its module's RDF face and opens in `entity-card`; a pod document is
   already RDF; a repository's history opens in `timeline` once ikigai-repo answers it as RDF
   (that face is ikigai-repo's to add, not this repository's).
2. **By its contract.** With no lens for its type, `urn:iki:ui:view:resource:{iri}` generates a
   view from what the resource says about itself: its title, summary, fields and the actions this
   viewer may take.
3. **When no lens fits and the content is not RDF**, such as a plain file, the page shows the
   name, its media type and its size, and says: "No view draws this kind of content. Its text is
   below." Text is shown as text, escaped by ikigai-ui's shared escaper. HTML from a source is
   never rendered as HTML, and a link in a document is a link the reader may follow, never one
   this host fetches. Content that is not text says "This is not text. You can download it." A
   file over the reader's limit says its size and offers the download only.

This host binds a lens to a type only when it owns the type, such as `hearth:Source`. A lens for a
contact belongs beside the contact's vocabulary, in its module or in ikigai-ui.

## Where a graph stops being readable

The `graph` renderer's scene holds at most 512 nodes and 4,096 edges (`ikigai_ui::scene`), and it
already carries the same content as a table of every edge and a list of every node as links. 512
nodes is a technical limit, not a readable one.

- **Up to 50 nodes** a graph of who reaches what is readable: a dozen callers, twenty sources and
  a few machines fit, and each label can be read.
- **Past 50 nodes**, or past 150 edges, the lens draws a **table** instead, grouped by caller, with
  a sentence: "Too many to draw as a picture (73 callers, sources and machines). Shown as a table,
  grouped by caller." The search field and the facets narrow it, and narrowing below 50 draws the
  picture again.
- **Machines** are drawn as a **tree**: each machine, the sources it answers for, the callers that
  reach them. A tree stays readable at any size, because it folds.

ikigai-ui cannot yet choose a renderer by the size of the answer (ikigai-ui item U3). Until it
can, `hearth-reach` uses `table` as its default, and `graph` is a choice in the lens chooser.

**The text form of every drawing** is in the same view, not a separate page. ikigai-ui's `graph`
renderer puts the edge table beside the scene, and the node list after it. The scene's own links
take no tab stop (as the `map` renderer's do), so a keyboard user meets each caller and source
once, in the list. The `timeline` of copies is a list by day, and the tree is nested lists. So
every drawing is reached by Tab, and read by a screen reader as a table or a list.

## The pages

Five pages, each a workspace of lenses and the forms that write the atoms. Each page shows the
current state in words first, then the drawing, then the forms. An empty page says why it is
empty and the one thing to do next.

| Page | Shows first | When empty, says |
|---|---|---|
| **Sources** (`/hearth/view/page/source`) | a sentence: "12 sources. 11 answer. office-mac's calendar has not answered since 09:14." Then the table: name, what it is, answers or not, who can read it. Projects waiting for approval come first, in their own section. | "You have not added anything yet. A source is a folder, a repository or another computer this host can read for you." and the button "Add a source". |
| **Callers** (`/hearth/view/page/caller`) | "4 callers can ask this host for something." Then the table: name, how it connects, what it may read, boundary or rule. | "No one can ask this host for anything yet. Add a caller to let an agent, a program or another computer read one of your sources." and "Add a caller". |
| **Machines** (`/hearth/view/page/machine`) | the machines that are trusted and connected, then the ones found and not trusted, each with "Compare and trust". | "No other computer is connected. Computers on your network, or ones you list in a file, show up here when they are found." |
| **Checks** (`/hearth/view/page/check`) | "2 problems." Then each, grouped by file, with its fix in a sentence. | "Nothing is wrong. Every file was read, and every source and caller is complete." |
| **Why was this refused** (`/hearth/view/page/refusal`) | the last refusals, newest first: "At 14:03 the planner asked for an event's title. It may see only when you are free or busy." Each row has "Explain" and "Allow this". | "Nothing has been refused since this host started at 08:00." |

**Which grant is missing.** A row names what would allow it, in words and then as the exact
permission: "To allow it, let the planner read event details (`urn:cap:personal:calendar:read:event`)."
"Allow this" opens the caller's form with that permission added, in preview, never saved.

**"Not kept".** The same page answers "why was this not kept": a status or a copy says why an
answer was not copied ("The source's rule is never", "The answer did not say how old it is, and the
rule is up to one hour"). It comes from the status's existing `reason`.

**The page frame.** Each page is ikigai-ui's shell: landmarks, a skip link, the theme chooser and
the one status region. The navigation lists the five pages, each with its count in words
("Checks, 2 problems").

A sketch of the Sources page, as the HTML the shell would emit (no style, no script):

```html
<main id="main">
  <h1>Sources</h1>
  <p>12 sources. 11 answer. office-mac's calendar has not answered since 09:14.</p>
  <section aria-labelledby="waiting">
    <h2 id="waiting">Waiting for you</h2>
    <p>The repository garden has a file that would add 2 sources. Nothing from it is used until you approve it.</p>
    <a href="/hearth/project/name/garden">Review garden's file</a>
  </section>
  <section aria-labelledby="all">
    <h2 id="all">All sources</h2>
    <table>
      <caption>Sources, first 12 of 12</caption>
      <thead><tr><th scope="col">Name</th><th scope="col">What it is</th>
        <th scope="col">Answers</th><th scope="col">Who can read it</th></tr></thead>
      <tbody>
        <tr><th scope="row"><a href="/hearth/source/name/notes">notes</a></th>
          <td>The folder ~/notes on this computer</td><td>Yes</td><td>agent</td></tr>
        <tr><th scope="row"><a href="/hearth/source/name/calendar">calendar</a></th>
          <td>The calendar on office-mac</td><td>No, not since 09:14</td><td>planner</td></tr>
      </tbody>
    </table>
  </section>
  <a href="/hearth/view/page/source/new">Add a source</a>
</main>
```

## Previewing a grant

**What this caller would see, before it is saved.** The preview draws the same lenses under the
caller's grant, in the caller's corridor. The owner may do this for any caller, saved or not,
because every permission a caller holds is one the owner gives. Nothing is widened: the preview
runs under the owner's capability narrowed to the caller's grant, never the other way. So it can show
less than the caller will see, when the caller holds something the panel's own caller does not. The
page then says so, and names what was left out.

**Permissions are chosen source by source.** Today every permission a caller holds counts at every
source it lists. The owner decided on 2026-12-31 that each is to count at one source (ledger #5615).
The forms and previews here are drawn that way, and wait for it.

1. The form posts the declaration it would save to `urn:hearth:draft:digest:{digest}`, which holds
   those exact bytes in memory for ten minutes. A draft takes effect nowhere: no door serves it. The
   host holds at most 16, and the oldest goes first.
2. The host builds the draft's corridor the way it builds a caller's at start: the sources the
   draft lists, and the names that describe them, each bound exactly.
3. The page draws `hearth-reach`, `hearth-caller` and the guide in that corridor, under the
   owner's capability narrowed to the draft's grant. ikigai-ui's named context narrows scopes and
   graphs, but it cannot run a view in a space the host provides (ikigai-ui item U4).
4. Beside it, the page says what changes in words: "The planner will newly see when you are free
   or busy in calendar. It will still not see event titles, places or guests." ikigai-ui's
   `context::diff` compares one lens's rows in two contexts and says each added, removed or changed
   row, which is this sentence's source.
5. "Save" writes the same bytes the preview read. The digest is in the form, so a draft that
   changed between preview and save is refused ("The preview was of another version. Look again
   before you save.").

The same machinery answers "Explain" on the refusal page: `kernel-explain`'s query over
`urn:kernel:explain target={name}`, run in the caller's corridor under the caller's grant. It
shows each step and each permission held or lacked, for that caller, without giving the owner
`urn:cap:kernel:inspect` on the whole kernel.

## The tasks, step by step

Each task is done with Tab, Shift+Tab, Enter, Space and the arrow keys, and each works without
script: the forms are ordinary GET and POST forms, and script only swaps parts of the page.
The passkey step needs script (below).

**Add a folder.**

1. Sources, "Add a source". Focus moves to the form's heading.
2. "What is it?": a radio group, "A folder on this computer". The arrow keys choose.
3. "Folder": a text field, `~/notes`. A file picker cannot name a folder on the host from a
   browser, so this is typed; the field's hint says "Begins with / or ~/".
4. "Name": filled from the folder's name. "Names begin with": filled as `urn:notes`, under a
   disclosure "More", because most people never change it.
5. "Keep copies": "Never" is chosen.
6. "Preview": the page says "This host could read ~/notes: 214 files. No one can read them yet."
   A folder that does not exist or cannot be read is said here, at its field.
7. "Save", then the passkey. The page shows the new source, and `#status` says "notes added. No
   one can read it yet. Choose who can, on Callers."

**Add a machine that was found, compare its fingerprint and trust it.**

1. Machines. Under "Found, not trusted": "office-mac, found on your network at 09:02." Nothing has
   been sent to it.
2. "Compare and trust". The page shows the fingerprint office-mac presented, in groups of four
   characters: `3F9A 11C0 7D2E …`. A screen reader reads each group, because each is its own
   word with `aria-label` spelling the characters.
3. The page says: "On office-mac, run `ikigai-hearth fingerprint`. Type its third and eleventh
   groups." The host picks the two groups at random each time, after it has the certificate. Typing
   them, rather than pressing "They match", is the comparison: a person who did not look cannot pass
   it by pressing Enter. **The groups are never fixed ones.** A machine pretending to be office-mac
   can make certificates until one ends in the right eight characters, which takes hours, not years. It cannot do that for groups it does not know. Pasting the whole fingerprint is accepted
   too.
4. A mismatch is refused at the field: "These do not match. Do not trust this machine: another
   computer may be pretending to be office-mac."
5. A match: "Trust office-mac", then the passkey. The host enrolls the certificate. It is trusted
   and still not connected.
6. "Connect office-mac at": the names it answers, such as `urn:personal:calendar`. Saving writes
   the topology. Until then nothing is asked of it.

**Give an agent free/busy access and nothing more.**

1. Callers, "Add a caller". "Who is it?": "An agent" (MCP), "A program", "Another computer".
2. "Name": `planner`.
3. "What may it read?": a list of the sources, each a checkbox. Check "calendar".
4. For each checked source, the permissions that source offers, in words, each a checkbox:
   "When you are free or busy", "Event details", "Change events". Check only the first. The words
   come from the source's own description of each permission, never written here.
5. "Preview". The page shows what the planner would get: its tool list ("Find free time") and the
   sentence "It will not see event titles, places or guests." It says the caller is on this
   computer as you, so this is a rule it is given, not a wall.
6. "Save", then the passkey.

**Approve a project's file.**

1. Sources, "Waiting for you": "The repository garden has a file that would add 2 sources."
2. "Review". The page shows the file as text with line numbers, then a table of what it adds:
   each source, where it reads, and each secret it names, by name only ("It needs the secret named
   `garden-db`. This host never shows a secret's value."). Its digest is shown.
3. "Approve this file", then the passkey. The host writes
   `urn:hearth:approval:digest:{digest}`.
4. An edited file asks again. The page shows what changed since the approved version, line by
   line as text, before it asks.

**Withdraw a grant.**

1. Callers, the caller's row, "Change".
2. Each permission has "Remove". Pressing it marks the row "Will be removed" and moves focus to
   the next row; nothing is saved yet.
3. "Preview" says what the caller loses. It also says the one thing that is not instant: "Copies
   made for the planner are dropped the next time each machine is reached. office-mac is offline:
   it may keep its copy until 15:00."
4. "Save", then the passkey. Removing a whole caller is "Remove caller", which asks once more in a
   sentence that names it.

**Find out why a read was refused or was not kept.**

1. "Why was this refused". The newest refusal is first.
2. Each row says who, when, what was asked and what was missing. "Explain" shows the steps in a
   table: which source was asked, whether it answered, which permission was held or lacked.
3. A row for a copy that was not kept says why, from the status's reason.
4. To look up one read that is not listed: "Check a read": choose the caller, type the name, then
   "Explain".

## Writing: the owner's proof, and a file edited meanwhile

**A write is proven to be the owner's with a passkey, per write.** Agents on this machine run as
the same user, so they can reach a local port, read the browser's cookie store and replay a
session. A session cookie is a bearer value, and the design offers no bearer token. So:

- Each write carries a WebAuthn assertion whose challenge is the digest of the request: the
  atom's name, the new bytes and the `If-Match` value. The passkey asks for the person's presence
  (a touch or a face), which a program cannot give. An assertion signs one change, once, and the
  host keeps the challenges it issued for two minutes and accepts each one once.
- Reading the pages needs a signed-in session too, because the pages show who can read what. The
  session is held in memory, bound to the passkey that opened it, and lasts one hour. It
  authorizes reads only. Whether it may be a cookie, and how it is bound, is the subject of the
  REST door's own `## Tokens` section when that door is built; this note issues no token.
- **What this does not protect against.** A program running as the owner can write the
  declaration files directly, and the approvals, and the file that says which passkey is the owner's.
  The passkey proves that a write through the panel is the owner's. It cannot prove that a file on
  disk was written by the owner, and no check made by a program of the same user can. What stops such
  an agent is where it runs: in a sandbox, or as another user. Decision 2 below asks what this host
  does when a file widens a grant.

**A file edited by hand meanwhile.** Every atom has an ETag, the digest of its file's bytes. A form
carries the ETag it was drawn from. A write with a stale `If-Match` is refused with 412, and the
page then:

1. keeps every value the person entered;
2. says at the top of the form, and once in `#status`: "calendar.toml was changed on disk at
   10:41, after this page was opened. Your changes are not saved.";
3. shows the two versions as text, line by line, the file's and the form's;
4. offers "Use my version" (a new write with the new ETag, a new passkey) and "Start again from
   the file".

The host must also see the change: today it reads declarations only at start. Build item H3 reads
them again when a file changes, keeps the last good state when a file is wrong, and names the
problem on the Checks page. The page's live view then shows the file's values.

## When a machine goes away or comes back

The pages are live views over the door's push stream, the way ikigai-ui's shell refetches them.
When office-mac stops answering, its status changes, the status graph's thread is cut, and every
open view over it is drawn again.

- **In the page**, the row changes its words: "No, not since 09:14". Never color alone: the word
  changes, and the row keeps its place and its focus.
- **Announced once**, politely, in `#status`: "office-mac stopped answering." and later
  "office-mac is answering again." Changes inside ten seconds are said together ("3 machines
  stopped answering."), and a machine that flaps is said at most once a minute. ikigai-ui's
  decision D13 keeps live views silent today, so this needs ikigai-ui item U6.
- **Focus never moves.** A person reading a row that changes stays on it.
- **A page that cannot reach this host** says so once: "This page is not getting updates. The
  rows may be out of date." The shell's retry brings it back.

## Words

No page needs a reader who knows what a kernel, a capability or a mount is. Pages use these
words, and the exact name is shown after the word, in code, for the person who wants it.

| Inside | On a page |
|---|---|
| capability, scope | permission: "may read event details" |
| grant | what a caller may do |
| caller | caller, with a line: "Someone or something that asks this host for your information" |
| source | source: "Something this host can read for you: a folder, a repository, another computer" |
| peer | another computer, or a machine by its name |
| mount, topology | connect: "office-mac is connected for your calendar" |
| corridor, kernel | not shown |
| prefix | "names beginning with" |
| finder | "found on your network", "found in your file", "found at your meeting point" |
| enroll | trust |
| refusal, denied | refused, with the reason in a sentence |
| URN | name, shown in code after the words |

Each refusal names what would allow it, in words first. Dates and times are the person's local
time in words, with the exact instant in a `<time datetime>` element.

## Accessibility and how each path is tested

The target is WCAG 2.2 AA from the first page, as [ACCESSIBILITY.md](../../ACCESSIBILITY.md) says.
Most of it comes from ikigai-ui's shell, which this host does not copy.

| What | How it is met | How it is tested |
|---|---|---|
| Every task by keyboard | ordinary forms and links; the radio group moves by arrows; no tab stop in a drawing | one test per task drives the door end to end with the form posts a browser would send without script; ikigai-ui item U7 adds a headless-browser keyboard run |
| A text form of every drawing | the renderer's table and list beside the scene | snapshot tests (`ikigai_ui::testkit::snapshot`) hold each page; a test checks each graph lens's page holds its edge table |
| No meaning by color alone | every status and mark is a word | snapshot tests; the `role` hint's text is pinned |
| Contrast in every theme | ikigai-ui's tokens | ikigai-ui's axe workflow over the pages, in light, dark and more contrast |
| Names, headings, landmarks | the shell and generated forms | axe; snapshot tests |
| Updates announced without stealing focus | one polite `#status` sentence per change | a test posts a status change and reads the one sentence the push stream carries |
| Errors at their field | ikigai-ui's refusal note beside the control | a test per refusal: each form error's sentence pinned |
| Fingerprints read aloud | groups of four, each spelled | a snapshot pins the `aria-label`; a screen-reader run is Blocked until a person runs one |
| Passkey step | the platform's own dialog | Blocked until a person runs it with a screen reader |

Every sentence above is a draft. Each is pinned by a test when it is built, and added to
ACCESSIBILITY.md then.

## What ikigai-ui generates today, and what it lacks

**Generated today** (from ikigai-ui's README):

- A form from a resource's own contract, `urn:iki:ui:form:resource:{iri}`: one field per input its
  Sink reads, required or optional, typed, a choice for a closed set, its default as the value.
- A view of any resource, `urn:iki:ui:view:resource:{iri}`: its type's curated view, or one
  generated from its contract, data and SHACL shapes, with a form for each action the viewer may
  take. A resource the viewer may not read is withheld.
- Lensed pages and workspaces with linked selection, facets that say how many rows they select,
  and `context::diff` between two contexts.
- The `graph`, `table`, `list`, `tree`, `timeline`, `board`, `diff`, `map` and other renderers,
  each with its text form.
- The shell: one status region, refusals beside their control, a 403 disabling its control, live
  views refetched from the push stream, the theme chooser.

**This host's side.** Today the `urn:hearth:` records refuse every verb but Source, so no form can
be generated for them. Build item H5 gives the source and caller atoms a Sink whose contract
describes each key, as `declare.rs` already checks them.

**Gaps, each an item for ikigai-ui** (drafted here; nothing is filed from this repository):

| Item | What is missing |
|---|---|
| U1 | A lens source for any resource's Turtle face, read under the viewer's capability, cached or live as the resource's own expiry says. Today `urn:iki:ui:lens:readout:` reads only six kernel readouts. |
| U2 | A lens that reads one graph per row of another answer (a status for each source shown), bounded, asked at the same time. |
| U3 | A renderer chosen by the size of the answer: a lens declares "past 50 nodes or 150 edges, draw `table`", and says so in words. |
| U4 | A named context that issues a view in a space the host provides (a caller's corridor, or a draft's), under the viewer's capability narrowed to a grant. Today a context narrows scopes, graphs and time only. |
| U5 | Form inputs the README does not describe: a list of values (several permissions); a choice whose options are read from another resource (the source names, a source's permissions with their words); a field shown only for one choice of another (`directory` for a folder, `socket` for a machine); a secret-name field that accepts a name and never a value. |
| U6 | A live view that announces one sentence in `#status` when a named value changes, coalesced over a window and limited per row. D13 keeps live views silent today. |
| U7 | A keyboard-path test in the test kit: a task as a list of keys and expected focus and text, run in a headless browser against the axe site. |
| U8 | A form submission confirmed by a passkey: the shell asks for a WebAuthn assertion over the digest of the request and sends it with the form. The shell is the only first-party script, so this belongs there. |
| U9 | A form's 412: keep the person's values, show the stored version beside them as text, and offer "use mine" and "start again". |
| U10 | A text diff of two documents, line by line, as a table a screen reader can read (for a project's file before approval, and for a 412). |
| U11 | A lens's own sentence for an empty answer ("Nothing has been refused since …"), filled from the answer's context. |

## Decisions for the owner

1. **Is the panel a caller like any other, declared in `caller/owner.toml`, with no authority it is
   not given?** Recommendation: yes. It keeps "no door is unlimited by default" true for the panel,
   and `check` says when no caller can write.
2. **Should a declaration that widens a grant, edited on disk, wait for the owner's approval in the
   panel before it takes effect?** Recommendation: not unless the owner turns it on. It always shows:
   the Checks page and the start lines say "planner can read more since 10:41, when its file changed".
   Waiting by default would stop a person who edits files from finishing without a browser. It would
   also look like a wall and not be one, because an agent running as the owner can write the approval
   as well. It catches mistakes, and a tool that edits a file without meaning harm.
3. **Is a passkey needed for each write, or once per session?** Recommendation: each write. A
   session is a bearer value a same-user program can copy; one assertion over one change is not.
4. **May the owner preview any view under any caller's grant?** Recommendation: yes, narrowed from
   the owner's own capability and never widened, with nothing saved.
5. **Is the graph drawn past 50 nodes?** Recommendation: no; a grouped table replaces it, and the
   graph stays a choice for a narrowed answer.
6. **Are refusals kept on disk?** Recommendation: no. The last 256 per caller in memory, gone at
   restart. A name a caller asked for can say something private, and a record on disk would have
   to upgrade from every older release.
7. **Does the front wait for the REST door?** Recommendation: yes. The pages need REST and a
   passkey; the order of work in hearth.md already puts the front after it.
8. **Is a found machine trusted by pressing a button, or by typing part of its fingerprint?**
   Recommendation: typing two groups the host picks at random, or pasting all of it, so trusting
   cannot be done without looking and a look-alike certificate does not pass.

## Build items

Each is small enough for one pull request here. Each adds the tests for its behavior and each of
its refusals, its sentences to ACCESSIBILITY.md, and its line to the CHANGELOG. The first four need
no page.

| # | Item | Needs |
|---|---|---|
| H1 | `urn:hearth:graph:caller:{name}`: every declaration and route the caller may read, as one Turtle graph, cached and cut on reload; `urn:cap:hearth:read:graph`; a test that a caller's graph holds none of the sources it does not list | nothing |
| H2 | The vocabulary terms the lenses need: `hearth:Machine`, `hearth:Check`, `hearth:Copy`, `hearth:Refusal`, `hearth:reaches`, `hearth:answeredBy`, `hearth:permission` with its words, `hearth:boundary` | nothing |
| H3 | Read declarations again when a file changes; keep the last good state when a file is wrong; say so in `check` and in the status | the config home's change feed from ikigai-fs, or a poll |
| H4 | `urn:hearth:refusal:caller:{name}`: the last 256 refusals per caller, in memory, with what would allow each; a test per kind of refusal; nothing the request carried beyond its name | nothing |
| H5 | A Sink with a contract on the source and caller atoms: it writes the same TOML file, refuses an unknown key as `check` does, answers an ETag, refuses a stale `If-Match` with the same sentence at every door | H3, and a grant for each source (ledger #5615) |
| H6 | `urn:hearth:check:name:{name}`: each check as a resource, so the Checks page reads what `check` prints | nothing |
| H7 | `urn:hearth:draft:digest:{digest}` and the draft's corridor, for previews; ten minutes, in memory, served by no door | H1 |
| H8 | The lenses and workspaces as data in `lens/`: `hearth-reach`, `hearth-source`, `hearth-caller`, `hearth-refusal`, `hearth-check`, with snapshot tests | the REST door, ikigai-ui U1 |
| H9 | The pages family, `urn:hearth:view:page:{page}`, with the axe workflow in CI | H8 |
| H10 | The owner's passkey for each write, and the read session | the REST door, ikigai-ui U8 |
| H11 | The Machines page, fingerprint comparison and trust | the finders and topology (hearth.md order of work, steps 2 and 7) |
| H12 | `urn:hearth:copy:source:{name}` and `hearth-copy` | local copies (step 4) |
| H13 | Announcing machines that go away and come back | ikigai-ui U6 |
| H14 | A project's file page and "Approve this file" | project files, ikigai-ui U10 |
