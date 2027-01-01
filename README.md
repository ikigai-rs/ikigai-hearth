# ikigai-hearth

A personal host for your agents, your tools and your other machines, built on
[ikigai](https://github.com/ikigai-rs).

You tell it what you have: folders, repositories, a calendar on another machine, a project's
database, a web API, a Solid pod. It gives each of those a name, finds the machine that serves it,
keeps a local copy when that is safe, and answers whoever you allowed to ask.

Four ideas carry the design:

- **One place to configure, any ikigai host can use it.** Another host adds one mount line and
  reaches everything routed here. It needs no list of machines and no certificates of its own.
- **Every caller has its own grant.** An agent allowed to see free and busy times gets a
  free/busy tool. It gets no tool for event details, and a call for them is refused. The machine
  that owns the data applies its own limit as well.
- **Finding a machine never grants access.** A configuration file, the local network (mDNS) or a
  rendezvous point only says where a machine is. You decide which ones to trust and where they
  are mounted.
- **Local copies follow a rule you can read.** Each source says how long a copy may be kept:
  forever, until its owner reports a change, until a check says it changed, up to an age, or
  never.

Agents connect over MCP, other ikigai hosts over a local socket or QUIC, and any program over
REST. People use the browser, where RDF views draw what the host knows and serves, beside a
control panel. Every door serves the same names under the same grants.

It is a thin binary over ikigai's modules. Files, repositories, personal data, databases and
transports each stay in their own module.

That is the design, in full in [docs/design/hearth.md](docs/design/hearth.md). The next section is
what works today. Nothing is published.

## What works today

Files of a directory and other ikigai hosts, for callers on the same machine. Each caller has a
socket of its own, and what it can do there is what its declaration grants. A caller can be in
contexts, which give one name the answer that fits it. It runs on macOS and Linux.

Not built yet: MCP, QUIC, REST, repositories, databases, APIs, local copies, finding machines, and
the control panel.

```sh
cargo install --locked --path crates/ikigai-hearth
ikigai-hearth check    # what is wrong with the declarations, all at once; changes nothing
ikigai-hearth serve    # answers every caller until it is stopped
```

### Declare what you have

One TOML file for each source, each context and each caller, in the config home every ikigai host uses
(`~/.config/ikigai`, or `$XDG_CONFIG_HOME/ikigai`). The file's name is the source's, the context's or
the caller's name: lowercase letters, digits and single hyphens.

```toml
# ~/.config/ikigai/hearth/source/notes.toml
kind = "file"
prefix = "urn:notes"
directory = "~/notes"
```

```toml
# ~/.config/ikigai/hearth/source/calendar.toml
kind = "peer"
prefix = "urn:personal:calendar"
socket = "~/run/office-mac.sock"
```

```toml
# ~/.config/ikigai/hearth/caller/planner.toml
door = "socket"
grant = ["urn:cap:personal:calendar:read:freebusy"]
source = ["calendar"]
```

```toml
# ~/.config/ikigai/hearth/caller/agent.toml
door = "socket"
grant = ["urn:cap:fs:read:."]
source = ["notes"]
```

| Source key | Needed | Meaning |
|---|---|---|
| `kind` | yes | `"file"`, the files of one directory, or `"peer"`, another ikigai host |
| `prefix` | yes | what every name of this source begins with, without a colon at the end; no two sources overlap |
| `directory` | for `file` | the directory, beginning with `/` or `~/` |
| `socket` | for `peer` | the Unix socket the other host listens on, beginning with `/` or `~/` |
| `copy` | no | how long a copy may be kept; `"never"`, the default, is the only rule so far |

| Caller key | Needed | Meaning |
|---|---|---|
| `door` | yes | how it connects; `"socket"` is the only door so far |
| `grant` | yes | the scopes it holds, each written whole; `[]` is none |
| `source` | yes | the sources it can reach, by name; `[]` is none |
| `context` | no | the contexts it is in, by name; the last one is asked first; left out, none |

### Contexts

One name can need a different answer for different callers: an agent that tests with JAWS needs
other criteria from `urn:skills:reader.md` than one that tests with NVDA. A context sends the names
it changes to others, and the caller asks for the same name as everyone else.

```toml
# ~/.config/ikigai/hearth/context/jaws.toml
name = "urn:iki:context:screen-reader:jaws"
there = ["urn:skills:remote"]

[send]
"urn:skills:reader.md" = "urn:skills:jaws/reader.md"
"urn:skills:2026/reader.md" = "urn:skills:2026/jaws/reader.md"
```

```toml
# ~/.config/ikigai/hearth/caller/windows-tester.toml
door = "socket"
grant = ["urn:cap:fs:read:."]
source = ["skills"]
context = ["jaws", "date"]
```

| Context key | Needed | Meaning |
|---|---|---|
| `name` | yes | its public name, a URN; no two contexts share one |
| `send` | no | a table: each name it changes, and the whole name it sends it to |
| `there` | no | prefixes whose names only the machine that holds them could put together in this context; a `:`, `/`, `?` or `#` ends a prefix, so `urn:skills:remote` holds `urn:skills:remote/x.md` and not `urn:skills:remoteness` |

- **The last context listed is asked first**, and the first one that sends a name sends it. The new
  name is asked of every context again, until none changes it. So a date, listed last, sends
  `urn:skills:reader.md` to `urn:skills:2026/reader.md`, and the screen reader sends that on to
  `urn:skills:2026/jaws/reader.md`. Sends that lead back to a name are refused by `check`.
- **A context never adds access.** The name it sends to is read with the caller's own grant, from
  the sources the caller lists. A name it may not read, and one that is not there, are refused in
  the same words, so a context never tells a caller that a name exists. A name passed as an
  argument is in the caller's contexts too.
- **A write goes where a read goes.** A context sends a write on as it does a read, under the
  caller's own grant, so a caller never reads one name and writes another. A caller with only the
  read scope is refused, in the same words as for a name that is not there: "is sent by the
  context … to a name you may not change, or one that is not there".
- **Answers do not mix.** Each caller's contexts are its own, and nothing is kept: every answer is
  made again for the caller that asks. Contexts are read again when their file changes, like the
  rest.
- **Across machines, the answer is put together here.** The host sends the name on and asks a
  `peer` for the plain name it was sent to. The peer is never told the context. A name under a
  prefix in `there` could only be put together by the machine that holds it, and no request can
  carry a context yet, so it is refused, and the refusal says so. A name in both `send` and
  `there` is sent, and the name it is sent to is then refused if it is under `there`.
- **What a peer builds itself is made without the context.** If a peer answers a name with a page
  it puts together from other names, and one of those is a name a context changes, this host
  cannot see that: the peer reads the plain name, and the page comes back made without the
  context. Put the page's name under `there` to have it refused instead.

`check` also reports a context no caller is in, a context a caller lists that nobody declared, and
a context that sends a name to itself.

An unknown key, or anything else wrong, stops the host from starting, in a sentence that names the
file, the key and the fix.

### A change while it runs

`serve` reads the declarations again about once a second. A change takes effect when two reads
in a row agree, so within about two seconds, for the next request, on connections already open
too: a source, a context, or the sources and contexts of a caller. An editor that empties a file,
writes it and renames it can leave a file cut short, or gone, for one read; that read changes
nothing and prints nothing. When the names change, every answer the host kept from the old ones is
dropped, through ikigai-core's `Swappable`.

- **A file that is wrong changes nothing.** The host keeps answering with the last declarations
  it read without a problem. `serve` prints each problem once, and again when they are fixed;
  `check` prints them, and ends by saying a running host keeps the last good ones until then.
  Every source's status says `declarations current: no`, and since when. It does not say which
  file: that could be the file of a source the caller does not list.
- **A caller's grant is fixed when its door opens.** A caller whose grant only grew, holding
  every scope it held and more, none of them an exclusion, is answered under the grant its door
  was opened with, from its new sources and contexts; the new scopes count after a restart. A
  caller that lost a scope or gained an exclusion, or whose file was taken away, is answered
  nothing, in the words of a name that is not there, until the host is restarted. A caller that
  was added gets its door at the restart. `serve` says each of these when the change is read:

  | Case | What `serve` prints |
  |---|---|
  | The grant grew | `hearth/caller/{name}.toml: its grant grew; the new scopes count after ikigai-hearth is restarted.` |
  | A scope was taken away, or an exclusion added | `hearth/caller/{name}.toml: its grant lost a scope or gained an exclusion; it is answered nothing until ikigai-hearth is restarted.` |
  | The file was taken away | `hearth/caller/{name}.toml: it was taken away; it is answered nothing until ikigai-hearth is restarted, which removes its door.` |
  | A caller was added | `hearth/caller/{name}.toml: it gets its door when ikigai-hearth is restarted.` |

### Use it

A caller connects to its own socket, `~/.ikigai/hearth/caller/{name}.sock`. From another ikigai
host, that is one mount line in its configuration:

```toml
mount = "prefer urn:notes:=~/.ikigai/hearth/caller/agent.sock"
```

- **A `file` source** answers `urn:notes:plan/today.md` with that file, and `urn:notes:` with the
  names in the directory. It is read-only. A path that leaves the directory is refused, through a
  link too. The caller needs a scope for the path: `urn:cap:fs:read:.` is the whole directory,
  `urn:cap:fs:read:plan` one part of it. A path like that counts from the top of every `file`
  source the caller can reach. To allow different parts of two sources, write the scopes with
  whole paths, such as `urn:cap:fs:read:/home/me/notes/plan`. A file of more than 64 MiB is
  refused.
- **A `peer` source** has the names the other host gives them: the prefix chooses which of its names
  are here and does not rename them. The host may be down when this one starts. A read then says
  within a second that the source is not answering, and works again within a few seconds of its
  return. A host that freezes while it is answering can hold that read for up to five minutes.
- **A caller's scopes go to every peer it lists, as they are**, and mean there what that host takes
  them to mean. `urn:cap:fs:read:.` is every file of a peer that serves files under the prefix. A
  scope to write or delete works there too: only a `file` source is read-only here. The peer's own
  limit still applies. This is to change: [docs/design/grant.md](docs/design/grant.md) gives
  each source its own scopes.

A caller cannot tell a source it does not list from one that does not exist. Inside a source it
does list, it can learn that a name exists and which scope that name needs, though not what it
says.

Five more names describe the host. Each takes a scope of its own and answers as plain text, or as
Turtle with `as=text/turtle`. A caller can read them about itself and its own sources and contexts only.

| Name | Scope | Says |
|---|---|---|
| `urn:hearth:source:name:{name}` | `urn:cap:hearth:read:source` | what the source is and where |
| `urn:hearth:caller:name:{name}` | `urn:cap:hearth:read:caller` | the grant, the sources and the contexts |
| `urn:hearth:context:name:{name}` | `urn:cap:hearth:read:context` | its public name, where it sends each name, and `there` |
| `urn:hearth:route:prefix:{prefix}` | `urn:cap:hearth:read:route` | which source answers there |
| `urn:hearth:status:source:{name}` | `urn:cap:hearth:read:status` | whether it answers now, when it last did, and whether the declarations answered are the ones on disk |

### What a grant does not do

A program running as you can read your files and connect to your other sockets, this host's
included, whatever its own grant says. The grant is a limit such a program is given. It is a
boundary only for one that is confined to its socket, by a sandbox for example. A socket accepts no
other user of the machine.

To try the host without touching your own files, give it directories of its own:
`ikigai-hearth --config-home <dir> --data-home <dir> serve`.

## License

MIT OR Apache-2.0.
