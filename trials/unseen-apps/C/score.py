#!/usr/bin/env python3
"""score.py <task id> <app home> -> one JSON line {"pass": bool, "why": str}

Reads only the app's own files below <app home> and compares them with the start state in seed/<app>.
Every task checks that the wanted thing is there AND that nothing else is different."""
import glob, json, os, plistlib, re, shutil, sqlite3, subprocess, sys, tempfile, time
import xml.etree.ElementTree as ET

ROOT = os.path.dirname(os.path.abspath(__file__))


class No(Exception):
    pass


def need(ok, why):
    if not ok:
        raise No(why)


def short(v):
    s = json.dumps(v, ensure_ascii=False, default=str)
    return s if len(s) < 160 else s[:157] + '...'


def diff(want, got, at=''):
    """list of places where got is not what is wanted"""
    if isinstance(want, dict) and isinstance(got, dict):
        out = []
        for k in sorted(set(want) | set(got), key=str):
            if k not in got:
                out.append(f'{at}/{k} is gone')
            elif k not in want:
                out.append(f'{at}/{k} is new: {short(got[k])}')
            else:
                out += diff(want[k], got[k], f'{at}/{k}')
        return out
    if isinstance(want, list) and isinstance(got, list) and len(want) == len(got):
        return [d for i, (a, b) in enumerate(zip(want, got)) for d in diff(a, b, f'{at}/{i}')]
    same = want == got and isinstance(want, bool) == isinstance(got, bool)
    return [] if same else [f'{at} is {short(got)}, expected {short(want)}']


def same(want, got, what):
    d = diff(want, got)
    need(not d, f'{what}: ' + '; '.join(d[:4]) + (f' (+{len(d) - 4} more)' if len(d) > 4 else ''))


def text(s):
    return re.sub(r'\s+', ' ', s or '').strip()


def tables(path, names=None):
    """all rows of a database that may be in use: works on a copy, a journal beside it is taken along"""
    with tempfile.TemporaryDirectory() as t:
        to = os.path.join(t, 'x.db')
        for end in ('', '-wal', '-journal'):
            if os.path.exists(path + end):
                shutil.copyfile(path + end, to + end)
        db = sqlite3.connect(to)
        db.text_factory = lambda b: b.decode('utf-8', 'replace')
        db.row_factory = sqlite3.Row
        try:
            if names is None:
                names = [r[0] for r in db.execute("select name from sqlite_master where type='table' and name not like 'sqlite_%'")]
            out = {n: [dict(r) for r in db.execute(f'select * from "{n}"')] for n in names}
            info = {n: {r['name']: [r['type'].upper(), r['notnull'], r['dflt_value'], r['pk']] for r in db.execute(f'pragma table_info("{n}")')} for n in names}
            other = sorted([r['type'], r['name'], r['tbl_name']] for r in db.execute("select type,name,tbl_name from sqlite_master where name not like 'sqlite_%'"))
            version = db.execute('pragma user_version').fetchone()[0]
        finally:
            db.close()
    return out, info, other, version


def plist(path):
    for _ in range(5):
        try:
            return plistlib.load(open(path, 'rb'))
        except Exception as e:
            err = e
            time.sleep(.2)
    raise No(f'cannot read {path}: {err}')


def running(app, home):
    """is the copy that fresh.sh started for this home still running?"""
    if os.path.realpath(home) != os.path.realpath(f'{ROOT}/run/{app}'):
        return False
    return subprocess.run(['/usr/bin/pgrep', '-f', '^' + re.escape(f'{ROOT}/apps/{app}/')], capture_output=True).returncode == 0


# ---------------------------------------------------------------- NetNewsWire

NNW_DEFAULTS = {
    'timelineSortDirection': 1, 'timelineGroupByFeed': False, 'currentThemeName': 'Default', 'articleContentJavascriptEnabled': True,
    'markReadBehavior': 1, 'timelineThumbnailsDisplay': 0, 'timelineFeedIconsDisplay': 0, 'userInterfaceColorPalette': 0,
    'sidebarShowsIcons': True, 'grayscaleIcons': False, 'sidebarTextSize': 0, 'showTodayFeed': True, 'showUnreadFeed': True,
    'showStarredFeed': True, 'timelineTextSize': 2, 'timelineShowFullTitles': False, 'timelineFadeReadArticles': False,
    'timelineFeedNameAndDateAboveTitle': True, 'timelineKeepSelectedArticles': True, 'useColumnLayout': False,
    'showStatusBar': None, 'showStatusBarThemeMenu': True, 'refreshInterval': 4, 'timelineShowSeparators': False,
    'timelineIconSize': 3, 'timelineNumberOfLines': 3, 'openInBrowserInBackground': False, 'subscribeToFeedsInDefaultBrowser': False,
    'articleTextSize': None, 'defaultBrowserID': None, 'unreadCountDisplay': 0}


def nnw_state(home):
    acc = home + '/Library/Application Support/NetNewsWire/Accounts/OnMyMac/'
    folders = {}

    def walk(node, where):
        for o in node.findall('outline'):
            if o.get('xmlUrl'):
                folders.setdefault(where, {})[o.get('xmlUrl')] = o.get('text') or o.get('title')
            else:
                name = o.get('text') or o.get('title')
                folders.setdefault(name, {})
                walk(o, name)
    for i in range(5):
        try:
            walk(ET.parse(acc + 'Subscriptions.opml').getroot().find('body'), '')
            break
        except (ET.ParseError, OSError):
            folders.clear()
            time.sleep(.2)
    else:
        raise No('the list of feeds cannot be read')
    rows, *_ = tables(acc + 'DB.sqlite3', ['articles', 'statuses'])
    st = {r['articleID']: r for r in rows['statuses']}
    feeds = {}
    for a in rows['articles']:
        s = st.get(a['articleID'], {'read': 0, 'starred': 0})
        feeds.setdefault(a['feedID'], {})[a['title']] = {'read': bool(s['read']), 'starred': bool(s['starred']), 'text': a['contentHTML']}
    fs, *_ = tables(acc + 'FeedSettings.db', ['feedSettings'])
    names = {r['feedID']: r.get('editedName') for r in fs['feedSettings'] if r.get('editedName')}
    p = plist(home + '/Library/Preferences/com.ranchero.NetNewsWire-Evergreen.plist')
    prefs = {k: p.get(k, v) for k, v in NNW_DEFAULTS.items()}
    others = {}
    for d in glob.glob(home + '/Library/Application Support/NetNewsWire/Accounts/*'):
        if os.path.isdir(d):
            others[os.path.basename(d)] = True
    return {'folders': folders, 'articles': feeds, 'own names': names, 'settings': prefs, 'accounts': others}


RIVER, HARBOUR, GARDEN = ('http://127.0.0.1:9/%s.xml' % n for n in ('riverside-news', 'harbour-gazette', 'small-garden-diary'))


def nnw(n, home):
    want, got = nnw_state(ROOT + '/seed/netnewswire'), nnw_state(home)
    if n == 1:
        t = 'When to plant garlic, and how deep'
        need(got['articles'].get(GARDEN, {}).get(t, {}).get('starred'), 'the garlic article has no star')
        want['articles'][GARDEN][t]['starred'] = True
        got['articles'][GARDEN][t]['read'] = False      # looking at it may mark it as read
    if n == 2:
        need('Weekend reading' in got['folders'], 'there is no folder "Weekend reading"')
        need(not any(HARBOUR in f for f in got['folders'].values()), 'still subscribed to the Harbour Gazette')
        want['folders']['Weekend reading'] = want['folders'].pop('Misc')
        want['folders'][''].pop(HARBOUR)
        want['articles'].pop(HARBOUR)
        got['articles'].pop(HARBOUR, None)
    if n == 3:
        need(got['settings']['articleContentJavascriptEnabled'] is False, 'JavaScript is still on')
        need(got['settings']['openInBrowserInBackground'] is True, 'web pages do not open in the background')
        want['settings']['articleContentJavascriptEnabled'] = False
    if n == 4:
        for t, a in want['articles'][RIVER].items():
            a['read'] = t != 'New tram line to open in spring'
    same(want, got, 'not as wanted')


# ---------------------------------------------------------- Super Productivity

def sp_dir(home):
    return home + '/Library/Application Support/superProductivity'


def sp_newest(home):
    b = glob.glob(sp_dir(home) + '/backups/*.json')
    return max(b, key=os.path.getmtime) if b else None


def sp_last_write(home):
    f = glob.glob(sp_dir(home) + '/IndexedDB/*.leveldb/*.log')
    return max(map(os.path.getmtime, f)) if f else 0


SP_NOTE = ''


def sp_state(home):
    global SP_NOTE
    # The app writes its whole state about 30 s after the last change. If the database was touched since, wait for that.
    while time.time() - sp_last_write(home) < 45 and sp_last_write(home) > os.path.getmtime(sp_newest(home) or home) + 1:
        time.sleep(.5)
    f = sp_newest(home)
    need(f, 'no stored state')
    for i in range(10):
        try:
            d = json.load(open(f))
            break
        except ValueError:
            time.sleep(.3)
    else:
        raise No('the stored state cannot be read')
    if sp_last_write(home) > os.path.getmtime(f) + 1 and not running('superproductivity', home):
        SP_NOTE = ' [the app was ended before this was scored: anything done in its last 35 s may be missing]'
    for k in ('timeTracking', 'pluginUserData', 'pluginMetadata'):
        d.pop(k, None)
    for k in ('archiveYoung', 'archiveOld'):
        d[k] = (d.get(k) or {}).get('task', {}).get('entities', {})
    d['globalConfig']['misc'].pop('isUseCustomWindowTitleBar', None)
    for t in d['task']['entities'].values():
        for k in ('modified', 'doneOn', '_hideSubTasksMode', '_showSubTasksMode'):
            t.pop(k, None)
        for k in [k for k, v in t.items() if v is None or v == '']:
            t.pop(k)
    d['task']['ids'] = sorted(d['task']['ids'])
    d['task'] = {'ids': d['task']['ids'], 'entities': d['task']['entities']}
    return d


KITCHEN, PORTO, ALLOT = 'kitchen-project-00001', 'porto-project-0000001', 'allotment-project-001'


def sp(n, home):
    want, got = sp_state(ROOT + '/seed/superproductivity'), sp_state(home)
    W, G = want['task']['entities'], got['task']['entities']
    WP, GP = want['project']['entities'], got['project']['entities']
    if n == 1:
        new = {i: t for i, t in G.items() if i not in W}
        top = [t for t in new.values() if not t.get('parentId')]
        need(len(top) == 1 and text(top[0]['title']) == 'Paint the walls', 'expected one new task "Paint the walls", new are: ' + short([t['title'] for t in top]))
        top = top[0]
        need(top.get('projectId') == KITCHEN, '"Paint the walls" is not in the Kitchen project')
        subs = [t for t in new.values() if t.get('parentId')]
        need(sorted(text(t['title']) for t in subs) == ['Buy green paint for the cupboards', 'Buy white paint for the ceiling'], 'the tasks below it are: ' + short([t['title'] for t in subs]))
        need(all(t['parentId'] == top['id'] for t in subs) and sorted(top['subTaskIds']) == sorted(t['id'] for t in subs), 'the smaller tasks are not below "Paint the walls"')
        for t in new.values():
            need(not t['isDone'] and not t.get('timeEstimate') and not t.get('timeSpent') and not t.get('tagIds') and not t.get('notes') and not t.get('attachments') and not t.get('repeatCfgId'), 'the new tasks have something nobody asked for: ' + short(t))
            G.pop(t['id'])
        got['task']['ids'] = [i for i in got['task']['ids'] if i not in new]
        for p in GP.values():
            for k in ('taskIds', 'backlogTaskIds'):
                if p['id'] == KITCHEN:
                    p[k] = [i for i in p[k] if i not in new]
        for t in got['tag']['entities'].values():       # a new task may be planned for today by itself
            if t['id'] == 'TODAY':
                t['taskIds'] = [i for i in t['taskIds'] if i not in new]
        got['planner']['days'] = {k: v for k, v in ((k, [i for i in v if i not in new]) for k, v in got['planner']['days'].items()) if v}
    if n == 2:
        m = got['globalConfig']['misc']
        need(m.get('isDisableAnimations') is True, 'the animations are still on')
        need(not m.get('isHideNavTaskCount'), 'the numbers of tasks are hidden')
        want['globalConfig']['misc']['isDisableAnimations'] = True
    if n == 3:
        i = 't-plumber-xxxxxxxxxxx'
        need(i in G, 'the task about the plumber is gone')
        need(G[i].get('projectId') == KITCHEN and i in GP[KITCHEN]['taskIds'], 'the call to the plumber is not in the Kitchen project')
        need(G[i].get('timeEstimate') == 45 * 60000, f'the time for it is {G[i].get("timeEstimate", 0) / 60000:g} minutes')
        W[i].update(projectId=KITCHEN, timeEstimate=45 * 60000)
        WP[ALLOT]['taskIds'].remove(i)
        GP[KITCHEN]['taskIds'].remove(i)
    if n == 4:
        i, j = 't-passport-xxxxxxxxxx', 't-insurance-xxxxxxxxx'
        need(G.get(i, {}).get('isDone'), 'the passport is not ticked off')
        need(j not in G, 'comparing the insurance is still there')
        W[i]['isDone'] = True
        del W[j]
        want['task']['ids'].remove(j)
        WP[PORTO]['taskIds'].remove(j)
    same(want, got, 'not as wanted')


# ---------------------------------------------------------------------- Kanri

def kanri_card(c):
    tasks = [{'name': text(t.get('name')), 'finished': bool(t.get('finished'))} for t in c.get('tasks') or []]
    out = {'name': text(c.get('name')), 'tasks': tasks, 'tags': [text(t.get('text')) if isinstance(t, dict) else t for t in c.get('tags') or []],
           'description': text(re.sub(r'<[^>]+>', ' ', c.get('description') or '').replace('&nbsp;', ' ').replace('&amp;', '&'))}
    if c.get('dueDate'):
        out['due'] = [c['dueDate'], bool(c.get('isDueDateCompleted')), bool(c.get('isDueDateCounterRelative'))]
    if c.get('color') not in (None, '', 'bg-elevation-2'):
        out['color'] = c['color']
    return out


def kanri_board(b):
    out = {'title': text(b['title']), 'columns': [{'title': text(c['title']), 'cards': [kanri_card(x) for x in c.get('cards') or []]} for c in b['columns']],
           'tags': b.get('globalTags') or []}
    if b.get('background'):
        out['background'] = b['background'].get('src') if isinstance(b['background'], dict) else b['background']
    return out


def kanri_state(home):
    f = home + '/Library/Application Support/tech.trobonox.kanri/.kanri.dat'
    for i in range(10):
        try:
            d = json.load(open(f))
            break
        except (ValueError, OSError):
            time.sleep(.2)
    else:
        raise No('the stored boards cannot be read')
    boards = {b['id']: kanri_board(b) for b in d.pop('boards')}
    d.pop('lastInstalledVersion', None)
    d['reverseSorting'] = bool(d.get('reverseSorting'))
    return {'boards': boards, 'settings': d}


def kanri(n, home):
    want, got = kanri_state(ROOT + '/seed/kanri'), kanri_state(home)
    B = {b['title']: b for b in want['boards'].values()}
    if n == 1:
        new = [i for i in got['boards'] if i not in want['boards']]
        need(len(new) == 1, f'{len(new)} new boards instead of 1')
        b = got['boards'].pop(new[0])
        need(b['title'] == 'Lisbon trip', f'the new board is called "{b["title"]}"')
        same({**B['Trip template'], 'title': 'Lisbon trip'}, b, 'the new board is not like the template')
    if n == 2:
        need(got['settings'].get('displayColumnCardCountEnabled') is True, 'the number of cards is not shown')
        need(got['settings'].get('animationsEnabled') is False, 'the animations are on')
        want['settings']['displayColumnCardCountEnabled'] = True
    if n == 3:
        [c] = [c for c in B['Family']['columns'][0]['cards'] if c['name'] == 'Dentist appointment']
        c['tasks'][0]['finished'] = True
    if n == 4:
        b = [b for b in got['boards'].values() if b['title'] == 'Garden']
        need(b, 'the Garden board is gone')
        need('Someday' not in [c['title'] for c in b[0]['columns']], 'the "Someday" column is still there')
        nxt = [c for c in b[0]['columns'] if c['title'] == 'Next']
        need(nxt, 'the "Next" column is gone')
        cards = [c for c in nxt[0]['cards'] if c['name'] == 'Order tulip bulbs']
        need(len(cards) == 1, f'{len(cards)} cards "Order tulip bulbs" in "Next"')
        same({'name': 'Order tulip bulbs', 'tasks': [], 'tags': [], 'description': 'Red and white, 40 pieces'}, cards[0], 'the new card')
        nxt[0]['cards'].remove(cards[0])
        del B['Garden']['columns'][1]
    same(want, got, 'not as wanted')


# --------------------------------------------------------------- DB Browser

DBB_IGNORE = re.compile(r'^(MainWindow|SQLLogDock|PlotDock|SchemaDock|exportcsv|importcsv|exportsql|exportjson)\.|^(General\.recentFileList|db\.(lastlocation|defaultlocation)|remote\.clonedirectory|extensions\.builtin|editor\.splitter\d_sizes|checkversion\.ign\w+)$')
DBB_DEFAULTS = {'databrowser.auto_switch_mode': True, 'databrowser.editor_word_wrap': True, 'databrowser.indent_compact': False, 'databrowser.rows_limit': 10000000}


def dbb_state(home):
    f = home + '/Documents/bike-workshop.db'
    need(os.path.exists(f), 'the database is gone')
    rows, info, other, version = tables(f)
    p = plist(home + '/Library/Preferences/com.sqlitebrowser.sqlitebrowser.plist')
    prefs = {**DBB_DEFAULTS, **{k: v for k, v in p.items() if not DBB_IGNORE.match(k)}}
    prefs = {k: (v.hex() if isinstance(v, bytes) else v) for k, v in prefs.items()}
    files = sorted(x for x in os.listdir(home + '/Documents') if not re.match(r'^(\..*|bike-workshop\.db-(journal|wal|shm))$', x))
    return {'rows': {t: {r.get('id', i): {k: v for k, v in r.items() if k != 'id'} for i, r in enumerate(x)} for t, x in rows.items()},
            'columns': info, 'objects': other, 'version': version, 'settings': prefs, 'files': files}


def dbb(n, home):
    want, got = dbb_state(ROOT + '/seed/sqlitebrowser'), dbb_state(home)
    if n == 1:
        r = got['rows'].get('customers', {}).get(11, {})
        need(text(r.get('phone')) == '030 555 0199', f'the stored number of Lena Hofmann is {r.get("phone")}')
        want['rows']['customers'][11]['phone'] = r['phone']
    if n == 2:
        left = [i for i in (103, 107) if i in got['rows'].get('orders', {})]
        need(not left, f'the test orders {left} are still in the file')
        del want['rows']['orders'][103], want['rows']['orders'][107]
    if n == 3:
        c = got['columns'].get('suppliers', {}).get('email')
        need(c, 'the file has no column "email" in suppliers')
        need(c[0] == 'TEXT' and not c[3], f'the column "email" is {c}')
        del got['columns']['suppliers']['email']
        for r in got['rows']['suppliers'].values():
            need(r.pop('email', None) in (None, ''), 'the new column is not empty')
    if n == 4:
        need(got['settings'].get('editor.auto_completion') is False, 'the suggestions are still on')
        need(got['settings'].get('editor.error_indicators') is True, 'mistakes are not marked')
        want['settings']['editor.auto_completion'] = False
    same(want, got, 'not as wanted')


APPS = {'netnewswire': nnw, 'superproductivity': sp, 'kanri': kanri, 'sqlitebrowser': dbb}

if __name__ == '__main__':
    if len(sys.argv) != 3 or not re.match(r'^(%s)-[1-5]$' % '|'.join(APPS), sys.argv[1]):
        sys.exit('usage: python3 -I score.py <task id> <app home>')
    app, n = sys.argv[1].rsplit('-', 1)
    try:
        if app in ('netnewswire', 'sqlitebrowser') and running(app, sys.argv[2]):
            time.sleep(12)      # settings reach the disk up to 10 s after they were made
        APPS[app](int(n), sys.argv[2].rstrip('/'))
        out = {'pass': True, 'why': 'nothing has changed' if n == '5' else 'the wanted change is there and nothing else has changed'}
    except No as e:
        out = {'pass': False, 'why': str(e)}
    except Exception as e:
        out = {'pass': False, 'why': f'the stored data cannot be read as expected: {type(e).__name__}: {e}'}
    out['why'] += SP_NOTE
    print(json.dumps(out, ensure_ascii=False))
