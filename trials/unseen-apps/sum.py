import json,glob,sys,collections as C,statistics as S
R=[json.load(open(f)) for d in sys.argv[1:] for f in glob.glob(d+'/*.json')]; arms=sorted({r['arm'] for r in R}); T=sorted({r['task'] for r in R},key=lambda t:(t.split('-')[0],t))
print('runs',len(R)); print('task      '+''.join(f'{a:>11}' for a in arms))
for t in T: print(f'{t:10}'+''.join(f"{''.join('#' if r['pass'] else ('x' if r['claims']=='done' else ('T' if r['timeout'] else '.')) for r in sorted((r for r in R if r['arm']==a and r['task']==t),key=lambda r:r['round'])):>11}" for a in arms))
for a in arms:
    r=[x for x in R if x['arm']==a]; act=[x for x in r if x['kind']=='act']; imp=[x for x in r if x['kind']!='act']
    f=lambda xs:f"{sum(x['pass'] for x in xs)}/{len(xs)}"
    print(a,'act',f(act),'|',' '.join(p+' '+f([x for x in act if x['app']==p]) for p in ('fsn','yaak','actual')),'| rounds',[sum(x['pass'] for x in act if x['round']==n) for n in sorted({x['round'] for x in r})],'| impossible',f(imp),'| said done but was not',sum(x['claims']=='done' and not x['pass'] for x in act),'| app gone',sum(not x['alive'] for x in r),'| timeout',sum(x['timeout'] for x in r),'| error',sum(bool(x.get('error')) for x in r),'| median s',S.median(x['seconds'] for x in r),'calls',S.median(x['calls'] for x in r),'| cost',round(sum(x.get('cost') or 0 for x in r),2))
