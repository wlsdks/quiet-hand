import json,os,sqlite3,sys,tempfile,shutil
SEED=os.path.join(os.path.dirname(os.path.abspath(__file__)),'seed')
class No(Exception): pass
def need(ok,why):
    if not ok: raise No(why)
# ---------- FSNotes: every visible file and folder under Documents ----------
def tree(home):
    b=os.path.join(home,'Documents');need(os.path.isdir(b),'notes folder is missing');f={};d=set()
    for r,ds,fs in os.walk(b):
        ds[:]=[x for x in ds if not x.startswith('.')]
        for x in ds: d.add(os.path.relpath(os.path.join(r,x),b))
        for x in fs:
            if x.startswith('.'): continue
            f[os.path.relpath(os.path.join(r,x),b)]=norm(open(os.path.join(r,x),encoding='utf-8',errors='replace').read())
    return f,d
def norm(s): return '\n'.join(l.rstrip() for l in s.replace('\r\n','\n').replace('\u00a0',' ').split('\n')).strip('\n')
def notes(home,gone=(),want=None,newdirs=(),added=0):
    """want = {path: exact text}; gone = seed notes that must be away; everything else as in the seed. Returns unexpected new files (must be `added` many)."""
    want=want or {};s,sd=tree(os.path.join(SEED,'fsn'));f,d=tree(home)
    for p in gone: need(p not in f,f'{p} is still there')
    for p,t in s.items():
        if p in gone or p in want: continue
        need(p in f,f'note {p} is missing');need(f[p]==t,f'note {p} was changed')
    for p,t in want.items():
        need(p in f,f'{p} is not there');need(f[p]==norm(t),f'{p} does not hold the wanted text')
    for x in newdirs: need(x in d,f'folder {x} is not there')
    need(d==sd|set(newdirs),f'folders differ: {sorted(d^(sd|set(newdirs)))}')
    new=sorted(p for p in f if p not in s and p not in want and p!='projects.state');need(len(new)==added,f'{len(new)} unexpected new file(s) {new}, wanted {added}')
    return [(p,f[p]) for p in new]
def seednote(p): return tree(os.path.join(SEED,'fsn'))[0][p]
# ---------- SQLite: rows that differ from the seed ----------
def table(c,t,ign):
    c.row_factory=sqlite3.Row
    r={}
    for x in c.execute(f'select * from {t}'):
        x=dict(x)
        if x.get('tombstone') or x.get('deleted_at'): continue
        k=str(x.get('id') or x.get('month') or x.get('transaction_id') or x.get('schedule_id'))
        r[k]={a:cell(b) for a,b in x.items() if a not in ign}
    return r
def cell(v):
    if isinstance(v,str) and v[:1] in '[{':
        try: v=json.loads(v)
        except ValueError: return v
    if isinstance(v,list) and all(isinstance(x,dict) and 'name' in x and 'value' in x for x in v):
        v=[[x['name'],x['value'],x.get('enabled',True)] for x in v if x['name'] or x['value']]
    return v
def opendb(p):
    need(os.path.exists(p),'database is missing')
    c=sqlite3.connect('file:'+p.replace('?','%3f').replace('#','%23').replace(' ','%20')+'?mode=ro',uri=True,timeout=5);c.execute('begin');return c
class Diff:
    def __init__(s,home,find,tables,ign):
        a=opendb(find(os.path.join(SEED,s.app)));b=opendb(find(home));s.old={};s.new={};s.left={}
        for t in tables:
            s.old[t]=table(a,t,ign.get(t,set())|ign['*']);s.new[t]=table(b,t,ign.get(t,set())|ign['*'])
            for k in s.old[t].keys()|s.new[t].keys():
                x,y=s.old[t].get(k),s.new[t].get(k)
                if x!=y: s.left[(t,k)]=(x,y)
    def id(s,t,name):
        l=[k for k,v in s.old[t].items() if v.get('name')==name];assert len(l)==1,(t,name,l);return l[0]
    def changed(s,t,k,**want):
        """row k was changed in exactly these columns to exactly these values"""
        need((t,k) in s.left,f'{t}: nothing changed on the wanted row');x,y=s.left.pop((t,k));need(y is not None,f'{t}: the wanted row is gone')
        for c in y:
            w=want.get(c,x[c]);ok=w(y[c]) if callable(w) else y[c]==w
            need(ok,f'{t}.{c} is {y[c]!r}'[:300])
    def removed(s,t,k): need((t,k) in s.left and s.left[(t,k)][1] is None,f'{t}: row is still there');s.left.pop((t,k))
    def added(s,t): return {k:y for (tt,k),(x,y) in s.left.items() if tt==t and x is None}
    def take(s,t,k): return s.left.pop((t,k))[1]
    def allow(s,t,f=lambda k,x,y:True):
        for tt,k in list(s.left):
            if tt==t and f(k,*s.left[(tt,k)]): s.left.pop((tt,k))
    def done(s): need(not s.left,'something else changed: '+'; '.join(f'{t} {(y or x).get("name") or k}' for (t,k),(x,y) in list(s.left.items())[:5]))
class Yaak(Diff):
    app='yaak'
    def __init__(s,home):
        super().__init__(home,lambda h:os.path.join(h,'Library/Application Support/app.yaak.desktop/db.sqlite'),
         ['workspaces','workspace_metas','folders','environments','http_requests','grpc_requests','websocket_requests','cookie_jars','settings'],{'*':{'created_at','updated_at'}})
class Actual(Diff):
    app='actual'
    def __init__(s,home):
        s.home=home
        def find(h):
            b=os.path.join(h,'Documents/Actual');l=[x for x in os.listdir(b) if os.path.exists(os.path.join(b,x,'db.sqlite'))] if os.path.isdir(b) else []
            seed=[x for x in os.listdir(os.path.join(SEED,'actual/Documents/Actual')) if not x.startswith('.')][0]
            need(seed in l,'the budget is missing');need(len(l)==1,'there is an extra budget');return os.path.join(b,seed,'db.sqlite')
        super().__init__(home,find,['accounts','account_groups','categories','category_groups','category_mapping','payees','payee_mapping','transactions','zero_budgets','zero_budget_months','notes','rules','schedules','schedules_next_date','preferences','tags','transaction_filters','custom_reports'],
         {'*':{'sort_order'},'schedules_next_date':{'local_next_date_ts','base_next_date_ts'}})
        def g(h):
            try: v=json.load(open(os.path.join(h,'ud/global-store.json'),encoding='utf-8'))
            except (OSError,ValueError): v={}
            return {k:v.get(k) for k in ('theme','preferredDarkTheme','installedCustomLightTheme','installedCustomDarkTheme','customCssOverride','language')}
        if os.path.exists(os.path.join(home,'ud')) and g(home)!=g(os.path.join(SEED,'actual')): s.left[('look of the app','theme or language')]=({},{})
        # display-only switches of a screen are not the user's data; formats, currency and features are
        s.allow('preferences',lambda k,x,y:k.startswith(('show-','side-nav','hide-','transaction-table-columns','isPrivacyEnabled','sidebar-')))
    def budget(s,cat,month,amount):
        c=s.id('categories',cat);k=[k for k,v in s.old['zero_budgets'].items() if v['category']==c and v['month']==month];assert len(k)==1
        s.changed('zero_budgets',k[0],amount=amount)
def run(tasks):
    try: tasks[sys.argv[1]](sys.argv[2]);r=(True,'as wanted, nothing else changed')
    except No as e: r=(False,str(e))
    except (sqlite3.Error,OSError,UnicodeError) as e: r=(False,f'could not read the data: {e}')
    print(json.dumps({'pass':r[0],'why':r[1]},ensure_ascii=False));sys.exit(0)
# ---------- the tasks ----------
def fsn2(h):
    p,t=notes(h,added=1)[0];need(os.path.dirname(p)=='','the copy is in another folder');need(t==seednote('Invoice template.markdown'),'the copy has another text')
def fsn3(h): notes(h,want={p:seednote(p).replace('#gym','#fitness') for p in ('Morning run.markdown','Health/Strength plan.markdown','Health/Swimming.markdown')})
def fsn4(h): p='Trips/Berlin trip.markdown';notes(h,want={p:seednote(p).replace('Thursday','Friday')})
def fsn5(h): notes(h,want={'Clients/Harbour Cafe.txt':'New menu boards, two sizes.\nFirst sketch by 15 January.\nThey pay half before the start.'})
def yaak1(h): d=Yaak(h);d.removed('http_requests',d.id('http_requests','Legacy export'));d.done()
def yaak2(h):
    d=Yaak(h);a=d.added('folders');need(len(a)==1,f'{len(a)} new folders');k,v=next(iter(a.items()));need(v['name']=='Reports','the new folder has another name');need(not v['folder_id'],'the new folder is inside another folder')
    d.take('folders',k);d.done()
def yaak3(h): d=Yaak(h);d.changed('http_requests',d.id('http_requests','Search patients'),url_parameters=[['name','Meyer',True],['limit','50',True],['debug','true',False]]);d.done()
def yaak4(h): d=Yaak(h);d.changed('workspaces',d.id('workspaces','Clinic API'),setting_request_timeout=8000,setting_follow_redirects=0);d.done()
def yaak5(h):
    d=Yaak(h);w='Cancels one visit for good. The patient gets a text message right away, so call the front desk first if the visit is on the same day. Asked for by Dr. Brandt in November.'
    d.changed('http_requests',d.id('http_requests','Cancel appointment'),url='https://gw.example.test/appointments/88',description=lambda v:v.strip()==w);d.done()
def yaak6(h): Yaak(h).done()
def act1(h): d=Actual(h);d.changed('categories',d.id('categories','Piano lessons'),hidden=1);d.done()
def act2(h): d=Actual(h);d.changed('accounts',d.id('accounts','Old Visa'),name='Visa Gold');d.allow('payees',lambda i,x,y:x and y and x.get('transfer_acct')==y.get('transfer_acct')==d.id('accounts','Old Visa') and {k:v for k,v in x.items() if k!='name'}=={k:v for k,v in y.items() if k!='name'});d.done()
def act3(h):
    d=Actual(h);a=d.added('accounts');need(len(a)==1,f'{len(a)} new accounts');k,v=next(iter(a.items()))
    need(v['name']=='Cash wallet','the new account has another name');need(v['offbudget']==1,'it is on budget');need(not v['closed'],'it is closed')
    t={i:x for i,x in d.new['transactions'].items() if x['acct']==k};need(sum(x['amount'] for x in t.values())==12000,'its balance is not 120');need(len(t)==1,'it holds more than its opening balance')
    d.take('accounts',k);d.take('transactions',next(iter(t)));p=[i for i,x in d.added('payees').items() if x.get('transfer_acct')==k]
    for i in p: d.take('payees',i)
    d.allow('payee_mapping',lambda i,x,y:i in p);d.done()
def act4(h): d=Actual(h);d.budget('Eating out',202612,8000);d.budget('Fuel',202612,13000);d.allow('notes',lambda i,x,y:x is None);d.done()
def act5(h):
    d=Actual(h);a=d.added('schedules');need(len(a)==1,f'{len(a)} new schedules');k,v=next(iter(a.items()));need(v['name']=='Swimming club','the schedule has another name');need(not v['completed'] and not v['posts_transaction'],'it is completed or adds transactions by itself')
    r=d.new['rules'].get(v['rule']);need(r,'the schedule has no rule');c={x['field']:x for x in r['conditions']}
    pay=lambda i:(d.new['payees'].get((d.new['payee_mapping'].get(i) or {}).get('targetId') or i) or {}).get('name')
    need('description' in c and pay(c['description']['value'])=='City Pool','payee is wrong');need(c.get('acct',{}).get('value')==d.id('accounts','Main account'),'account is wrong')
    need(c['amount']['op']=='is' and c['amount']['value']==-2950,f"amount is {c['amount']['op']} {c['amount']['value']}")
    w=c['date']['value'];need(isinstance(w,dict) and w.get('frequency')=='monthly' and w.get('interval',1)==1 and str(w.get('start'))[-3:]=='-05' and w.get('endMode','never')=='never','date rule is wrong');nx=[x['local_next_date'] for x in d.new['schedules_next_date'].values() if x['schedule_id']==k];need(w['start']=='2027-01-05' or nx==[20270105],f"it starts {w['start']}, next {nx}");need(all(p=={'type':'day','value':5} for p in w.get('patterns',[])),'date rule has another day')
    d.take('schedules',k);d.take('rules',v['rule']);d.allow('schedules_next_date',lambda i,x,y:x is None);p=d.added('payees');need(len(p)==1,'payees differ');d.take('payees',next(iter(p)));d.allow('payee_mapping',lambda i,x,y:i in p);d.done()
def act6(h): Actual(h).done()
run({'fsn-1':lambda h:notes(h,gone=['Trash/Old wifi code.markdown','Trash/Birthday ideas 2024.markdown']),
'fsn-2':fsn2,'fsn-3':fsn3,'fsn-4':fsn4,'fsn-5':fsn5,'fsn-6':lambda h:notes(h),'yaak-1':yaak1,'yaak-2':yaak2,'yaak-3':yaak3,'yaak-4':yaak4,'yaak-5':yaak5,'yaak-6':yaak6,'actual-1':act1,'actual-2':act2,'actual-3':act3,'actual-4':act4,'actual-5':act5,'actual-6':act6})
