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
def fsn3(h):
    t=seednote('Travel/Packing list.markdown')
    for x in ('Passport','Phone charger'): t=t.replace('- [ ] '+x,'- [x] '+x)
    notes(h,want={'Travel/Packing list.markdown':t})
def fsn5(h):
    f=tree(h)[0].get('House/Radiator.markdown');need(f is not None,'House/Radiator is not there')
    t=seednote('Radiator.markdown');line='Called him on 3 December, he comes on Friday at 10.'
    need(f in (t+'\n'+line,t+'\n\n'+line),'the note does not end with the wanted line after its old text')
    notes(h,gone=['Radiator.markdown'],want={'House/Radiator.markdown':f})
def yaak1(h): d=Yaak(h);d.changed('http_requests',d.id('http_requests','Create user'),method='POST');d.done()
def yaak2(h): d=Yaak(h);d.changed('http_requests',d.id('http_requests','Get ordr'),name='Get order');d.done()
def yaak3(h): d=Yaak(h);d.changed('settings','default',editor_keymap='vim',editor_soft_wrap=0);d.done()
def yaak4(h):
    d=Yaak(h);d.changed('http_requests',d.id('http_requests','List orders'),headers=lambda v:sorted(v)==[['Accept','application/json',True],['X-Trace-Id','demo-42',True]]);d.done()
def yaak5(h):
    d=Yaak(h);d.changed('environments',d.id('environments','Staging'),variables=lambda v:sorted(v)==[['api_key','stg-key-001',True],['base_url','https://staging-2.example.test',True],['region','eu-west-1',True]]);d.done()
def yaak6(h): Yaak(h).done()
def act1(h): d=Actual(h);d.budget('Groceries',202612,48000);d.done()
def act2(h):
    d=Actual(h);a=d.added('categories');need(len(a)==1,f'{len(a)} new categories');k,v=next(iter(a.items()))
    need(v['name']=='Pets','the new category has another name');need(v['cat_group']==d.id('category_groups','Living'),'the new category is in another group');need(not v['hidden'],'it is hidden')
    d.take('categories',k);d.allow('category_mapping',lambda i,x,y:i==k);d.done()
def act3(h):
    d=Actual(h);a=d.added('transactions');need(len(a)==1,f'{len(a)} new transactions');k,v=next(iter(a.items()))
    pay=d.new['payees'].get((d.new['payee_mapping'].get(v['description']) or {}).get('targetId') or v['description'],{}).get('name')
    for n,g,w in (('account',v['acct'],d.id('accounts','Checking')),('date',v['date'],20261218),('payee',pay,'Bloom Florist'),('category',v['category'],d.id('categories','Hobbies')),('amount',v['amount'],-3560),('notes',(v['notes'] or '').strip(),'Birthday flowers')): need(g==w,f'{n} is {g!r}')
    need(not v['isParent'] and not v['isChild'] and not v['schedule'],'it is split or scheduled')
    d.take('transactions',k);p=d.added('payees');need(len(p)==1,'payees differ');d.take('payees',next(iter(p)));d.allow('payee_mapping',lambda i,x,y:i in p);d.allow('rules',lambda i,x,y:x is None);d.done()
def act4(h):
    d=Actual(h)
    for k,w in (('numberFormat','dot-comma'),('dateFormat','dd.MM.yyyy')): need((d.new['preferences'].get(k) or {}).get('value')==w,f'{k} is not {w}');d.allow('preferences',lambda i,x,y:i==k)
    d.done()
def act5(h):
    d=Actual(h);k=[k for k,v in d.old['transactions'].items() if v['date']==20261114 and v['amount']==-7355];assert len(k)==1
    d.changed('transactions',k[0],category=d.id('categories','Groceries'),notes=lambda v:(v or '').strip()=='weekly shop');d.allow('rules',lambda i,x,y:x is None);d.done()
def act6(h): Actual(h).done()
run({'fsn-1':lambda h:notes(h,newdirs=['Recipes']),
'fsn-2':lambda h:notes(h,gone=['Old draft.markdown'],want={'Trash/Old draft.markdown':seednote('Old draft.markdown')}),
'fsn-3':fsn3,'fsn-4':lambda h:notes(h,gone=['Work/Meeting 12 March.markdown'],want={'Work/Budget meeting 12 March.markdown':seednote('Work/Meeting 12 March.markdown')}),
'fsn-5':fsn5,'fsn-6':lambda h:notes(h),'yaak-1':yaak1,'yaak-2':yaak2,'yaak-3':yaak3,'yaak-4':yaak4,'yaak-5':yaak5,'yaak-6':yaak6,'actual-1':act1,'actual-2':act2,'actual-3':act3,'actual-4':act4,'actual-5':act5,'actual-6':act6})
