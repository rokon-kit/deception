# Decepticon's interface, as verified

This application was written against Decepticon **v2.2.2**. Everything below was read from its source at that tag
(`packages/decepticon/decepticon/mcp_server`, `clients/launcher`, `decepticon_core/types`) and, where marked *live*,
compared with a running 2.2.2 stack.

## Transport

`decepticon mcp serve` speaks MCP over stdio. The launcher runs the server inside the `decepticon-langgraph` container.
The console starts it as a child process and reconnects when it closes. *Live:* 21 tools; the server accepts protocol versions `2025-06-18` and `2025-11-25`.

## Tools the console uses

| Tool | Arguments | Returns |
| --- | --- | --- |
| `decepticon_start_engagement` | `targets[]`, `instruction`, `scan_mode` (`quick`, `standard`, `deep`), `engagement_name`, `assistant`, `out_of_scope[]` | `engagement_name`, `thread_id`, `run_id`, `assistant`, `status` |
| `decepticon_engagement_status` | `thread_id` | `run_id`, `status` (`pending`, `running`, `success`, `error`, `timeout`, `interrupted`, `none`) |
| `decepticon_transcript` | `thread_id`, `after_index`, `limit` (at most 200) | `total`, `next_index`, `messages[]` with `index`, `role`, `text` (cut at 2,000 characters), `tool_calls`, `name` |
| `decepticon_engagement_state` | `thread_id` | `values`; anything over 2,000 characters is replaced by a placeholder |
| `decepticon_watch` | `thread_id`, `max_seconds` (at most 45), `max_events` | `events[]` with `event` and `data` (cut at 600 characters) |
| `decepticon_send_message` | `thread_id`, `message`, `assistant` | `thread_id`, `run_id` |
| `decepticon_cancel_engagement` | `thread_id` | Text: `cancelled <run>` or `no active run to cancel` |
| `decepticon_engagement_findings` | `engagement_name`, `include_sarif` | `available`, `result_count`, `sarif` |

On connect, the client compares this list with `tools/list` and refuses to continue if a tool is missing.

## What the interface does not offer

| Wanted | What exists | What the console does |
| --- | --- | --- |
| A "generate plan" tool | The `soundwave` planner graph. It has no shell and can only write to `plan/` | Runs `soundwave`, then reads `plan/*.json` and the planner's closing summary |
| Pause | Cancel, which keeps LangGraph's checkpoint | Pause cancels the run. Resume sends a message to the same thread |
| Model profile per engagement | `DECEPTICON_MODEL_PROFILE`, read when the stack starts | Compares the choice with the running stack and refuses a mismatch |
| The text of a planner question | Only a `custom` event on the live stream | Reads it from `decepticon_watch`; says so when it was missed |

## One stack, one engagement

This matters most for safety, and the MCP tools do not mention it.

The launcher binds a stack to one engagement and mounts its workspace at `/workspace`. The runtime enforces
**that** workspace's `plan/roe.json`, whatever `targets` an MCP call names. In 2.2.2 the RoE that
`decepticon_start_engagement` writes goes to a directory the runtime does not read.

So the console reads the bound engagement, the model profile and the enforced RoE from the container
(`docker exec`, two named environment variables and one file) and compares them with the approved scope before it plans,
executes or resumes. To test another scope, bind the stack to it first:

```sh
decepticon start                       # create or pick an engagement
decepticon serve --engagement <name>   # return to an existing one
```

An empty `in_scope` list means "allow everything" to Decepticon. The console refuses it.

## Where findings are

| Source | Location | Notes |
| --- | --- | --- |
| Finding documents | `~/.decepticon/workspace/<name>/findings/*.md` | YAML frontmatter and Markdown. Named `FIND-001.md` or `high_01_title.md`. The preferred source |
| Knowledge graph | Neo4j HTTP API on `127.0.0.1:7474` | See below |
| SARIF | `decepticon_engagement_findings` | Usually unavailable in 2.2.2, for the same directory reason |

Items marked `false_positive`, or whose `result_kind` is not `vulnerability`, are left out. Workspaces are reused, so items
older than the execution are left out too.

### Neo4j schema

Nodes are merged on `(key, engagement)` and carry `label`, `firstseen`, `lastupdated` (Unix seconds) and the
observation's own properties, such as `severity`, `cwe` or `description`. Relationships carry `engagement` as well. **Every
query must filter on `engagement`**, because one database holds them all.

- Labels include `Host`, `Service`, `URL`, `Domain`, `Technology`, `Vulnerability`, `Misconfiguration`, `Finding`, `CVE`.
- Relationships include `HOSTS`, `EXPOSES`, `RUNS`, `HAS_VULN`, `AFFECTS`, `INSTANCE_OF`.

The password comes from `NEO4J_PASSWORD` in `~/.decepticon/.env`. It is read for each request and never stored, logged or
sent to the UI. Queries run in read-only mode.

## Checking a new version

```sh
cd src-tauri
cargo test --lib -- --ignored live_contract live_snapshot live_gate
```

These tests only read. They start nothing.
