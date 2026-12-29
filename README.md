# Decepticon Console

A desktop application for running authorized security tests with
[Decepticon](https://github.com/BitterSecurity/Decepticon), an autonomous red and blue team agent. It is built so that the
agent can only be pointed at approved targets, and only after a person has read and approved its plan.

![Plan review](docs/screenshots/plan-review.png)

You pick a target from an approved list and describe a goal in plain language. Decepticon writes a plan. You review it, and
only then does anything run. While it runs you see its phases, agents and log, and you can pause or stop it. Findings
end up in a searchable list, a graph and a report.

> Only test systems you own or have written permission to test.

| | |
| --- | --- |
| ![Dashboard](docs/screenshots/dashboard.png) | ![Live monitoring](docs/screenshots/live-monitoring.png) |
| ![Findings graph](docs/screenshots/attack-graph.png) | ![Report](docs/screenshots/report.png) |

The images show the built-in demo data.

## Try it without Decepticon

```sh
npm ci
npm run dev:mock    # http://127.0.0.1:1420, demo data, contacts nothing
```

## Run it

You need Node 22, Rust 1.94 or newer, Docker, and Decepticon 2.2.2 with its stack running (`decepticon status`).

On Debian or Ubuntu, install the libraries Tauri builds against:

```sh
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev \
  libayatana-appindicator3-dev libxdo-dev pkgconf patchelf
```

For macOS and Windows see [Tauri's prerequisites](https://tauri.app/start/prerequisites/). Only Linux has been tested.

```sh
npm ci
npm run tauri dev     # development
npm run tauri build   # installers in src-tauri/target/release/bundle
```

Then:

1. Bind Decepticon's stack to the system you want to test: run `decepticon start` and create or pick an engagement.
2. In **Settings**, add the same target as an approved scope, with the contract or ticket that authorizes the test.
3. In **New Engagement**, choose it. The safety checks tell you if the stack and the scope disagree.

The console finds Decepticon through `DECEPTICON_HOME` (default `~/.decepticon`) and `DECEPTICON_STACK_NAME`, the same
variables the launcher uses.

## How it works

```mermaid
flowchart LR
  subgraph app["Decepticon Console"]
    ui["React UI<br/>shows state, sends commands"]
    subgraph rust["Rust backend: owns every rule"]
      commands["Typed commands"]
      service["Engagement service<br/>checks, plan gate, monitor"]
      mcp["MCP client"]
      stack["Stack probe"]
      kg["Graph reader"]
      db[("SQLite<br/>scopes, plans, approvals,<br/>audit log, findings")]
    end
  end
  subgraph docker["Local Decepticon stack"]
    server["MCP server"]
    planner["Planner graph<br/>no access to targets"]
    agent["Execution agents"]
    workspace["Workspace<br/>plan/, findings/"]
    neo4j[("Neo4j")]
  end
  ui -- invoke --> commands --> service
  service -- events --> ui
  service --> mcp & stack & kg & db
  mcp -- stdio --> server --> planner & agent
  stack -- "docker exec, files" --> workspace
  kg -- "HTTP, read only" --> neo4j
  agent --> workspace & neo4j
```

| Path | Contents |
| --- | --- |
| `src-tauri/src/engagement` | Lifecycle, safety checks, plan gate, monitoring |
| `src-tauri/src/scope` | Target parsing, coverage, rules of engagement, targets in free text |
| `src-tauri/src/mcp`, `stack`, `findings` | Everything that talks to Decepticon |
| `src-tauri/src/db`, `migrations` | SQLite through SQLx, with queries checked at compile time |
| `src-tauri/src/report` | One block model, rendered as Markdown and PDF |
| `src/pages`, `src/components` | The UI |
| `src/bindings` | TypeScript types generated from the Rust ones |
| `src/mock` | In-memory backend for the demo, Storybook and end-to-end tests |

[docs/decepticon-interface.md](docs/decepticon-interface.md) records Decepticon's real MCP tools, file formats and graph
schema, and what differs from what one would expect.

## Design decisions

### The target is never typed into an engagement

An autonomous agent does what its input says, so a typing mistake in a target field could attack a stranger. Targets
exist only as approved scopes. Each one names what authorizes the test, and they are edited only in Settings. The command
that creates an engagement takes a scope **id**; it has no target field, and unknown fields are rejected.

Free text is the other way in. The goal and any message to the planner reach the agent, so the backend scans them for
addresses and domains and refuses any that the chosen scope does not cover. This catches mistakes and simple tricks, such as
an IP address written as one number. It cannot understand every sentence, which is why the next two checks exist.

### What Decepticon will really enforce is checked, not assumed

The MCP call accepts a target, but the runtime enforces the rules of engagement of the workspace its stack is bound to, and
the two can differ. Before planning, executing and resuming, the backend reads the enforced rules and refuses unless:

- they cover the chosen scope;
- **every** target they allow is an active approved scope;
- the authorized time window is open;
- the stack is bound to the same engagement as when the plan was made;
- the scope was not edited or deactivated since.

A refusal says which check failed, and is recorded.

### Plan review is a gate, not a screen

- **It cannot be skipped in code.** Execution starts in one function. It requires the confirmation and the SHA-256 of the
  plan that was shown.
- **You approve exactly what you read.** The plan files are read again from disk at that moment. If they changed, the new
  version goes back to review.
- **Every revision needs its own approval.** Asking for changes creates a new plan and clears the checkbox.
- **The database agrees.** SQLite triggers reject the "executing" status unless the newest plan revision was approved. A
  bug in the Rust code cannot record an unapproved execution as running.
- **The approval comes first.** It is committed to the audit log before Decepticon is told to start.

The planner runs on Decepticon's planning graph, which has no shell and can only write plan documents, so asking for a plan
does not touch the target.

### The audit log shows tampering, but cannot prevent it

Entries can only be appended: triggers reject updates and deletes, and each entry contains the hash of the one before.
**Settings → Audit log → Verify** finds the first altered entry. Someone who controls this computer could still rewrite the
whole chain, or cut entries off the end. If you need evidence against that, export the latest hash to another system.

The recorded name is the operating system's user name, which is not proof of identity.

### Smaller choices

- **The window has no privileges.** It may listen to events and call the typed commands. Shell, files, network and dialogs
  exist only in Rust. No port is opened.
- **Agent output is untrusted.** The agent reads hostile systems, so its text is escaped in reports and never rendered as
  HTML.
- **Neo4j over HTTP instead of a driver.** Two read-only queries do not justify another protocol stack.
- **One open engagement at a time**, because a Decepticon stack holds one plan at a time.
- **Pause is cancel plus checkpoint.** Decepticon has no pause. Resuming passes all safety checks again.

## Tests

```sh
npm test && npm run lint && npm run typecheck    # Vitest, ESLint, strict TypeScript
npm run test:e2e                                 # Playwright against demo mode
cd src-tauri && cargo test && cargo clippy --all-targets
```

The first end-to-end run needs `npx playwright install chromium-headless-shell`. To check a real, running stack without starting anything:

```sh
cargo test --lib -- --ignored live_contract live_snapshot live_gate
```

After changing a query, update the offline cache with `cargo sqlx prepare -- --all-targets`. `cargo test` rewrites
`src/bindings`. `npm run storybook` shows the components, and `npm run screenshots` updates the images above.

## Limits

- Written against Decepticon 2.2.2. Other versions are refused if a needed tool is missing.
- **No full engagement has been run through this application yet.** The MCP connection, the stack checks and the graph queries were
  tested against real services. Planning, execution, pause and resume were tested against simulated ones.
- If the computer fails between starting an execution and recording it, Decepticon may be running while the console still
  shows the plan. Check with `decepticon engagements`.

## License

MIT. The bundled Liberation fonts use the SIL Open Font License (`src-tauri/fonts/OFL.txt`).
