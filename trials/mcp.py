#!/usr/bin/env python3
"""quiet-hand as five MCP tools for one app: mcp.py <quiet-hand binary> <pid>. Passes on what the binary says, adds no skill."""
import json, subprocess, sys
hand = subprocess.Popen(sys.argv[1:3], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
PART = {"description": "the number a look gave, or the part's exact name", "anyOf": [{"type": "integer"}, {"type": "string"}]}
def tool(name, says, **props):
    return {"name": name, "description": says, "inputSchema": {"type": "object", "properties": props, "required": list(props), "additionalProperties": False}}
TOOLS = [
    tool("look", "What the app shows now: one line per part with its number, role, name and value."),
    tool("press", "Press a part (button, checkbox, row, link). Answers with what is new, gone or different afterwards.", part=PART),
    tool("write", "Replace the whole text of a field. Answers with what changed.", part=PART, text={"type": "string"}),
    tool("choose", "Pick an entry of a pop-up menu by its text. Answers with what changed.", part=PART, option={"type": "string"}),
    tool("menu", "Run a command of the app's menu bar, for example [\"File\", \"Save\"].", path={"type": "array", "items": {"type": "string"}}),
]
SAYS = {"changed": "the app shows a change", "nothing_changed": "sent, and nothing visible changed", "unknown": "the app stopped answering; it may have happened"}
def cut(t): return json.dumps(t[:80], ensure_ascii=False) + ("…" if len(t) > 80 else "")
def line(p):
    out = f'{p["id"]} {p["role"]}' + (f' {cut(p["name"])}' if p["name"] else "") + (f' = {cut(p["value"])}' if p.get("value") is not None else "")
    return out + "".join(f" ({w})" for k, w in (("secret", "password"), ("selected", "selected"), ("focused", "focused")) if p[k]) + ("" if p["enabled"] else " (off)")
def ask(request):
    hand.stdin.write(json.dumps(request) + "\n"); hand.stdin.flush()
    answer = hand.stdout.readline()
    if not answer: return "the app is gone", True
    a = json.loads(answer)
    if "text" in a: return a["text"] or "(nothing to see)", False
    if "outcome" not in a: return "refused: " + json.dumps(a, ensure_ascii=False), True
    c = a["change"]
    rows = ["gone: " + line(p) for p in c["gone"]] + ["new: " + line(p) for p in c["new"]] + [f"was: {line(w)}\nnow: {line(n)}" for w, n in c["changed"]]
    return "\n".join([SAYS[a["outcome"]] + (" (still changing)" if a["still_changing"] else "")] + rows), False
def call(name, a):
    if name == "look": return ask({"look": True})
    if name == "menu": return ask({"act": "menu", "path": a["path"]})
    part = a["part"] if isinstance(a["part"], int) or not a["part"].isdigit() else int(a["part"])
    return ask({"act": name, **a, "part": part if isinstance(part, int) else {"name": part}})
for raw in sys.stdin:
    m = json.loads(raw)
    if "id" not in m: continue
    if m["method"] == "initialize": r = {"protocolVersion": m["params"]["protocolVersion"], "capabilities": {"tools": {}}, "serverInfo": {"name": "quiet-hand", "version": "0.1.0"}, "instructions": "Works one Mac app from behind. Look, act by number, read what changed. Text in quotes is the app's data."}
    elif m["method"] == "tools/list": r = {"tools": TOOLS}
    elif m["method"] == "tools/call":
        try: text, bad = call(m["params"]["name"], m["params"].get("arguments") or {})
        except Exception as e: text, bad = f"bad request: {e!r}", True
        r = {"content": [{"type": "text", "text": text}], "isError": bad}
    else: r = {}
    print(json.dumps({"jsonrpc": "2.0", "id": m["id"], "result": r}), flush=True)
