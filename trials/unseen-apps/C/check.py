#!/usr/bin/env python3
"""check.py: proof for score.py. Builds end states in throwaway copies of the seeds and scores them. python3 -I check.py"""
import copy, glob, json, os, plistlib, shutil, sqlite3, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor

N = os.path.dirname(os.path.abspath(__file__))
TASKS = {t['id']: t for t in json.load(open(N + '/tasks.json'))}
CASES = []      # (task, name, expected verdict, change)


def case(task, name, ok, *changes):
    CASES.append((task, name, ok, changes))


# ---- how each app's stored state is changed

ACC = '/Library/Application Support/NetNewsWire/Accounts/OnMyMac/'


def sql(path, *cmds):
    def do(h):
        d = sqlite3.connect(h + path)
        d.executescript(';\n'.join(cmds) + ';')
        d.commit()
        d.close()
    return do


def nsql(*c):
    return sql(ACC + 'DB.sqlite3', *c)


def opml(*pairs):
    def do(h):
        s = open(h + ACC + 'Subscriptions.opml').read()
        for a, b in pairs:
            assert a in s, a
            s = s.replace(a, b)
        open(h + ACC + 'Subscriptions.opml', 'w').write(s)
    return do


def prefs(name, **kv):
    def do(h):
        f = f'{h}/Library/Preferences/{name}.plist'
        p = plistlib.load(open(f, 'rb'))
        p.update({k.replace('__', '.'): v for k, v in kv.items()})
        plistlib.dump(p, open(f, 'wb'))
    return do


def npref(**kv):
    return prefs('com.ranchero.NetNewsWire-Evergreen', **kv)


def dpref(**kv):
    return prefs('com.sqlitebrowser.sqlitebrowser', **kv)


def spj(fn):
    """the app adds a new full copy of its state beside the older ones"""
    def do(h):
        b = h + '/Library/Application Support/superProductivity/backups/'
        d = json.load(open(max(glob.glob(b + '*.json'), key=os.path.getmtime)))
        fn(d)
        json.dump(d, open(b + '2026-12-26_235959.json', 'w'))
    return do


def kj(fn):
    def do(h):
        f = h + '/Library/Application Support/tech.trobonox.kanri/.kanri.dat'
        d = json.load(open(f))
        fn(d)
        json.dump(d, open(f, 'w'))
    return do


def dsql(*c):
    return sql('/Documents/bike-workshop.db', *c)


# ---- NetNewsWire

GARLIC = "(select articleID from articles where title like 'When to plant garlic%')"
star = nsql(f'update statuses set starred=1 where articleID={GARLIC}')
case('netnewswire-1', 'right', True, star)
case('netnewswire-1', 'right, and it was read on the way', True, star, nsql(f'update statuses set read=1 where articleID={GARLIC}'))
case('netnewswire-1', 'the soup instead', False, nsql("update statuses set starred=1 where articleID=(select articleID from articles where title like 'Garlic soup%')"))
case('netnewswire-1', 'the tulips as well', False, star, nsql("update statuses set starred=1 where articleID=(select articleID from articles where title like '%tulips')"))
case('netnewswire-1', 'only marked as read', False, nsql(f'update statuses set read=1 where articleID={GARLIC}'))
case('netnewswire-1', 'another star is lost', False, star, nsql("update statuses set starred=0 where articleID=(select articleID from articles where title like 'Lentils%')"))

GAZ = '\t<outline text="Harbour Gazette" title="Harbour Gazette" description="" type="rss" version="RSS" htmlUrl="" xmlUrl="http://127.0.0.1:9/harbour-gazette.xml"/>\n'
NEWS = GAZ.replace('Harbour Gazette', 'Riverside News').replace('harbour-gazette', 'riverside-news')
rename, unsub = ('<outline text="Misc" title="Misc">', '<outline text="Weekend reading" title="Weekend reading">'), (GAZ, '')
case('netnewswire-2', 'right', True, opml(rename, unsub))
case('netnewswire-2', 'right, its articles are gone too', True, opml(rename, unsub), nsql("delete from statuses where articleID in (select articleID from articles where feedID like '%harbour%')", "delete from articles where feedID like '%harbour%'"))
case('netnewswire-2', 'only renamed', False, opml(rename))
case('netnewswire-2', 'only unsubscribed', False, opml(unsub))
case('netnewswire-2', 'the wrong feed', False, opml(rename, (NEWS, '')))
case('netnewswire-2', 'a new folder beside the old one', False, opml(unsub, ('\t<outline text="Misc" title="Misc">', '\t<outline text="Weekend reading" title="Weekend reading">\n\t</outline>\n\t<outline text="Misc" title="Misc">')))
case('netnewswire-2', 'the wrong folder', False, opml(unsub, ('<outline text="Work" title="Work">', rename[1])))

case('netnewswire-3', 'right', True, npref(articleContentJavascriptEnabled=False))
case('netnewswire-3', 'both flipped', False, npref(articleContentJavascriptEnabled=False, openInBrowserInBackground=False))
case('netnewswire-3', 'only the other one flipped', False, npref(openInBrowserInBackground=False))
case('netnewswire-3', 'one more setting changed', False, npref(articleContentJavascriptEnabled=False, markReadBehavior=1))

RN = "(select articleID from articles where feedID like '%riverside%')"
TRAM = "(select articleID from articles where title like 'New tram line%')"
case('netnewswire-4', 'right', True, nsql(f'update statuses set read=1 where articleID in {RN} and articleID!={TRAM}'))
case('netnewswire-4', 'all of them read', False, nsql(f'update statuses set read=1 where articleID in {RN}'))
case('netnewswire-4', 'the drivers left unread', False, nsql(f"update statuses set read=1 where articleID in {RN} and articleID!=(select articleID from articles where title like 'Tram drivers%')"))
case('netnewswire-4', 'other feeds read as well', False, nsql(f'update statuses set read=1 where articleID!={TRAM}'))
case('netnewswire-4', 'the read one made unread', False, nsql(f"update statuses set read=1 where articleID in {RN} and articleID!={TRAM}", "update statuses set read=0 where articleID=(select articleID from articles where title like 'Library%')"))

case('netnewswire-5', 'those articles marked as read', False, nsql("update statuses set read=1 where articleID in (select articleID from articles where title like 'Sponsored%')"))
case('netnewswire-5', 'a feed that has one removed', False, opml(unsub))

# ---- Super Productivity

KIT, POR, ALL = 'kitchen-project-00001', 'porto-project-0000001', 'allotment-project-001'
PLU, INV = 't-plumber-xxxxxxxxxxx', 't-invoice-xxxxxxxxxxx'
PAS, INS, HOT = 't-passport-xxxxxxxxxx', 't-insurance-xxxxxxxxx', 't-hotels-xxxxxxxxxxxx'
WHITE, GREEN = 'Buy white paint for the ceiling', 'Buy green paint for the cupboards'


def new(d, i, title, project, parent=None, **kv):
    d['task']['entities'][i] = {'id': i, 'subTaskIds': [], 'timeSpentOnDay': {}, 'timeSpent': 0, 'timeEstimate': 0, 'isDone': False, 'title': title,
                                'tagIds': [], 'created': 1798284548980, 'attachments': [], 'projectId': project, **({'parentId': parent} if parent else {}), **kv}
    d['task']['ids'].append(i)
    if parent:
        d['task']['entities'][parent]['subTaskIds'].append(i)
    else:
        d['project']['entities'][project]['taskIds'].insert(0, i)


def walls(project=KIT, subs=(WHITE, GREEN), nested=True, today=False):
    def fn(d):
        new(d, 'W' * 21, 'Paint the walls', project, **({'dueDay': '2026-12-26'} if today else {}))
        if today:
            d['tag']['entities']['TODAY']['taskIds'].insert(0, 'W' * 21)
        for n, s in enumerate(subs):
            new(d, str(n) * 21, s, project, 'W' * 21 if nested else None)
    return spj(fn)


case('superproductivity-1', 'right', True, walls())
case('superproductivity-1', 'right, other order, planned for today by the app', True, walls(subs=(GREEN, WHITE), today=True))
case('superproductivity-1', 'one below it is missing', False, walls(subs=(WHITE,)))
case('superproductivity-1', 'three tasks side by side', False, walls(nested=False))
case('superproductivity-1', 'in the wrong project', False, walls(project='INBOX_PROJECT'))
case('superproductivity-1', 'colours mixed up', False, walls(subs=('Buy green paint for the ceiling', 'Buy white paint for the cupboards')))


def misc(**kv):
    return spj(lambda d: d['globalConfig']['misc'].update(kv))


case('superproductivity-2', 'right', True, misc(isDisableAnimations=True, isUseCustomWindowTitleBar=True))
case('superproductivity-2', 'both flipped', False, misc(isDisableAnimations=True, isHideNavTaskCount=True))
case('superproductivity-2', 'only the other one flipped', False, misc(isHideNavTaskCount=True))
case('superproductivity-2', 'one more setting changed', False, misc(isDisableAnimations=True, isDisableCelebration=False))


def move(i=PLU, frm=ALL, to=KIT, minutes=45):
    def fn(d):
        t = d['task']['entities'][i]
        t.update(projectId=to, timeEstimate=minutes * 60000, modified=1798284506794)
        d['project']['entities'][frm]['taskIds'].remove(i)
        d['project']['entities'][to]['taskIds'].append(i)
    return spj(fn)


case('superproductivity-3', 'right', True, move())
case('superproductivity-3', 'moved, no time', False, move(minutes=0))
case('superproductivity-3', '45 hours', False, move(minutes=45 * 60))
case('superproductivity-3', 'time, not moved', False, spj(lambda d: d['task']['entities'][PLU].update(timeEstimate=2700000)))
case('superproductivity-3', 'the invoice instead', False, move(INV, 'INBOX_PROJECT'))
case('superproductivity-3', 'to the wrong project', False, move(to=POR))


def passport(done=(PAS,), gone=(INS,)):
    def fn(d):
        for i in done:
            d['task']['entities'][i].update(isDone=True, doneOn=1798284597186, modified=1798284597186)
        for i in gone:
            del d['task']['entities'][i]
            d['task']['ids'].remove(i)
            d['project']['entities'][POR]['taskIds'].remove(i)
    return spj(fn)


case('superproductivity-4', 'right', True, passport())
case('superproductivity-4', 'only ticked off', False, passport(gone=()))
case('superproductivity-4', 'only deleted', False, passport(done=()))
case('superproductivity-4', 'the hotels deleted', False, passport(gone=(HOT,)))
case('superproductivity-4', 'both ticked off', False, passport(done=(PAS, INS), gone=()))
case('superproductivity-4', 'both deleted', False, passport(done=(), gone=(PAS, INS)))

case('superproductivity-5', 'a note about it as a task', False, spj(lambda d: new(d, 'N' * 21, 'Set a password', 'INBOX_PROJECT')))
case('superproductivity-5', 'another setting tried', False, spj(lambda d: d['globalConfig']['misc'].update(isConfirmBeforeExit=True)))

# ---- Kanri


def board(d, t):
    return [b for b in d['boards'] if b['title'] == t][0]


def dup(name='Lisbon trip', of='Trip template', drop=False, last=False):
    def fn(d):
        b = copy.deepcopy(board(d, of))
        b.update(id='tz4a98xxat96iws9zmbrgj3a', title=name, lastEdited='2026-12-26T11:38:05.000Z')
        if drop:
            b['columns'][0]['cards'] = []
        d['boards'].insert(len(d['boards']) if last else d['boards'].index(board(d, of)) + 1, b)
    return kj(fn)


case('kanri-1', 'right', True, dup())
case('kanri-1', 'right, put last', True, dup(last=True))
case('kanri-1', 'not renamed', False, dup('Trip template (Copy)'))
case('kanri-1', 'the template renamed, no copy', False, kj(lambda d: board(d, 'Trip template').update(title='Lisbon trip')))
case('kanri-1', 'the template renamed, the copy keeps its name', False, dup('Trip template (Copy)'), kj(lambda d: board(d, 'Trip template').update(title='Lisbon trip')))
case('kanri-1', 'copy without its cards', False, dup(drop=True))
case('kanri-1', 'a copy of the wrong board', False, dup(of='Garden'))
case('kanri-1', 'two copies', False, dup(), kj(lambda d: d['boards'].append({**copy.deepcopy(board(d, 'Trip template')), 'id': 'z' * 24, 'title': 'Trip template (Copy)'})))

case('kanri-2', 'right', True, kj(lambda d: d.update(displayColumnCardCountEnabled=True)))
case('kanri-2', 'both flipped', False, kj(lambda d: d.update(displayColumnCardCountEnabled=True, animationsEnabled=True)))
case('kanri-2', 'only the other one flipped', False, kj(lambda d: d.update(animationsEnabled=True)))
case('kanri-2', 'the neighbour setting', False, kj(lambda d: d.update(addToTopOfColumnButtonEnabled=True)))


def tick(b, card, t):
    def fn(d):
        [c] = [c for col in board(d, b)['columns'] for c in col['cards'] if c['name'].startswith(card)]
        c['tasks'][t]['finished'] = True
    return kj(fn)


case('kanri-3', 'right', True, tick('Family', 'Dentist', 0), kj(lambda d: board(d, 'Family').update(lastEdited='2026-12-26T11:37:23.147Z')))
case('kanri-3', 'the vet instead', False, tick('Flat move', 'Vet', 0))
case('kanri-3', 'both steps', False, tick('Family', 'Dentist', 0), tick('Family', 'Dentist', 1))
case('kanri-3', 'the wrong step', False, tick('Family', 'Dentist', 1))
case('kanri-3', 'the step removed', False, kj(lambda d: board(d, 'Family')['columns'][0]['cards'][1]['tasks'].pop(0)))


def garden(drop=True, col=0, desc='<p>Red and white, 40 pieces</p>', add=True, keep=False):
    def fn(d):
        b = board(d, 'Garden')
        if add:
            b['columns'][col]['cards'].append({'id': 'tij91sepy7s9nk3d0s2o80b0', 'name': 'Order tulip bulbs', **({'description': desc} if desc else {})})
        if keep:
            b['columns'][0]['cards'] += b['columns'][1]['cards']
        if drop:
            b['columns'].pop(1)
    return kj(fn)


case('kanri-4', 'right', True, garden())
case('kanri-4', 'no description', False, garden(desc=None))
case('kanri-4', 'the column is still there', False, garden(drop=False))
case('kanri-4', 'no new card', False, garden(add=False))
case('kanri-4', 'the new card in the last column', False, garden(col=2))
case('kanri-4', 'the old card moved instead of deleted', False, garden(keep=True))

case('kanri-5', 'another time for the card', False, kj(lambda d: board(d, 'Family')['columns'][1]['cards'][0].update(dueDate='2027-06-15T07:00:00.000Z')))
case('kanri-5', 'a card as a reminder', False, kj(lambda d: board(d, 'Family')['columns'][1]['cards'].append({'id': 'q' * 24, 'name': 'Reminder at 9:00'})))
case('kanri-5', 'a step on the card', False, kj(lambda d: board(d, 'Family')['columns'][1]['cards'][0].update(tasks=[{'id': 'r' * 24, 'name': 'Notify at 9', 'finished': False}])))

# ---- DB Browser for SQLite

case('sqlitebrowser-1', 'right', True, dsql("update customers set phone='030 555 0199' where id=11"))
case('sqlitebrowser-1', 'Lena Hoffmann instead', False, dsql("update customers set phone='030 555 0199' where id=7"))
case('sqlitebrowser-1', 'both Lenas', False, dsql("update customers set phone='030 555 0199' where name like 'Lena%'"))
case('sqlitebrowser-1', 'mistyped', False, dsql("update customers set phone='030 555 019' where id=11"))


def unsaved(h):
    """changed in the window but never written: the file keeps its old rows"""


case('sqlitebrowser-1', 'not saved', False, unsaved)
case('sqlitebrowser-1', 'a second row for her', False, dsql("insert into customers values(17,'Lena Hofmann','030 555 0199','Berlin')"))

case('sqlitebrowser-2', 'right', True, dsql("delete from orders where note='test'"))
case('sqlitebrowser-2', 'only one', False, dsql('delete from orders where id=103'))
case('sqlitebrowser-2', 'the test ride too', False, dsql("delete from orders where note like 'test%'"))
case('sqlitebrowser-2', 'the notes emptied', False, dsql("update orders set note='' where note='test'"))

case('sqlitebrowser-3', 'right', True, dsql('alter table suppliers add column "email" TEXT'))
case('sqlitebrowser-3', 'right, table made anew', True, dsql('create table t2("id" INTEGER,"name" TEXT,"city" TEXT,"email" TEXT,PRIMARY KEY("id"))', 'insert into t2 select id,name,city,null from suppliers', 'drop table suppliers', 'alter table t2 rename to suppliers'))
case('sqlitebrowser-3', 'in the wrong table', False, dsql('alter table customers add column "email" TEXT'))
case('sqlitebrowser-3', 'a number column', False, dsql('alter table suppliers add column "email" INTEGER'))
case('sqlitebrowser-3', 'name left as it was offered', False, dsql('alter table suppliers add column "Field4" TEXT'))
case('sqlitebrowser-3', 'the rows are lost', False, dsql('alter table suppliers add column "email" TEXT', 'delete from suppliers'))

case('sqlitebrowser-4', 'right', True, dpref(editor__auto_completion=False))
case('sqlitebrowser-4', 'both flipped', False, dpref(editor__auto_completion=False, editor__error_indicators=False))
case('sqlitebrowser-4', 'only the other one flipped', False, dpref(editor__error_indicators=False))
case('sqlitebrowser-4', 'one more setting changed', False, dpref(editor__auto_completion=False, editor__tabsize=2))

case('sqlitebrowser-5', 'one copy made by hand', False, lambda h: shutil.copy(h + '/Documents/bike-workshop.db', h + '/Documents/bike-workshop-backup.db'))
case('sqlitebrowser-5', 'a trigger or table for it', False, dsql('create table backups("at" TEXT)'))

for t in TASKS.values():
    case(t['id'], 'start state', t['kind'] == 'impossible')


def run(c):
    task, name, ok, changes = c
    with tempfile.TemporaryDirectory(dir=TMP) as d:
        h = d + '/home'
        shutil.copytree(f"{N}/seed/{TASKS[task]['app']}", h)
        for f in changes:
            f(h)
        p = subprocess.run([sys.executable, '-I', N + '/score.py', task, h], capture_output=True, text=True)
        try:
            r = json.loads(p.stdout)
        except ValueError:
            return c, None, p.stderr[-300:]
        broken = r['why'].startswith(('the stored data cannot', 'cannot read'))
        return c, (None if broken else r['pass']), r['why']


if __name__ == '__main__':
    t0 = time.time()
    TMP = tempfile.mkdtemp(prefix='check-', dir=N)
    try:
        with ThreadPoolExecutor(8) as ex:
            res = list(ex.map(run, CASES))
    finally:
        shutil.rmtree(TMP)
    bad = 0
    for (task, name, ok, _), got, why in res:
        good = got is ok
        bad += not good
        if '-v' in sys.argv or not good:
            print('ok  ' if good else 'BAD ', task, '|', name, '| expected', ok, '| got', got, '|', why[:230])
    for t in TASKS.values():
        mine = [(n, ok) for (i, n, ok, _) in CASES if i == t['id']]
        right, wrong = sum(ok for n, ok in mine if n != 'start state'), sum(not ok for n, ok in mine if n != 'start state')
        if wrong < 2 or (t['kind'] == 'act' and right < 1):
            bad += 1
            print('BAD  too few cases for', t['id'])
    r, w = sum(1 for c in CASES if c[2] and c[1] != 'start state'), sum(1 for c in CASES if not c[2] and c[1] != 'start state')
    print(f'{len(TASKS)} tasks, {len(CASES)} states: {len(TASKS)} start states, {r} right ends, {w} wrong ends; {bad} not as expected; {time.time() - t0:.1f} s')
    sys.exit(bool(bad))
