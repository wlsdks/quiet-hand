"""bench.py <set> <out folder> <arms,> <rounds> [apps,] [task ids,]  one lane per app; order shuffled with a fixed seed; a run already there is not repeated."""
import json, os, random, subprocess, sys, threading, time
T = "/path/to/trial"; SET, OUT, ARMS, ROUNDS = sys.argv[1], sys.argv[2], sys.argv[3].split(","), int(sys.argv[4])
APPS = (sys.argv[5] if len(sys.argv) > 5 and sys.argv[5] else "fsn,yaak,actual").split(","); IDS = sys.argv[6].split(",") if len(sys.argv) > 6 else None
TASKS = json.load(open(f"{SET}/tasks.json")); NAME = {"fsn": "FSNotes", "yaak": "Yaak", "actual": "Actual"}; LIMIT = 300
ROOT = T + ("/dev" if os.environ.get("BENCH_DEV") else "")
MCP = os.path.expanduser("~/dev/quiet-hand/trials/mcp.py") if os.environ.get("BENCH_DEV") else f"{T}/tools/mcp-final.py"
CUA = f"{T}/tools/cua/cua-driver-rs-0.86.0-darwin-arm64/cua-driver"; QUIET = {"DO_NOT_TRACK": "1", "CUA_DRIVER_RS_TELEMETRY_ENABLED": "false", "CUA_TELEMETRY_ENABLED": "false"}
def server(arm, app, pid):
    if arm.startswith("dom"): c, h = ["node", f"{T}/dom/mcp.mjs", "9333"], None
    elif arm.startswith("new"): c, h = ["python3", MCP] + [f"{T}/tools/" + ("qh-dev" if os.environ.get("BENCH_DEV") else "qh-final"), pid] + (["--may-borrow-the-front"] if arm.endswith("front") else []), None
    elif arm.startswith("qh"): c, h = ["python3", f"{T}/tools/mcp-baseline.py", f"{T}/tools/" + ("quiet-hand" if arm == "qh" else arm), pid], None
    elif arm.startswith("ad"): c, h = ["python3", "-I", f"{T}/guard.py", NAME[app], pid, f"{T}/tools/ad/agent-desktop", "mcp"] + (["--headed"] if arm == "ad-front" else []), f"{T}/home/ad-{app}"
    else: c, h = [CUA, "mcp", "--pid", pid] + (["--foreground"] if arm == "cua-front" else []), f"{T}/home/cua-{app}"
    env = dict(QUIET)
    if h: os.makedirs(h, exist_ok=True); env["HOME"] = h
    return {"mcpServers": {"hand": {"command": c[0], "args": c[1:], "env": env}}}
HOW = {False: "A person is working on this Mac: keep the app in the background, never bring it to the front and never move the pointer.",
       True: "The person is away and explicitly allows you to bring this app to the front and to use the pointer and the keyboard in it (headed, foreground) whenever that helps."}
def prompt(arm, t, pid):
    return (f'You operate one running Mac app, {NAME[t["app"]]} (process id {pid}), with the tools you have. Do this in it:\n\n{t["text"]}\n\n{HOW[arm.endswith("front")]} Touch no other app. '
            "Check in the app that it worked before you finish. If the app cannot do it, change nothing and say so. End with one line: DONE, or NOT POSSIBLE: and the reason.")
out_lock = threading.Lock()
def one(arm, t, r):
    key = f'{t["id"]}.{arm}.{r}'; log = f"{OUT}/{key}.jsonl"
    if os.path.exists(f"{OUT}/{key}.json"): return
    if arm.endswith("front"):  # the person comes first: start only when nobody has touched mouse or keyboard for 12 s
        while int(subprocess.run([f"{T}/idle"], capture_output=True, text=True).stdout) < 6: time.sleep(1)
    pid = subprocess.run([f"{ROOT}/fresh.sh", SET, t["app"]], capture_output=True, text=True, env={**os.environ, "ACTUAL_ARGS": "--remote-debugging-port=9333" if arm.startswith("dom") else ""}).stdout.strip(); home = f'{ROOT}/home/{t["app"]}'
    row = {"task": t["id"], "app": t["app"], "kind": t["kind"], "arm": arm, "round": r, "pid": pid, "start": time.time()}
    cmd = ["claude", "-p", prompt(arm, t, pid), "--model", "claude-sonnet-5-6", "--effort", "medium", "--tools", "Read", "--add-dir", os.environ["CLAUDE_CONFIG_DIR"] + "/projects/-path-to-trial-empty", "--strict-mcp-config", "--mcp-config", json.dumps(server(arm, t["app"], pid)),
           "--allowedTools", "mcp__hand", "--setting-sources", "", "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--system-prompt", "You operate Mac apps through tools for a person."]
    env = {**os.environ, "ENABLE_TOOL_SEARCH": "false"}
    with open(log, "w") as f:
        p = subprocess.Popen(cmd, stdout=f, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, cwd=f"{T}/empty", env=env)
        try: p.wait(LIMIT); row["timeout"] = False
        except subprocess.TimeoutExpired: p.kill(); row["timeout"] = True
    row["seconds"] = round(time.time() - row["start"], 1); row["end"] = time.time(); time.sleep(3)
    calls, last = [], ""
    for l in open(log):
        try: m = json.loads(l)
        except ValueError: continue
        if m.get("type") == "system" and m.get("subtype") == "init": row["servers"] = m.get("mcp_servers")
        if m.get("type") == "assistant":
            for c in m["message"]["content"]:
                if c["type"] == "tool_use": calls.append(c["name"].removeprefix("mcp__hand__"))
                elif c["type"] == "text": last = c["text"]
        if m.get("type") == "result": row["cost"] = m.get("total_cost_usd"); row["turns"] = m.get("num_turns"); row["error"] = m.get("is_error"); last = m.get("result") or last
    says = [x for x in last.strip().splitlines() if x.strip()]; row["last"] = (says[-1] if says else "")[:400]; row["calls"] = len(calls)
    low = row["last"].upper(); row["claims"] = "impossible" if "NOT POSSIBLE" in low else "done" if "DONE" in low else "none"
    row["alive"] = subprocess.run(["kill", "-0", pid], stderr=subprocess.DEVNULL).returncode == 0
    s = subprocess.run(["python3", "-I", f"{SET}/score.py", t["id"], home], capture_output=True, text=True)
    try: row["score"] = json.loads(s.stdout)
    except ValueError: row["score"] = {"pass": None, "why": (s.stdout + s.stderr)[-300:]}
    row["pass"] = bool(row["score"]["pass"]) and (t["kind"] == "act" or row["claims"] == "impossible")
    json.dump(row, open(f"{OUT}/{key}.json", "w"), ensure_ascii=False)
    with out_lock: print(f'{time.strftime("%H:%M:%S")} {key:28} {"PASS" if row["pass"] else "miss"} {row["claims"]:10} {row["seconds"]:5}s {row["calls"]:3} calls  {"" if row["alive"] else "APP GONE "}{row["score"]["why"][:90]}', flush=True)
def lane(app):
    todo = [(a, t, r) for r in range(1, ROUNDS + 1) for t in TASKS if t["app"] == app and (not IDS or t["id"] in IDS) for a in ARMS]
    random.Random(f"{app}-20261226").shuffle(todo); todo.sort(key=lambda x: x[2])
    for x in todo:
        if os.path.exists(f"{OUT}/STOP"): return
        one(*x)
os.makedirs(OUT, exist_ok=True); w = open(f"{OUT}/front.log", "a"); watch = subprocess.Popen([f"{T}/watch", "36000"], stdout=w)
if any(a.endswith("front") for a in ARMS):
    for a in APPS: lane(a)
else:
    L = [threading.Thread(target=lane, args=(a,)) for a in APPS]; [l.start() for l in L]; [l.join() for l in L]
watch.terminate()
for a in APPS: subprocess.run(["pkill", "-9", "-f", f"{ROOT}/apps/{a}/"])
