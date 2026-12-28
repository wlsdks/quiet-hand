import subprocess,json,time,os,tempfile
B=os.path.dirname(os.path.abspath(__file__)); F="/path/to/quiet-hand/fixtures/electron"; R=tempfile.mkdtemp(prefix="room-",dir=B)
app=subprocess.Popen([F+"/node_modules/electron/dist/Electron.app/Contents/MacOS/Electron",F,"--user-data-dir="+R+"/p"],env={**os.environ,"STATE":R+"/s.json","PAGE":"/path/to/quiet-hand/fixtures/web/index.html"},stderr=subprocess.DEVNULL); time.sleep(3)
p=subprocess.Popen([B+"/tools/cua/cua-driver-rs-0.87.0-darwin-arm64/cua-driver","mcp","--pid",str(app.pid)],stdin=-1,stdout=-1,stderr=open(R+"/err","w"),text=True,env={**os.environ,"HOME":R,"DO_NOT_TRACK":"1","CUA_DRIVER_RS_TELEMETRY_ENABLED":"false"})
def ask(i,m,q):
    p.stdin.write(json.dumps({"jsonrpc":"2.0","id":i,"method":m,"params":q})+"\n");p.stdin.flush()
    while True:
        r=json.loads(p.stdout.readline())
        if r.get("id")==i: return r
try:
    ask(1,"initialize",{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}); p.stdin.write('{"jsonrpc":"2.0","method":"notifications/initialized"}\n')
    for i in range(2,14):
        t=time.time(); r=ask(i,"tools/call",{"name":"computer","arguments":{}}); c=r.get("result",r).get("content",[]); print(round(time.time()-t,2),"s",[(x["type"],(x.get("text") or "")[:90].replace("\n"," / ")) for x in c]); time.sleep(.5)
finally: p.kill(); app.kill(); print(open(R+"/err").read()[-800:])
