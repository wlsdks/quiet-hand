"""ways.py learn|go <rounds> [ids,]   learn: a model does the task once and keeps the way. go: the way is gone from a fresh start, no model."""
import json, os, re, subprocess, sys, threading, time
T = os.path.dirname(os.path.abspath(__file__)); MODE, ROUNDS = sys.argv[1], int(sys.argv[2]); IDS = sys.argv[3].split(",") if len(sys.argv) > 3 else None
OUT = f"{T}/out"; WAYS = f"{T}/ways"; os.makedirs(WAYS, exist_ok=True); lock = threading.Lock()
ID = {"netnewswire": "com.ranchero.NetNewsWire-Evergreen", "superproductivity": "com.super-productivity.app", "kanri": "tech.trobonox.kanri", "sqlitebrowser": "net.sourceforge.sqlitebrowser"}
NAME = {"netnewswire": "NetNewsWire", "superproductivity": "Super Productivity", "kanri": "Kanri", "sqlitebrowser": "DB Browser for SQLite"}
TASKS = [t for t in json.load(open(f"{T}/tasks.json")) if t["kind"] == "act" and (not IDS or t["id"] in IDS)]
def fresh(app): return subprocess.run([f"{T}/fresh.sh", app], capture_output=True, text=True).stdout.strip()
def score(t):
    first = score_once(t)
    if first["pass"] or t["app"] != "superproductivity" or MODE == "go": return first
    # It writes its state 30 s after the last thing done in it, also after opening a menu.
    time.sleep(35); return {**score_once(t), "first": first}
def score_once(t):
    s = subprocess.run(["python3", "-I", f"{T}/score.py", t["id"], f"{T}/run/{t['app']}"], capture_output=True, text=True)
    try: return json.loads(s.stdout)
    except ValueError: return {"pass": None, "why": (s.stdout + s.stderr)[-300:]}
def say(key, row):
    json.dump(row, open(f"{OUT}/{key}.json", "w"), ensure_ascii=False, indent=1)
    with lock: print(f'{key:30} {"PASS" if row["score"]["pass"] else "miss"} {row["claims"]:11} {row["seconds"]:6}s {row.get("calls", 0):3} calls ${row.get("cost", 0):.3f} {row["told"][:260]} | {row["score"]["why"][:80]}', flush=True)
def learn(t, r):
    pid = fresh(t["app"]); key = f'{t["id"]}.learn.{r}'; log = f"{OUT}/{key}.jsonl"
    if os.path.exists(f"{WAYS}/{t['id']}.json"): os.unlink(f"{WAYS}/{t['id']}.json")
    prompt = (f'You operate one running Mac app, {NAME[t["app"]]} (process id {pid}), with the tools you have. Do this in it:\n\n{t["text"]}\n\nA person is working on this Mac: keep the app in the background, never bring it to the front and never move the pointer. Touch no other app. '
        f'Check in the app that it worked before you finish. If the app cannot do it, change nothing and say so. Then keep the way under the name {t["id"]}; this one needs no blanks. End with one line: DONE, or NOT POSSIBLE: and the reason.')
    server = {"mcpServers": {"hand": {"command": f"{T}/bin/quiet-hand", "args": ["mcp", "--app", ID[t["app"]]], "env": {"QUIET_HAND_HOME": f"{T}/home/{key}"}}}}
    spill = os.environ.get("CLAUDE_CONFIG_DIR", os.path.expanduser("~/.claude")) + "/projects/" + re.sub("[^A-Za-z0-9]", "-", f"{T}/empty")
    cmd = ["claude", "-p", prompt, "--model", "claude-sonnet-5-6", "--effort", "medium", "--tools", "Read", "--add-dir", spill, "--strict-mcp-config", "--mcp-config", json.dumps(server),
           "--allowedTools", "mcp__hand", "--setting-sources", "", "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--system-prompt", "You operate Mac apps through tools for a person."]
    os.makedirs(f"{T}/home/{key}", exist_ok=True); t0 = time.time()
    with open(log, "w") as f:
        p = subprocess.Popen(cmd, stdout=f, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, cwd=f"{T}/empty", env={**os.environ, "ENABLE_TOOL_SEARCH": "false"})
        try: p.wait(300)
        except subprocess.TimeoutExpired: p.kill()
    row = {"seconds": round(time.time() - t0, 1), "calls": 0, "told": "", "claims": "none", "cost": 0}
    for l in open(log):
        try: m = json.loads(l)
        except ValueError: continue
        if m.get("type") == "assistant": row["calls"] += sum(c["type"] == "tool_use" for c in m["message"]["content"])
        if m.get("type") == "result": row["cost"] = m.get("total_cost_usd") or 0; row["last"] = (m.get("result") or "")[-300:]
    low = row.get("last", "").upper(); row["claims"] = "impossible" if "NOT POSSIBLE" in low else "done" if "DONE" in low else "none"
    made = f"{T}/home/{key}/ways/{t['id']}.json"
    if os.path.exists(made): os.replace(made, f"{WAYS}/{t['id']}.json")
    kept = os.path.exists(f"{WAYS}/{t['id']}.json"); row["told"] = f"kept {len(json.load(open(f'{WAYS}/{t['id']}.json'))['steps'])} steps" if kept else "NOT KEPT"
    row["score"] = score(t); say(key, row)
def go(t, r):
    file = f"{WAYS}/{t['id']}.json"
    if not os.path.exists(file): return
    pid = fresh(t["app"]); t0 = time.time()
    a = subprocess.run([f"{T}/bin/quiet-hand", pid], input=json.dumps({"go": json.load(open(file))}) + "\n", capture_output=True, text=True).stdout
    row = json.loads(a) if a.strip() else {"told": "no answer", "ended": "none"}
    row.update(seconds=round(time.time() - t0, 2), claims=row.get("ended", "none")); row["score"] = score(t); say(f'{t["id"]}.go.{r}', row)
def lane(app):
    for r in range(1, ROUNDS + 1):
        for t in TASKS:
            if t["app"] == app: (learn if MODE == "learn" else go)(t, r)
L = [threading.Thread(target=lane, args=(a,)) for a in NAME]; [l.start() for l in L]; [l.join() for l in L]
subprocess.run(["pkill", "-9", "-f", f"^{T}/apps/"])
