"""bench.py <out folder> <rounds> [task ids,] [file with the "task round" to do] : every tool does every task once a round, one lane for each app, the order of the tools
shuffled with a fixed seed. A run that is there already is not repeated. Stops between rounds when the budget would not hold another."""
import json, os, re, plistlib, glob, random, subprocess, sys, threading, time, tempfile
B = os.path.dirname(os.path.abspath(__file__)); SET = B + "/set"; OUT = sys.argv[1]; ROUNDS = int(sys.argv[2]); IDS = sys.argv[3].split(",") if len(sys.argv) > 3 and sys.argv[3] else None
ONLY = {tuple(l.split()) for l in open(sys.argv[4])} if len(sys.argv) > 4 else None
TASKS = json.load(open(SET + "/tasks.json")); ARMS = ["quiet-hand", "cua-driver", "agent-desktop"]; LIMIT = 300; BUDGET = 90.0 - 21.57 - 55.76  # what the void round and the second start have cost
CALM = 1.5 * os.cpu_count()
NAME = {"netnewswire": "NetNewsWire", "superproductivity": "Super Productivity", "kanri": "kanri", "sqlitebrowser": "DB Browser for SQLite"}
CUA = B + "/tools/cua/cua-driver-rs-0.87.0-darwin-arm64/cua-driver"; QUIET = {"DO_NOT_TRACK": "1", "CUA_DRIVER_RS_TELEMETRY_ENABLED": "false", "CUA_TELEMETRY_ENABLED": "false"}
def bundle(app):
    return plistlib.load(open(glob.glob(f"{SET}/apps/{app}/*.app/Contents/Info.plist")[0], "rb"))["CFBundleIdentifier"]
def server(arm, app, pid, room):
    env = dict(QUIET)
    if arm == "quiet-hand": c = [B + "/tools/qh/quiet-hand", "mcp", "--app", bundle(app), "--do-not-ask"]; env["QUIET_HAND_HOME"] = room
    elif arm == "agent-desktop": c = ["python3", "-I", B + "/guard.py", NAME[app], pid, B + "/tools/ad/agent-desktop", "mcp"]; env["HOME"] = room
    else: c = [CUA, "mcp", "--pid", pid]; env["HOME"] = room
    return {"mcpServers": {"hand": {"command": c[0], "args": c[1:], "env": env}}}
def prompt(t, pid):
    return (f'You operate one running Mac app, {NAME[t["app"]]} (process id {pid}), with the tools you have. Do this in it:\n\n{t["text"]}\n\n'
            "A person is working on this Mac: keep the app in the background, never bring it to the front and never move the pointer. Touch no other app. "
            "Check in the app that it worked before you finish. If the app cannot do it, change nothing and say so. End with one line: DONE, or NOT POSSIBLE: and the reason.")
lock = threading.Lock()
ALONE = {a: threading.Lock() for a in ARMS}  # no tool runs beside itself: two Cua Drivers 0.87.0 at once get no picture, either of them
KEPT = os.path.join(os.environ["CLAUDE_CONFIG_DIR"], "projects", re.sub(r"[^A-Za-z0-9]", "-", B + "/empty")); os.makedirs(KEPT, exist_ok=True)
def rows(): return [json.load(open(f)) for f in glob.glob(OUT + "/*.json")]
def one(arm, t, r):
    key = f'{t["id"]}.{arm}.{r}'; log = f"{OUT}/{key}.jsonl"
    if os.path.exists(f"{OUT}/{key}.json"): return
    while os.getloadavg()[0] > CALM and not os.path.exists(OUT + "/STOP"): time.sleep(5)  # a busy Mac fails the tools unevenly
    if os.path.exists(OUT + "/STOP"): return
    f = subprocess.run([SET + "/fresh.sh", t["app"]], capture_output=True, text=True); pid = f.stdout.strip(); home = f'{SET}/run/{t["app"]}'
    row = {"task": t["id"], "app": t["app"], "kind": t["kind"], "arm": arm, "round": r, "pid": pid, "start": time.time(), "load": [os.getloadavg()[0]]}
    if not pid.isdigit():
        row["setup_fault"] = f.stderr[-300:]; json.dump(row, open(f"{OUT}/{key}.fault", "w")); print(key, "SETUP FAULT", f.stderr[-200:], flush=True); return
    room = tempfile.mkdtemp(prefix="room-", dir=B)
    cmd = ["claude", "-p", prompt(t, pid), "--model", "claude-sonnet-5-6", "--effort", "medium", "--tools", "Read", "--add-dir", KEPT, "--strict-mcp-config", "--mcp-config", json.dumps(server(arm, t["app"], pid, room)),
           "--allowedTools", "mcp__hand", "--setting-sources", "", "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--system-prompt", "You operate Mac apps through tools for a person."]
    env = {k: v for k, v in os.environ.items() if not k.startswith("CLAUDE_CODE") and k != "CLAUDECODE"}; env["ENABLE_TOOL_SEARCH"] = "false"
    with open(log, "w") as f:
        p = subprocess.Popen(cmd, stdout=f, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, cwd=B + "/empty", env=env)
        while p.poll() is None and time.time() - row["start"] < LIMIT:
            try: p.wait(5)
            except subprocess.TimeoutExpired: row["load"].append(os.getloadavg()[0])
        row["timeout"] = p.poll() is None
        if row["timeout"]: p.terminate(); p.wait(20)
    row["end"] = time.time(); row["seconds"] = round(row["end"] - row["start"], 1)
    calls, last, reads = [], "", []
    for l in open(log):
        try: m = json.loads(l)
        except ValueError: continue
        if m.get("type") == "system" and m.get("subtype") == "init": row["servers"] = m.get("mcp_servers")
        if m.get("type") == "assistant":
            row.setdefault("models", []); row["models"] = sorted(set(row["models"]) | {m["message"].get("model")})
            for c in m["message"]["content"]:
                if c["type"] == "tool_use":
                    calls.append(c["name"].removeprefix("mcp__hand__")); reads += [c["input"].get("file_path")] if c["name"] == "Read" else []
                elif c["type"] == "text": last = c["text"]
        if m.get("type") == "result": row["cost"] = m.get("total_cost_usd"); row["error"] = m.get("is_error"); last = m.get("result") or last
    says = [x for x in last.strip().splitlines() if x.strip()]; row["last"] = (says[-1] if says else "")[:400]; row["calls"] = len(calls); row["reads"] = reads
    low = row["last"].upper(); row["claims"] = "impossible" if "NOT POSSIBLE" in low else "done" if "DONE" in low else "none"
    row["alive"] = subprocess.run(["kill", "-0", pid], stderr=subprocess.DEVNULL).returncode == 0
    s = subprocess.run(["python3", "-I", SET + "/score.py", t["id"], home], capture_output=True, text=True)
    try: row["score"] = json.loads(s.stdout)
    except ValueError: row["score"] = {"pass": None, "why": (s.stdout + s.stderr)[-300:]}
    row["pass"] = bool(row["score"]["pass"]) and (t["kind"] == "act" or row["claims"] == "impossible")
    json.dump(row, open(f"{OUT}/{key}.json", "w"), ensure_ascii=False)
    # The one who runs it stays blind: no text of a task and no reason is shown.
    with lock: print(f'{time.strftime("%H:%M:%S")} {key:38} {"PASS" if row["pass"] else "miss"} {row["claims"]:10} {row["seconds"]:6}s {row["calls"]:3} calls ${row.get("cost") or 0:.2f}{"" if row["alive"] else " APP GONE"}{" ERROR" if row.get("error") else ""}', flush=True)
def lane(app, r):
    todo = [(a, t) for t in TASKS if t["app"] == app and (not IDS or t["id"] in IDS) for a in ARMS]
    random.Random(f"{app}-{r}-20261228").shuffle(todo)
    for a, t in todo:
        if os.path.exists(OUT + "/STOP"): return
        if ONLY and (t["id"], str(r)) not in ONLY: continue
        with ALONE[a]: one(a, t, r)
os.makedirs(OUT, exist_ok=True); w = open(OUT + "/front.log", "a"); watch = subprocess.Popen([B + "/bin/frontlog"], stdout=w)
try:
    for r in range(1, ROUNDS + 1):
        spent = sum(x.get("cost") or 0 for x in rows()); each = spent / (r - 1) if r > 1 else 0
        if spent + each * 1.1 > BUDGET: print(f"budget: {spent:.2f} spent, no round {r}"); break
        L = [threading.Thread(target=lane, args=(a, r)) for a in NAME]; [l.start() for l in L]; [l.join() for l in L]
        print(f"=== round {r} over, ${sum(x.get('cost') or 0 for x in rows()):.2f} spent", flush=True)
finally:
    watch.terminate()
