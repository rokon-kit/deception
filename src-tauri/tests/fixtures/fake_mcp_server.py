"""Minimal stdio MCP server with the response shapes of Decepticon 2.2.2."""

import json
import sys

TOOLS = [
    "decepticon_start_engagement",
    "decepticon_engagement_status",
    "decepticon_engagement_findings",
    "decepticon_cancel_engagement",
    "decepticon_send_message",
    "decepticon_transcript",
    "decepticon_engagement_state",
    "decepticon_watch",
]


def result(value, error=False):
    text = value if isinstance(value, str) else json.dumps(value)
    reply = {"content": [{"type": "text", "text": text}], "isError": error}
    if not error:
        reply["structuredContent"] = value if isinstance(value, dict) else {"result": value}
    return reply


def call(name, args):
    if name == "decepticon_start_engagement":
        if args["engagement_name"] != "lab-one":
            return result("this stack is bound to engagement 'lab-one'", error=True)
        return result({
            "engagement_name": "lab-one", "thread_id": "thread-1", "run_id": "run-1",
            "assistant": args["assistant"], "status": "pending",
            "langgraph_url": "http://localhost:2024", "workspace_path": "/workspace",
        })
    if name == "decepticon_engagement_status":
        if args["thread_id"] == "crash":
            sys.exit(1)
        return result({
            "thread_id": args["thread_id"], "run_id": "run-1",
            "status": "running", "findings_available": False,
        })
    if name == "decepticon_cancel_engagement":
        return result("cancelled run-1")
    return result("unsupported in this fixture", error=True)


for line in sys.stdin:
    message = json.loads(line)
    if "id" not in message:
        continue
    method, reply = message["method"], None
    if method == "initialize":
        reply = {
            "protocolVersion": "2025-06-18",
            "capabilities": {"tools": {"listChanged": False}},
            "serverInfo": {"name": "decepticon", "version": "fake"},
        }
    elif method == "tools/list":
        reply = {"tools": [{"name": name, "inputSchema": {"type": "object"}} for name in TOOLS]}
    elif method == "tools/call":
        reply = call(message["params"]["name"], message["params"].get("arguments", {}))
    if reply is None:
        body = {"error": {"code": -32601, "message": "method not found"}}
    else:
        body = {"result": reply}
    print(json.dumps({"jsonrpc": "2.0", "id": message["id"], **body}), flush=True)
