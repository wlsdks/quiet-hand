"""Keeps agent-desktop to the one test app, so that it cannot touch the person's own windows. guard.py <app> <pid> <command…>. Everything else passes unchanged."""
import json, subprocess, sys, threading
app, pid, cmd = sys.argv[1], sys.argv[2], sys.argv[3:]
T = "/path/to/trial/bin"
p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
lock = threading.Lock()
def say(o):
    with lock: print(o if isinstance(o, str) else json.dumps(o), flush=True)
def windows():
    return [l.split() for l in subprocess.run([T + "/win", pid], capture_output=True, text=True).stdout.splitlines()]
def inside(x, y):
    f = subprocess.run([T + "/front"], capture_output=True, text=True).stdout.strip()
    return f == pid and any(float(w[-5]) <= x <= float(w[-5]) + float(w[-3]) and float(w[-4]) <= y <= float(w[-4]) + float(w[-2]) for w in windows() if w[-1] == "1")
NEVER = ("notification", "clipboard", "system_surface", "sandbox", "permissions", "cursor_overlay", "session_gc", "trace_export", "list_displays")
APP = {"snapshot", "find", "screenshot", "press", "launch", "close_app", "list_windows", "list_apps", "focus_window", "resize_window", "move_window", "minimize", "maximize", "restore", "list_surfaces"}
def why_not(name, a):
    if any(n in name for n in NEVER): return f"{name} reaches beyond the test app"
    ours = {w[0] for w in windows()} | {"w-" + w[0] for w in windows()}
    if a.get("app") and str(a["app"]).lower() not in (app.lower(), app.lower() + ".app"): return f"only {app} may be used"
    if a.get("window_id") and str(a["window_id"]) not in ours and str(a["window_id"]).split("-")[-1] not in ours: return f"that window does not belong to {app}"
    if a.get("screen") is not None: return "only the test app may be pictured"
    if name in APP and not a.get("app") and not a.get("window_id"): return f'give app: "{app}"'
    if name == "launch" and (a.get("args") or a.get("cdp") or a.get("env")): return "the app already runs"
    for k in ("xy", "from_xy", "to_xy"):
        if a.get(k):
            v = a[k].split(",") if isinstance(a[k], str) else a[k]
            if not inside(float(v[0]), float(v[1])): return f"the point is not inside {app} in front; focus its window first"
    if name == "mouse_wheel" and not inside(float(a["x"]), float(a["y"])): return f"the point is not inside {app} in front"
    if name == "batch":
        c = a["commands_json"]; c = json.loads(c) if isinstance(c, str) else c
        for x in c if isinstance(c, list) else c.get("commands", []):
            w = why_not(str(x.get("command", x.get("name", ""))).replace("-", "_"), x.get("args") or x)
            if w: return w
    return None
threading.Thread(target=lambda: ([say(l.rstrip("\n")) for l in p.stdout]), daemon=True).start()
for raw in sys.stdin:
    m = json.loads(raw)
    if m.get("method") == "tools/call":
        try: w = why_not(m["params"]["name"].removeprefix("desktop_"), m["params"].get("arguments") or {})
        except Exception as e: w = f"cannot be checked: {e!r}"
        if w: say({"jsonrpc": "2.0", "id": m["id"], "result": {"content": [{"type": "text", "text": "Not allowed in this test: " + w}], "isError": True}}); continue
    p.stdin.write(raw); p.stdin.flush()
p.terminate()
