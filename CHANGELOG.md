# Changelog

Every change a person running this host would notice goes here, newest first, under the release
that carries it.

## Unreleased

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
