# Changelog

Every change a person running this host would notice goes here, newest first, under the release
that carries it.

## Unreleased

- The rules compile for WebAssembly. Declarations, callers, grants, contexts, routes and what the
  host says about them are in `src/rules`, which opens no file or socket and starts no thread, and
  builds for `wasm32-unknown-unknown` and `wasm32-wasip2`. Where declarations are read from, the
  socket doors and the connection to a peer are in `src/edge`, built only on Unix. A build that
  lacks a `file` or `peer` source, or the `socket` door, refuses a declaration that needs it, naming
  the build: "`kind` is \"peer\", which the browser build lacks; declare it on a native host, and
  mount that host here." A native build says and does what it did before.
- Contexts, on one machine. A context is a file, `hearth/context/{name}.toml`, with its public
  `name`, a `[send]` table of the names it changes and where it sends each, and `there`, the
  prefixes only the machine that holds them could put together in it. A caller lists its contexts
  with `context = [...]`, and the last one listed is asked first. A context never adds access: the
  name it sends to is read with the caller's own grant, and one the caller may not read is refused
  in the same words as one that is not there. A `peer` is asked for the plain name; a name under
  `there` is refused, saying why. `urn:hearth:context:name:{name}` says what a context does, and a
  caller's own resource says which contexts it is in. `check` reports a context no caller is in,
  one a caller lists that nobody declared, one that sends a name to itself, and sends that go round
  in a circle; it says nothing about which contexts a caller is in while that caller's file has a
  problem. A write is sent on as a read is, under the caller's own grant, and a caller that may not
  make it is refused in the same words as for a name that is not there. A name passed as an
  argument is in the caller's contexts too. A `/`, `?` or `#` ends a `there` prefix as `:` does.
- Design: a grant for each source, `docs/design/grant.md`. A scope a caller holds is to apply to
  one source, written `grant.notes = ["urn:cap:fs:read:."]`; today every scope counts at every
  source a caller lists. It says how files of the first version are read or refused. Nothing is
  built from it yet.
- The design of the front and the control panel, `docs/design/control-panel.md`: the lenses
  over the host, the five pages, each task step by step, and what ikigai-ui still lacks. Nothing
  is built from it yet.
- The first working host. `ikigai-hearth serve` answers each declared caller at a socket of its own,
  and `ikigai-hearth check` reports everything wrong with the declarations without changing
  anything.
- Sources of two kinds: `file`, the files of one directory, read-only, and `peer`, another ikigai
  host over its Unix socket. A peer may be down when the host starts, and is used again as soon as
  it answers.
- A caller reaches only the sources it lists, with only the scopes it is granted. No door has the
  owner's authority.
- `urn:hearth:source:name:{name}`, `urn:hearth:caller:name:{name}`,
  `urn:hearth:route:prefix:{prefix}` and `urn:hearth:status:source:{name}`, as plain text and
  Turtle.
- The repository: a workspace, CI, the design, the agent rules and the accessibility statement.
- Design: contexts, so that one name can have the answer that fits its caller, on this machine and
  across machines; and builds for WebAssembly, in a browser and in a WASI runtime.
