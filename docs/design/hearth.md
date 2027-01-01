# ikigai-hearth: design

**Status:** agreed in outline on 2026-12-31. Built so far: declarations, `file` and `peer` sources,
one local socket per caller, and the `source`, `caller`, `route` and `status` names. The code is the
spec where the two differ. The README has the keys and what works.

## What it is for

A person's useful information is spread over folders, repositories, several machines, a
project's database and web services. Every agent, tool and host that wants some of it needs its
own configuration, credentials and copy. This host is one place to say what there is and who may
ask for it. Everything else asks here.

Four kinds of caller use it, and each one is a caller with a grant:

- an **agent**, over MCP;
- another **ikigai host**, with an ordinary mount over a local socket or QUIC;
- a **program** in any language, over REST;
- a **person**, in a browser.

## Decided

1. It is its own program in its own repository: a configured ikigai host with a little special
   handling.
2. Any ikigai host may use it as its router.
3. An agent's tools are the ones configured for it, under a narrowed grant.
4. A local copy is kept whenever a rule says that is safe.
5. Machines are found by configuration file, by mDNS or through a rendezvous point. Content
   named by its hash may also come from IPFS.
6. A project may declare its own resources, from a database or an API for example.
7. It has a control panel.
8. Callers reach it over a local socket, QUIC, REST or MCP.
9. It reads from Solid pods, wherever they are hosted. It does not host one.
10. Its front is ikigai-ui's RDF views: what a person sees is a query over what this host knows and
    serves, drawn by a shared renderer.
11. A `hearth://` address opens or reads something at the reader's own host, or at another one they
    enrolled. It never connects to a host that was only found.
12. It also builds for WebAssembly, for a browser and for a WASI runtime, so that any machine can
    hold its owner's context and put answers together there.
13. A caller can have contexts: the same name then has the answer that fits that caller. A context
    works across machines.

## What this repository owns

The declarations, the owner's approval of a project's file, the choice of finders, one door per
caller, the agent's guide, the checks, and the pages.

It does not own a transport, the MCP projection, a cache rule's mechanism, a database driver,
personal data or repositories. Each has a module, and a fix one needs lands there.

## Resource map

| Set | Name | Kind | How |
|---|---|---|---|
| source | `urn:hearth:source:name:{name}` | **atom** | one declaration: its kind, where it is, its copy rule, the names of its secrets |
| caller | `urn:hearth:caller:name:{name}` | **atom** | who it is, how it proves that, its grant, its tools |
| context | `urn:hearth:context:name:{name}` | **atom** | the context's public name, and where it sends each name it changes |
| topology | `urn:hearth:topology:name:{name}` | **atom** | which machine is mounted at which prefix |
| approval | `urn:hearth:approval:digest:{digest}` | **atom** | the owner's yes to one exact project file |
| project | `urn:hearth:project:name:{name}` | composition | a repository's declared sources, with their approval |
| peer | `urn:hearth:peer:name:{name}` | composition | what the finders reported, beside what the owner enrolled |
| peers a finder sees | `urn:hearth:peer:finder:{finder}` | composition | `file`, `mdns` or `rendezvous` |
| route | `urn:hearth:route:prefix:{prefix}` | composition | which source or peer answers, how it was found, its copy rule |
| guide | `urn:hearth:guide:caller:{name}` | composition | what this caller can read here, as a page of plain text |
| status | `urn:hearth:status:source:{name}` | composition | whether it answers, when it last did, and why an answer was not kept |
| check | `urn:hearth:check:name:{name}` | small function | one check of this installation, with its fix |
| view | `urn:hearth:view:{…}` | composition | ikigai-ui pages and forms, generated from each resource's contract |

Five atoms hold state. Everything else is composed. `urn:hearth:` is sealed: no source or mounted
peer can answer for a name under it.

**Context.** Each caller is a corridor whose ceiling is its grant. It is built as a kernel of its own
that holds only the sources the caller lists and the names that describe them, each bound exactly.
So a name outside them is missing rather than refused, and no listing can show it. Each project is a corridor over
its own sources, so two projects can each have a `database`.

## Callers and grants

**The host never lends its own authority.** A request is resolved under the caller's grant, and
the capability it carries to a peer is the caller's, narrowed again by the peer's own limit. A
caller that reaches this host gains nothing the owner did not grant to that caller.

- **No door is unlimited by default.** Most ikigai hosts serve their owner's socket with full
  authority. This one does not.
- **An agent's list is its configured tools**, and three general ones over the same grant: find a
  name, describe it, read it. What the grant does not allow is missing from the list, and refused
  if it is called anyway.
- **A grant can be narrowed for one task, with an end time.** It is never widened by its holder.
- **A scope applies to one source.** A caller's file says which scopes go with which source, and a
  peer is sent only its own. [grant.md](grant.md) has the spelling and how it is enforced; it is
  not built yet.

An example: an agent that plans meetings holds the scope for free and busy times. It gets a
free/busy tool. Event titles, places and guests are not in its list, and the machine that owns
the calendar refuses them too.

**What this does not protect against.** A program running as the same operating-system user can
read that user's files and dial that user's other sockets, whatever this host decides. The grant
is a real boundary for a caller on another machine, for one running as another user, and for one
confined to its door by a sandbox. For an agent with a shell in the owner's own account it is a
limit the agent is given, not one it cannot get around. The guide and the control panel say which
of the two applies to each caller.

## Doors

| Door | For | How a caller proves who it is | Build feature |
|---|---|---|---|
| socket | local hosts and tools | a socket of its own, whose ceiling is its grant | always built |
| MCP | agents, over standard input and output | started for one named caller | always built |
| QUIC | ikigai hosts and clients on other machines | its enrolled client certificate | `quic` |
| REST | programs in any language, and the control panel | see below | `rest` |

`quic` and `rest` are on by default, so an ordinary install can reach other machines. A build that
leaves one out says so at start, and refuses a declaration that needs it by naming the feature. A
door that is built is still closed until the configuration opens it.

**Every door serves the same names under the same grants.** A door never adds an operation, and a
refusal means the same thing at each one.

**REST.**

- **Paths are the names.** `urn:hearth:source:name:calendar` is `/hearth/source/name/calendar`.
  The mapping is ikigai-web's, not a second one written here.
- **Methods are the verbs.** GET reads, PUT writes, DELETE deletes, HEAD asks whether it is there,
  OPTIONS describes. A method the resource does not have answers 405 with the ones it has.
- **Copies work outside too.** An answer carries an ETag, and `If-None-Match` answers 304. A write
  carries `If-Match`, and a stale one is refused with 412.
- **A refusal is a problem document** (RFC 9457) that names the missing grant when the caller may
  know the resource exists, and says "not found" when it may not.
- **The description is per caller.** The OpenAPI document lists what this caller may do, from the
  same contracts the tools come from.
- **It listens on this machine only** until the configuration names another address, and then it
  needs TLS.
- **There is no anonymous caller**, on this machine either: any page or program there can reach a
  local port. A program presents its enrolled client certificate. Signed requests (RFC 9421)
  follow when ikigai-http offers them. A person signs in with a passkey. A bearer token is not
  offered in the first version, because whoever copies one can use it.
- **A browser page from another site is refused**: no cross-origin access unless the configuration
  names the origin.

## Contexts

One name can need a different answer for different callers. `urn:skills:button` should give an agent
that tests with JAWS other criteria than one that tests with NVDA, and neither should have to
say so in every request. The caller has a **context**, and the name stays the same.

```toml
# context/jaws.toml
name = "urn:iki:context:screen-reader:jaws"

[send]
"urn:skills:criteria:reader" = "urn:skills:criteria:reader:jaws"

# caller/windows-tester.toml
door = "socket"
grant = ["urn:cap:skills:read"]
source = ["skills"]
context = ["jaws"]
```

These are the keys that were built (ledger #5663): `name`, `[send]`, and `there` for the prefixes
whose names only the machine that holds them could put together in the context. The README has
each one.

- **A context is data.** It sends a name somewhere else. Most need no code.
- **They stack.** A caller can have several, and the last one listed is asked first. A date and a
  screen reader work together.
- **A context never adds access.** The name it leads to still needs its own grant.
- **Answers do not mix.** A copy made in one context is never the answer in another.
- **The guide says which contexts a caller is in**, and so does every page that shows an answer.

**Across machines** there are two ways, and the first is preferred:

1. **The answer is put together here.** This host resolves the name in the caller's context and
   asks the other machine only for plain names. The other machine is not told the context.
2. **The answer is put together there.** The request carries the context's name, and the other
   machine uses its own definition of it. The design is in ikigai-cli's
   `docs/design/mount-crossing.md`, section 7.

A context can say something about a person: naming a screen reader tells the other machine that
someone uses one. So the second way is off until the source lists the contexts it may be sent
(`send_context = ["jaws"]`), and a request that would need an unlisted one is refused. Until
requests can carry a context at all, every request that needs the second way is refused. It is
never answered as if there were no context.

## Where it runs

| Build | Runs in | Callers reach it by | It reaches |
|---|---|---|---|
| native | macOS, Linux | every door above | every source |
| `wasi` | a WASI runtime, or ikigai-runtime | MCP over standard input and output, and others the runtime allows | the directories and addresses the runtime was given |
| `browser` | a page, or its worker | the page itself | peers over WebTransport, and web addresses that allow the page |

**Why.** A context belongs where its owner is. A Chromebook, a phone or a borrowed machine can open
a page when it cannot install a program. With a host in that page, it holds its own context, asks
other machines for plain names, and keeps its own copies.

- **One set of rules.** Declarations, callers, grants, contexts, routes and copies are the same code
  in every build. What differs is at the edge: where declarations are read from, the doors, and the
  connection to a peer.
- **A build says what it lacks.** A declaration that needs a missing door or source is refused by
  naming the build, as for `quic` and `rest`.
- **A page serves only itself.** Nothing outside can call it, so it is a caller of other hosts and
  never a router for them.
- **A page signs in with a passkey.** It cannot present the certificate that one machine enrolls with
  another. The machine it reaches grants it what that person's passkey allows.
- **Copies in a page** are in memory unless a source asks for storage. Then they are sealed, as on
  disk, with a key the page cannot export.
- **WASI adds a second limit.** A directory the runtime did not open cannot be read, whatever a grant
  here says.
- **It is a limit on this host, not on an agent.** An agent with a shell on the same machine is no more
  confined than before. What confines it is where the agent itself runs.

**What has to change first, in the modules:**

- A mount waits for its peer by blocking a thread. A page cannot block, so ikigai-resolve needs a
  mount that waits without one.
- The WebTransport client is in the CMS reading room. It belongs beside the other transports in
  ikigai-cli, with the door that answers it.

## Finding, trusting, mounting

These are three separate steps, and only the owner takes the last two.

1. **Find.** A finder reports a name and an address. The file finder reads an address the owner
   wrote. The mDNS finder listens on the local network. The rendezvous finder reads short-lived,
   signed records at a meeting point the owner chose.
2. **Trust.** The machine's certificate is one the owner enrolled. A finder cannot enroll one.
3. **Mount.** The topology says which prefix goes to which machine. Nothing that was only found
   is mounted.

**Rendezvous.** The first meeting point is a layer on an ikigai layer host: it already
has identities, enrollment, and entries whose author the host stamps. A record carries a name, addresses
and an expiry, and it is signed by the machine it describes. A distributed table, as IPFS uses,
can be a later finder.

**Finding is not reaching.** Two machines behind home routers can find each other and still not
connect. They need an address one of them can reach, a private network between them, or a relay.
The first version requires one of the first two and says so in its check.

**A topology is a resource too.** It can be read from a file, from another host or by its hash.
It takes effect only when the owner signed it or approved that exact content.

**Loops.** With many hosts mounting one router, a loop is an ordinary mistake: a host mounts the
router, and the router mounts the host. A request that would pass through the same host twice is
refused at once and names the hosts it passed. The two mounts themselves stay valid.

**Which host answers first.** A host that uses this router answers its own names itself and asks
the router for the rest.

## Addresses

`hearth://` is an address format, not a protocol: the request still goes over the socket, QUIC or
REST.

| Address | Meaning |
|---|---|
| `hearth:///personal/calendar` | `urn:personal:calendar` at the reader's own host |
| `hearth://office-mac/personal/calendar` | the same name at the enrolled host called `office-mac` |

The path is the REST path, so there is one mapping between names and paths.

With no host in the address, the reader's machine looks in this order:

1. the host running on this machine;
2. the home host its configuration names;
3. a host a finder reports, only when its certificate is one the owner enrolled.

If none answers, the refusal says what was tried. A host that was found and is not enrolled is
named in that refusal, and nothing is sent to it. On a shared network anyone can announce a host,
and connecting to it would show it what was asked for and let it answer falsely.

- **An address is not a name.** The `urn:` stays the name of a thing, because `hearth:///` leads
  somewhere different for each reader. Copies, citations and stored data hold the `urn:`.
- **Following one only opens or reads.** Any web page or document can hold such a link, so it never
  writes, approves or grants. It is read under the grant of whoever follows it.
- **A browser hands it over.** It cannot load the address itself, so a small handler on the machine
  opens the matching local page.
- **Another ikigai host may mount one**, so its configuration need not say where the router is.

The scheme name was not in IANA's registry on 2026-12-31. It can be registered as provisional once
this works.

## Local copies

Every source and every mounted peer has one rule.

| Rule | When a copy is kept | Needs |
|---|---|---|
| `forever` | the name is a hash, and the content was checked against it | immutable mounted answers in ikigai-core |
| `until-told` | the owner's machine reports each change | changes that cross a mount |
| `ask` | the owner says "unchanged" when asked | a validator from the source, such as an ETag |
| `up-to` an age | the owner allows an answer that old | an answer that states its age |
| `never` | no copy | nothing: this is the default |

- A copy is kept per capability. One caller's copy is never another's answer unless the source
  declares that it does not depend on who asks.
- Copies are in memory. A source may ask for disk, and then they are sealed.
- When a chain of hosts is used, each one passes a change on, or it may not use `until-told`.
- When the connection that reports changes is lost, `until-told` keeps nothing until it is back.
- When the owner withdraws a grant, the copies made under it are dropped at the next contact. A
  host that is offline can go on reading a copy until its age limit. So a source with personal
  data stays in memory with a short limit.

## Sources

| Kind | Module |
|---|---|
| `file` | ikigai-fs |
| `repo` | ikigai-browse, ikigai-repo |
| `peer` | any mounted ikigai host |
| `database` | the SQL module (not built) |
| `api` | ikigai-http, with an OpenAPI document where there is one |
| `content` | verified content by hash (not built) |
| `pod` | ikigai-http for public documents; signed-in reads are not built (see Pods) |

A source file names a secret and never holds one.

A repository may carry its own sources in `.ikigai/hearth.toml`. The host shows the owner what the
file would add and which secrets it names. It takes effect after the owner approves that exact
content, and an edited file asks again. **Cloning a repository grants nothing.**

A source and a caller, with the keys that are built:

```toml
# source/calendar.toml
kind = "peer"
prefix = "urn:personal:calendar"
socket = "~/run/office-mac.sock"
copy = "never"

# caller/planner.toml
door = "socket"
grant = ["urn:cap:personal:calendar:read:freebusy"]
source = ["calendar"]
```

`socket` says where the peer is until there is a topology. A machine's name, such as
`peer = "office-mac"`, takes its place once a topology says which machine that is.

A peer keeps the names it has. Two peers that serve the same names cannot both be used until a
source can give its peer's names another prefix.

## Pods

A Solid pod is a place on the web where a person keeps documents and decides who may read them.
**A pod is a source here, and this host is never a pod server.** A pod server is public, always on,
and answers strangers. This host is private and can reach much of what a person has, so the two do
not share a process. A pod also needs a web address of its own. Both can run on one machine, as two
programs.

Reading a pod happens in three steps, each useful alone:

1. **Public documents, in any pod.** No sign-in. A source names the pod's root address, and a
   caller reads documents and folder listings under it.
2. **Private documents, in a pod on an ikigai host.** That host is a peer, and the caller's grant
   goes with the request. This needs a grant on a whole pod to be narrowed to one folder, which
   ikigai-core cannot do yet.
3. **Private documents, in anyone's pod.** This host signs in to the pod and holds the sign-in. An
   agent never sees it. This needs Solid's sign-in, whose tokens are bound to a key (DPoP), and
   that waits for a library we trust.

The rules for all three:

- **A source is one pod, or one folder in it.** A read outside that address is refused, and so is a
  redirect that leaves it.
- **Links are data.** A document that names another address does not make this host read it.
- **Two limits apply, and the narrower one wins:** what the pod's owner allows this host, and what
  this host's owner allows the caller.
- **Copies use `ask`.** A pod server that sends an ETag can answer "unchanged", so a copy here is
  safe without any change crossing a mount. A server that sends none gets `never`.
- **Reading comes first.** Writing to a pod can make private data public, so it is a separate
  decision for each source, off by default, and not part of these steps.

## What people see

The front of this host is made of ikigai-ui's **lenses**. A lens pairs a read-only query with a
renderer: the query chooses what is shown, and the renderer draws it as a graph, table, tree, board
or timeline.

- **The host itself is a graph.** Callers, sources, machines, routes and copies answer as RDF, so
  one lens can draw who reaches what, and through which machine.
- **So is much of what it serves.** A document in a pod, a contact or a repository's history opens
  in the lenses for its type, with no page written for it here.
- **A view shows what its viewer may see.** Its query runs under the viewer's grant, and a part
  that is withheld says so. Drawing the same view under a caller's grant shows the owner what that
  caller would get.
- **A drawing is never the only form.** Each graph has the same content as text or a table, reached
  by keyboard.
- **No renderer lives here.** A lens this host needs is data in this repository. A new way to draw
  belongs in ikigai-ui.

[control-panel.md](control-panel.md) works this out: the lenses, the pages, the tasks step by
step, and what ikigai-ui lacks.

## Control panel

Pages for sources, callers, machines and checks. Each shows the current state in words, and each
refusal names the grant that would allow it. Forms are generated from the resources' contracts.
A change there writes the same declaration file a person can edit, so neither is the special way.
A write needs the owner's own proof (a passkey), not only a connection from this machine.

## Order of work

1. In the modules: list a mounted host's tools once instead of once per tool; refuse a mount
   loop.
2. Here: declarations, the socket, MCP and QUIC doors, `file`, `repo` and `peer` sources, the
   tools, the guide and the checks. Then the REST door.
3. Two machines in daily use, one reading the other's calendar and contacts.
4. `until-told`, then `forever`.
5. One database source and one API source, declared by a project.
6. The front: lenses over the host and its sources, then the control panel's forms.
7. Rendezvous, then content by hash.
8. The WebAssembly builds: first the shared rules compile for both targets and CI keeps it so, then
   `wasi`, then `browser`.

Contexts on one machine can start once the first host works. Across machines, the first way needs
nothing more, and the second waits for the wire.

Public pod documents can start once the first host works. The other two pod steps wait for what
they name.

## Lessons this starts from

- An earlier standalone server for repositories was folded into gonk when it grew into a second
  home for the same features. This host stays a composition of modules for that reason.
- Measured on 2026-12-31 on one Mac: listing the tools of one mounted host with 2,304 names took
  35.4 seconds, 35.0 of them in 16 repeated listings. A router makes long listings ordinary, so a
  listing is asked for once and by prefix.
- Three hosts chained by mounts on one Mac answered a file read in 0.08 ms at the median, against
  0.02 ms at the host that owned the file. No network was involved.
