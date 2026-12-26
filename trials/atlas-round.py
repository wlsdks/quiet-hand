"""One round of the 20 tasks on a fresh copy, by the ways found in the first try. Truth never comes from the hand."""
import json,os,re,subprocess,sys,time,shutil
S,who,repo=sys.argv[1:4]; T=S+'/trial'; W=f'{S}/walk/walkers/{who}'; P=W+'/projects/shop'; C=W+'/control'; walk=['node',repo+'/scripts/walk/walk.mjs']
def do(*s): return subprocess.run([*walk,'do',who,f'--dir={S}/walk',*s],cwd=repo,capture_output=True,text=True,timeout=40).stdout
def js(b): 
    o=do('js:return ['+b+']'); return json.loads(o[o.index(':')+1:])[0]
def git(*a): return subprocess.run(['git','-c','core.quotepath=off','-C',P,*a],capture_output=True,text=True).stdout
subprocess.run([*walk,'start',who,f'--dir={S}/walk'],cwd=repo,check=True,capture_output=True)
shutil.copytree(repo+'/samples/storefront.ko',P); git('init','-q'); git('config','user.name','t'); git('config','user.email','t@example.com'); git('add','-A'); git('commit','-qm','start')
do('size:1440,900',f'pick:{P}','settle')
pid=open(C+'/pid').read().strip()
h=subprocess.Popen([os.path.expanduser('~/dev/quiet-hand/target/release/quiet-hand'),pid],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
w=subprocess.Popen([T+'/watch',pid],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
acts=[]; n=0; took=[]
def ask(o):
    h.stdin.write(json.dumps(o)+'\n'); h.stdin.flush(); return json.loads(h.stdout.readline())
def look(): return ask({'look':True}).get('text','')
def find(pat,wait=3):
    end=time.time()+wait
    while True:
        for l in look().split('\n'):
            if re.search(pat,l): return int(l.split()[0])
        if time.time()>end: raise LookupError('not seen: '+pat)
        time.sleep(.1)
def act(o):
    global n; n+=1; a=time.time(); r=ask(o); acts.append((a,time.time()))
    if 'refused' in r: raise RuntimeError('refused: '+r['refused'])
    took.append(r['took_ms']); return r
def press(p): return act({'act':'press','part':find(p)})
def write(p,t): return act({'act':'write','part':find(p),'text':t})
def row(name):
    end=time.time()+3
    while time.time()<end:
        g=None
        for l in look().split('\n'):
            if re.search(r'\d+ Group',l): g=int(l.split()[0])
            if f'StaticText = "{name}"' in l and g and re.search('^ {12}',l): return act({'act':'press','part':g})
        time.sleep(.1)
    raise LookupError('no row '+name)
def until(f,s=3):
    end=time.time()+s
    while time.time()<end:
        if f(): return True
        time.sleep(.15)
    return bool(f())
def rd(p): return open(P+'/'+p).read()
def edit(what): press('PopUpButton "편집|Button "편집"'); press(f'MenuItem "{what}')
FIND='TextField "목록에서 개념 찾기"'; tree="document.querySelector('[role=tree]').innerText"
def t1(): press('Button "찾아보기'); return until(lambda: js("document.body.innerText.includes('125 개념')"),8)
def t2(): write(FIND,'쿠폰'); a=until(lambda:'쿠폰 발급' in js(tree) and '회원' not in js(tree)); write(FIND,''); return a and until(lambda:'회원' in js(tree))
def t3(): row('결제'); return until(lambda: js('location.search')=='?p=domain%3Apayment')
# The map is one drawing. Its layout is the same in every fresh copy; the dot was found by eye in a picture of the
# copy, once. The app's window is see-through, so the hand's own picture of it is blank.
DOT=(846,249)
def t4(): act({'act':'key','key':'escape'}); time.sleep(1); act({'act':'press_at','x':DOT[0],'y':DOT[1]}); return until(lambda: js('location.search')=='?p=capability%3Acart')
def t5(): press('Button "개념 검색'); write('ComboBox "이 지도에서 검색"','장바구니'); press(r'StaticText "기능\\n장바구니 손'); return until(lambda: js("[location.search,!!document.querySelector('[role=dialog]')]")==['?p=capability%3Acart',False])
def t6():
    lab="document.querySelector('button[aria-label^=\"지도 보기\"]').ariaLabel"
    press('Button "지도 보기'); press('RadioButton "육각'); a=until(lambda:'육각' in js(lab)); press('Button "지도 보기'); press('RadioButton "평면'); return a and until(lambda:'평면' in js(lab))
def t7():
    press('Button "도메인 추가"'); mark="window.stays=1"; js(mark)
    try: write('TextField "새 도메인 이름"','시험영역')
    except RuntimeError as e: 
        time.sleep(1.5); raise RuntimeError(f'{e}; page restarted: {js("window.stays??null")!=1}')
    act({'act':'key','key':'enter'}); made=lambda: any('시험영역' in rd('domains/'+f) for f in os.listdir(P+'/domains'))
    return until(made) and js("window.stays??null")==1
def t7b():
    if out[-1][1]: return True
    return t7c()
def t7c(): press('Button "개념 추가하기"'); press('RadioButton "도메인"'); write('TextField "개념 이름','시험영역'); press('Button "만들기'); return until(lambda: '시험영역' in ' '.join(os.listdir(P+'/domains')) or any('시험영역' in rd('domains/'+f) for f in os.listdir(P+'/domains')))
def t8(): row('고객지원'); edit('이름 바꾸기'); write('TextField "이름"','고객센터'); press('Button "저장"'); return until(lambda:'display_ko: 고객센터' in rd('domains/support.md'))
def t9(): row('결제'); edit('설명 고치기'); write('TextArea "한 문단','돈이 오가는 일을 맡아요.'); press('Button "저장"'); return until(lambda:'description: 돈이 오가는 일을 맡아요.' in rd('domains/payment.md'))
def t10(): row('회원'); edit('관계 편집'); press('Button "관계 추가"'); write('ComboBox "이어질 개념"','재고'); press('StaticText "재고 도메인'); write('TextArea "의존하는 이유"','가입 선물 재고를 확인해요.'); press('Button "관계 저장"'); return until(lambda:'dependencies: [domains/inventory]' in rd('domains/customer.md'))
def t11(): write(FIND,'찜 목록'); row('찜 목록'); edit('삭제'); press('Button "삭제"'); ok=until(lambda: not os.path.exists(P+'/capabilities/wishlist.md')); write(FIND,''); return ok
def t12():
    write(FIND,'장바구니'); row('장바구니'); press('Button "자세히 보기"'); r=press('Button "본문 편집"'); v=next(p['value'] for p in r['change']['new'] if p['role']=='TextArea' and p['name']=='본문')
    write('TextArea "본문"',v+'\n\n- 시험으로 더한 문장이에요.'); press('Button "저장"'); ok=until(lambda:'- 시험으로 더한 문장이에요.' in rd('capabilities/cart.md')); press('Button "닫기"'); return ok and git('diff','--numstat','capabilities/cart.md').split()[1]=='0'
def t13(): press('Button "지도 보기'); press('Button "문서로 보기"'); press('Button "새 문서"'); press('Button "문서"'); write('TextField "새 문서의 제목','시험문서'); press('Button "만들기'); return until(lambda: os.path.exists(P+'/documents/시험문서.md'))
def t14(): press('Link "위키'); press('Button "자료로 복사"'); return until(lambda: os.path.exists(P+'/sources/architecture/storefront-services.md'))
def t15(): press('"앱 설정 열기'); press('RadioButton "크게"'); return until(lambda: js("document.documentElement.dataset.textSize")=='large')
def t16(): press('RadioButton "English"'); a=until(lambda: js("document.documentElement.lang")=='en'); press('RadioButton "한국어"'); return a and until(lambda: js("document.documentElement.lang")=='ko')
def t17(): press('RadioButton "켬"'); return until(lambda: os.path.exists(C+'/login-item') and open(C+'/login-item').read()=='on')
def t18(): press('Button "온톨로지 폴더'); press('Button "자동화'); press('Button "정해진 규칙으로'); press('Button "허용하고 예약'); return until(lambda: os.path.exists(P+'/.ontology-atlas/map-check-schedule.json') and '지도 점검' in rd('.ontology-atlas/map-check-schedule.json'))
def t19(): press('Link "Git'); write('TextField "커밋 제목"','시험 커밋'); press(r'Button "파일 \d+개 커밋"'); return until(lambda:'시험 커밋' in git('log','--format=%s') and not git('status','--short'))
def t20():
    press('Link "지도'); time.sleep(.6)
    if '"대화"' not in look(): press('Button "닫기"')
    press('Button "대화"'); write('TextArea "메시지"','결제가 바뀌면 무엇이 흔들려?'); press('Link "Git'); press('Link "지도'); return until(lambda: '결제가 바뀌면 무엇이 흔들려?' in js("[...document.querySelectorAll('textarea')].map(e=>e.value)"))
began=time.time(); find('Button "찾아보기',8); out=[]
for k,f in [(str(i),globals()[f't{i}']) for i in range(1,8)]+[('7 by the form',t7b)]+[(str(i),globals()[f't{i}']) for i in range(8,21)]:
    n=0
    try: ok,why=f(),''
    except Exception as e: ok,why=False,f'{type(e).__name__}: {e}'[:200]
    out.append((k,ok,n,why)); print(who,k,'ok' if ok else 'MISS',n,'acts',why,flush=True)
w.stdin.close(); seen=w.stdout.read().split('\n'); h.stdin.close()
inside=lambda kind:sum(any(a<=float(l.split()[1])<=b+.05 for a,b in acts) for l in seen if l.startswith(kind))
took.sort(); print(who,'TOTAL',sum(o[1] for o in out if o[0]!='7 by the form'),'of 20; acts',len(acts),'median',took[len(took)//2],'ms longest',took[-1],'ms; copy in front',sum('COPY' in l for l in seen),'; front app changed',sum(l.startswith('front') for l in seen),'; pointer moved',sum(l.startswith('pointer') for l in seen),'during acts',inside('pointer'),';',seen[-2] if len(seen)>1 else '',f'; {time.time()-began:.0f} s')
