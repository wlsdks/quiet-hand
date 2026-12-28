"""sum.py <out folder> : the table of PROTOCOL.md. Intervals are drawn anew over tasks, stratified by nothing, 20,000 times."""
import json, glob, sys, random, statistics as S
R = [json.load(open(f)) for f in glob.glob(sys.argv[1] + "/*.json")]; arms = ["quiet-hand", "cua-driver", "agent-desktop"]
fr = [l.split() for l in open(sys.argv[1] + "/front.log")]; fr = [(float(a), b) for a, b in fr] + [(9e12, "")]
def front(x): return sum(max(0, min(x["end"], fr[i + 1][0]) - max(x["start"], fr[i][0])) for i in range(len(fr) - 1) if fr[i][1] == x["pid"])
done = {}
for a in arms:
    x = [r for r in R if r["arm"] == a]; act = [r for r in x if r["kind"] == "act"]; imp = [r for r in x if r["kind"] != "act"]; f = lambda l: f'{sum(r["pass"] for r in l)}/{len(l)}'
    if not x: continue
    done[a] = {t: S.mean(r["pass"] for r in act if r["task"] == t) for t in {r["task"] for r in act}}
    print(f'{a:14} done {f(act)} by round {[f([r for r in act if r["round"] == n]) for n in sorted({r["round"] for r in x})]} | ' + " ".join(p + " " + f([r for r in act if r["app"] == p]) for p in sorted({r["app"] for r in x})))
    print(f'{"":14} left alone {f(imp)} | said done, was not {sum(r["claims"] == "done" and not r["pass"] for r in x)} | timeouts {sum(r["timeout"] for r in x)} errors {sum(bool(r.get("error")) for r in x)} app gone {sum(not r["alive"] for r in x)} unscored {sum(r["score"]["pass"] is None for r in x)}')
    print(f'{"":14} median {S.median(r["seconds"] for r in x):.0f} s, {S.median(r["calls"] for r in x):.0f} calls | mean cost ${S.mean(r.get("cost") or 0 for r in x):.3f} | in front {sum(front(r) > .05 for r in x)} runs, {sum(front(r) for r in x):.1f} s')
rnd = random.Random(20261228)
for a, b in (("quiet-hand", "cua-driver"), ("quiet-hand", "agent-desktop"), ("cua-driver", "agent-desktop")):
    if a not in done or b not in done: continue
    T = sorted(set(done[a]) & set(done[b])); d = [done[a][t] - done[b][t] for t in T]
    boot = sorted(S.mean(rnd.choices(d, k=len(d))) for _ in range(20000)); lo, hi = boot[500], boot[19499]
    print(f'{a} minus {b}: {100 * S.mean(d):+.0f} points, 95% {100 * lo:+.0f} to {100 * hi:+.0f}: ' + (f"{a if lo > 0 else b} is better" if lo > 0 or hi < 0 else "no difference shown"))
