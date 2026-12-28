import json, os, subprocess, sys, time, tempfile, gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
here = os.path.dirname(os.path.abspath(__file__)); sh = lambda *c: subprocess.run(c, capture_output=True, text=True).stdout.strip()
def start(cmd, name):
    st = tempfile.mktemp(); p = subprocess.Popen(cmd, env={**os.environ, "STATE": st, "PAGE": here + "/../fixtures/web/index.html"}, stderr=subprocess.DEVNULL)
    for _ in range(60):
        if os.path.exists(st): break
        time.sleep(.5)
    else: print(name, "did not start")
    return p, st
def walk(e, out):
    if e is None or len(out) > 3000: return out
    out.append(e)
    for i in range(e.get_child_count()): walk(e.get_child_at_index(i), out)
    return out
def app_of(pid):
    d = Atspi.get_desktop(0); return next((a for a in (d.get_child_at_index(i) for i in range(d.get_child_count())) if a and a.get_process_id() == pid), None)
person = subprocess.Popen(["xterm", "-T", "Person", "-geometry", "260x75+0+0", "-e", "sleep 1000"])
def now(what, st):
    time.sleep(.4); print(f"{what:32} front: {sh('xdotool','getactivewindow','getwindowname')!r}  {sh('xdotool','getmouselocation')}  {open(st).read()[:230]}", flush=True)
def try_it(label, cmd):
    print("---", label); p, st = start(cmd, label); time.sleep(2)
    subprocess.run(["xdotool", "search", "--name", "^Person$", "windowactivate", "--sync"]); now("start", st)
    parts = []
    for i in range(20):
        if i == 6 and label == "electron":
            for k in ("IsEnabled", "ScreenReaderEnabled"): print("switch", k, sh("gdbus", "call", "--session", "--dest", "org.a11y.Bus", "--object-path", "/org/a11y/bus", "--method", "org.freedesktop.DBus.Properties.Set", "org.a11y.Status", k, "<true>"))
        a = app_of(p.pid); t = time.time(); parts = walk(a, []) if a else []
        if any(e.get_name() == "Add" for e in parts): break
        time.sleep(.5)
    print(f"look: {len(parts)} parts in {(time.time()-t)*1000:.0f} ms after {i+1} tries")
    by = lambda n, act=True: next((e for e in parts if e.get_name() == n), None)
    try:
        f = next(e for e in parts if e.get_name().strip() == "Name" and e.get_editable_text_iface()); print("set text", Atspi.EditableText.set_text_contents(f, "Saw")); now("set_text_contents", st)
        for n in ("Add", "Shared"):
            e = by(n); print(n, "actions", [Atspi.Action.get_action_name(e, k) for k in range(Atspi.Action.get_n_actions(e))]); Atspi.Action.do_action(e, 0); now("do_action " + n, st)
    except Exception as x: print("stopped:", repr(x), [(e.get_role_name(), e.get_name()) for e in parts][:25])
    win = sh("xdotool", "search", "--name", "Behind" if "gtk" in label else "Sample").split("\n")[-1]
    g = dict(l.split("=") for l in sh("xdotool", "getwindowgeometry", "--shell", win).split("\n") if "=" in l); print("window", g)
    x, y = (150, 200) if "gtk" in label else (int(g["WIDTH"]) - 30, 30 + 28)
    subprocess.run(["xdotool", "mousemove", "800", "500"])
    before = sh("xdotool", "getmouselocation")
    code = f"""
from Xlib import X, display
from Xlib.protocol import event
d = display.Display(); w = d.create_resource_object("window", {win}); r = d.screen().root
for t in (event.ButtonPress, event.ButtonRelease):
    w.send_event(t(detail=1, time=X.CurrentTime, root=r, window=w, child=X.NONE, root_x=0, root_y=0, event_x={x}, event_y={y}, state=0, same_screen=1), propagate=True); d.sync()
"""
    subprocess.run([sys.executable, "-c", code]); now("click sent to a drawn box", st)
    subprocess.run(["import", "-window", win, f"{here}/{label}.png"]); print("picture of the covered window, colours:", sh("identify", "-format", "%k", f"{here}/{label}.png"))
    p.kill()
try_it("gtk", [sys.executable, here + "/app_gtk.py"])
E_ = here + "/../fixtures/electron"; el = [E_ + "/node_modules/electron/dist/electron", "--no-sandbox"]
try_it("electron", el + [E_]); try_it("electron-flag", el + ["--force-renderer-accessibility", E_])
person.kill()
