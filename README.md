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

Status: scaffold. This page describes the design in [docs/design/hearth.md](docs/design/hearth.md).
Nothing is built and nothing is published.

## License

MIT OR Apache-2.0.
