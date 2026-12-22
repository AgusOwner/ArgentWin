"""Acts on the admins' reactions in the Norbanner Discord server.

Run every few minutes by .github/workflows/discord-reactions.yml. Only
reactions from members with the Administrador role count.

Report forums (reportes-y-fallos, bugs-and-issues), on a post's first message:
  👀  in review: tag "In review" and a note in the thread.
  ✅  approved: opens a GitHub issue from the report, asks Claude to fix it
      (claude-fix.yml, which opens a pull request), tags "Approved".
  ❌  rejected: tag "Rejected", a note, closes the linked issue (if any) and
      closes the post.
  When the linked issue is closed as completed, the post gets "Solved".

🐙┃github channel, on an issue or pull request card:
  👀  label "en revisión" and a comment on GitHub.
  ✅  issue: Claude fixes it (claude-fix.yml). Pull request: merged.
  ❌  closed on GitHub (an issue as "not planned").

Anywhere above, and in every other text channel the bot can read:
  🌐  the bot replies with a translation (English <-> Spanish).

The bot adds the same reaction once it has acted, so nothing is done twice.
Reading posts and cards needs the bot's Message Content Intent.

Usage: python scripts/discord_reactions.py [--dry-run]
Environment: DISCORD_BOT_TOKEN, GITHUB_TOKEN, GITHUB_REPOSITORY.
"""

import html
import json
import os
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

DRY = '--dry-run' in sys.argv
TOKEN = os.environ['DISCORD_BOT_TOKEN']
GH_TOKEN = os.environ['GITHUB_TOKEN']
REPO = os.environ.get('GITHUB_REPOSITORY', 'NobodyNot543/Norbanner')

GUILD = '1583338242122457121'
ADMIN_ROLE = '1583347740283240581'
GITHUB_CHANNEL = '1584751104485494855'
# Staff-only channels are skipped for 🌐 except the GitHub one.
SKIP_TRANSLATE = {'1583338482267590660', '1583346910637330442'}
FORUMS = {
    '1583339005242642502': 'es',  # 🐞┃reportes-y-fallos
    '1584748862000734305': 'en',  # 🐞┃bugs-and-issues
}
TAG_NAMES = {
    'es': {'review': 'En revisión', 'approved': 'Aprobado', 'rejected': 'Rechazado', 'solved': 'Resuelto'},
    'en': {'review': 'In review', 'approved': 'Approved', 'rejected': 'Rejected', 'solved': 'Solved'},
}
TEXT = {
    'es': {
        'review': '👀 **En revisión**: el equipo está revisando este reporte. Te avisaremos aquí cuando decidamos.',
        'approved': '✅ **Aprobado**: el equipo aprobó este reporte y Claude ya está trabajando en el arreglo: {url}\n'
                    'Te avisaremos aquí cuando esté resuelto.',
        'rejected': '❌ **No se hará**: el equipo revisó este reporte y decidió no hacerlo por ahora. ¡Gracias por tomarte el tiempo de reportarlo!',
        'solved': '🎉 **¡Resuelto!** El arreglo ya está en el código de Norbanner y llegará con la próxima versión ({url}).',
        'translation': '🌐 **Traducción**',
    },
    'en': {
        'review': '👀 **In review**: the team is looking at this report. We will let you know here once we decide.',
        'approved': '✅ **Approved**: the team approved this report and Claude is already working on a fix: {url}\n'
                    'We will let you know here once it is solved.',
        'rejected': "❌ **Won't be done**: the team reviewed this report and decided not to do it for now. Thanks for taking the time to report it!",
        'solved': '🎉 **Solved!** The fix is now in Norbanner\'s code and will ship with the next version ({url}).',
        'translation': '🌐 **Translation**',
    },
}
CHECK, EYES, CROSS, GLOBE = '✅', '👀', '❌', '🌐'
LABEL_REVIEW, LABEL_CLAUDE, LABEL_DISCORD = 'en revisión', 'claude', 'discord'


# ---------------------------------------------------------------- HTTP

def request(url, method='GET', body=None, headers=None):
    data = json.dumps(body).encode() if body is not None else None
    for _ in range(5):
        req = urllib.request.Request(url, data=data, method=method, headers={
            'Content-Type': 'application/json', 'User-Agent': 'NorbannerBot (github actions, 1.0)', **(headers or {})})
        try:
            with urllib.request.urlopen(req, timeout=30) as r:
                txt = r.read()
                return json.loads(txt) if txt else {}
        except urllib.error.HTTPError as e:
            txt = e.read().decode('utf-8', 'replace')
            if e.code == 429:
                time.sleep(float(json.loads(txt).get('retry_after', 1)) + 0.3)
                continue
            raise RuntimeError(f'{e.code} {method} {url}: {txt[:300]}') from None
    raise RuntimeError(f'rate limited: {method} {url}')


def discord(method, path, body=None):
    if DRY and method != 'GET':
        print(f'    [dry-run] Discord {method} {path} {json.dumps(body, ensure_ascii=False)[:200] if body else ""}')
        return {}
    return request('https://discord.com/api/v10' + path, method, body, {'Authorization': 'Bot ' + TOKEN})


def github(method, path, body=None):
    if DRY and method != 'GET':
        print(f'    [dry-run] GitHub {method} {path} {json.dumps(body, ensure_ascii=False)[:200] if body else ""}')
        return {'number': 0, 'html_url': f'https://github.com/{REPO}/issues/0'}
    return request(f'https://api.github.com/repos/{REPO}' + path, method, body, {
        'Authorization': 'Bearer ' + GH_TOKEN, 'Accept': 'application/vnd.github+json'})


# ---------------------------------------------------------------- translation

ES_WORDS = set('el la los las de que y en un una por con para no es se lo al del como pero más ya está son también cuando si mi '
               'me hay esto este esta qué porque muy sin sobre todo puedo quiero tengo hace'.split())
EN_WORDS = set('the and of to in is it that for on with as this be are was not but have you i my can when if from at '
               'or by an they there would should could does do what which only all'.split())


def language(text):
    words = re.findall(r"[a-záéíóúñü']+", text.lower())
    es = sum(w in ES_WORDS for w in words)
    en = sum(w in EN_WORDS for w in words)
    if es == en:
        return None
    return 'es' if es > en else 'en'


def clean(text):
    text = re.sub(r'(?s)<!--.*?-->', '', text)
    text = re.sub(r'!\[[^\]]*\]\([^)]*\)|<img[^>]*>', '[imagen]', text)
    return re.sub(r'\n{3,}', '\n\n', text).strip()


def translate(text, target):
    """Translates with MyMemory (free, no account) piece by piece; None on failure."""
    source = 'en' if target == 'es' else 'es'
    out = []
    for line in clean(text).split('\n'):
        if not line.strip() or not re.search(r'[A-Za-z]', line):
            out.append(line)
            continue
        heading = re.match(r'^\s*#{1,6}\s+(.*)$', line)
        if heading:  # translated alone, a "## Title" goes wrong: shown in bold instead
            line = heading.group(1).strip('* ')
        pieces, cur = [], ''
        for sentence in re.split(r'(?<=[.!?])\s+', line):
            if len(cur) + len(sentence) > 450 and cur:
                pieces.append(cur)
                cur = ''
            cur = (cur + ' ' + sentence).strip()
        pieces.append(cur)
        done = []
        for p in pieces:
            q = urllib.parse.urlencode({'q': p[:480], 'langpair': f'{source}|{target}'})
            try:
                d = request('https://api.mymemory.translated.net/get?' + q)
            except RuntimeError as e:
                print('    translation failed:', e)
                return None
            if d.get('responseStatus') != 200 or d.get('quotaFinished'):
                print('    translation refused:', d.get('responseDetails'))
                return None
            # Prefer the machine translation: the shared memory sometimes
            # holds unrelated phrases for short lines.
            mt = [m['translation'] for m in d.get('matches') or [] if 'MT' in str(m.get('created-by', ''))]
            done.append(html.unescape(mt[0] if mt else d['responseData']['translatedText']).strip())
        out.append(f'**{" ".join(done)}**' if heading else ' '.join(done))
    return '\n'.join(out).strip()


# ---------------------------------------------------------------- Discord helpers

_admins = {}


def is_admin(user_id):
    if user_id not in _admins:
        try:
            _admins[user_id] = ADMIN_ROLE in discord('GET', f'/guilds/{GUILD}/members/{user_id}').get('roles', [])
        except RuntimeError:
            _admins[user_id] = False
    return _admins[user_id]


def pending(channel_id, message):
    """The decision reactions an admin added that the bot has not acted on yet."""
    found = set()
    for r in message.get('reactions') or []:
        emoji = r['emoji'].get('name')
        if emoji not in (CHECK, EYES, CROSS, GLOBE) or r.get('me'):
            continue
        users = discord('GET', f'/channels/{channel_id}/messages/{message["id"]}/reactions/'
                               f'{urllib.parse.quote(emoji)}?limit=100')
        if any(not u.get('bot') and is_admin(u['id']) for u in users):
            found.add(emoji)
    return found


def mark(channel_id, message_id, emoji):
    discord('PUT', f'/channels/{channel_id}/messages/{message_id}/reactions/{urllib.parse.quote(emoji)}/@me')


def say(channel_id, content, reply_to=None):
    body = {'content': content[:2000], 'allowed_mentions': {'parse': []}}
    if reply_to:
        body['message_reference'] = {'message_id': reply_to, 'fail_if_not_exists': False}
    return discord('POST', f'/channels/{channel_id}/messages', body)


def reply_translation(channel_id, message_id, text, ui_lang):
    lang = language(text)
    if not lang:
        say(channel_id, f'{TEXT[ui_lang]["translation"]}: no pude saber en qué idioma está este mensaje.', message_id)
        return
    target = 'es' if lang == 'en' else 'en'
    result = translate(text, target)
    if result is None:
        print('    translation unavailable; will retry next run')
        return False
    flag = '🇪🇸 Español' if target == 'es' else '🇬🇧 English'
    say(channel_id, f'{TEXT[ui_lang]["translation"]} · {flag}\n>>> {result[:1900]}', message_id)
    return True


# ---------------------------------------------------------------- GitHub helpers

def ensure_labels():
    have = {l['name'] for l in github('GET', '/labels?per_page=100')}
    for name, color, desc in [(LABEL_REVIEW, 'fbca04', 'El equipo lo está revisando (desde Discord)'),
                              (LABEL_CLAUDE, 'd97757', 'Claude está trabajando en el arreglo'),
                              (LABEL_DISCORD, '5865f2', 'Reporte aprobado en el Discord de Norbanner')]:
        if name not in have:
            github('POST', '/labels', {'name': name, 'color': color, 'description': desc})


def discord_issues():
    """Issues opened from Discord posts, by post id."""
    out = {}
    for page in range(1, 6):
        items = github('GET', f'/issues?labels={urllib.parse.quote(LABEL_DISCORD)}&state=all&per_page=100&page={page}')
        for it in items:
            m = re.search(r'discord-thread:(\d+)', it.get('body') or '')
            if m:
                out[m.group(1)] = it
        if len(items) < 100:
            break
    return out


def ask_claude(number):
    github('POST', '/actions/workflows/claude-fix.yml/dispatches', {'ref': 'main', 'inputs': {'issue': str(number)}})


def comment(number, body):
    github('POST', f'/issues/{number}/comments', {'body': body})


# ---------------------------------------------------------------- forums

def forum_threads():
    threads = [t for t in discord('GET', f'/guilds/{GUILD}/threads/active').get('threads', []) if t['parent_id'] in FORUMS]
    for forum in FORUMS:
        threads += discord('GET', f'/channels/{forum}/threads/archived/public?limit=50').get('threads', [])
    seen, out = set(), []
    for t in threads:
        if t['id'] not in seen and not (t.get('flags', 0) & 2):  # skip the pinned guide
            seen.add(t['id'])
            out.append(t)
    return out


def set_tags(thread, tag_ids, add=(), remove=()):
    tags = [t for t in thread.get('applied_tags', []) if t not in [tag_ids[r] for r in remove]]
    tags += [tag_ids[a] for a in add if tag_ids[a] not in tags]
    tags = tags[:5]
    if tags != thread.get('applied_tags', []):
        discord('PATCH', f'/channels/{thread["id"]}', {'applied_tags': tags})
        thread['applied_tags'] = tags


def open_thread(thread):
    if thread.get('thread_metadata', {}).get('archived'):
        discord('PATCH', f'/channels/{thread["id"]}', {'archived': False})


def handle_forums():
    issues = discord_issues()
    tag_cache = {}
    for thread in forum_threads():
        lang = FORUMS[thread['parent_id']]
        if thread['parent_id'] not in tag_cache:
            forum = discord('GET', f'/channels/{thread["parent_id"]}')
            by_name = {t['name']: t['id'] for t in forum.get('available_tags', [])}
            tag_cache[thread['parent_id']] = {k: by_name.get(v) for k, v in TAG_NAMES[lang].items()}
        tags = tag_cache[thread['parent_id']]
        tid = thread['id']
        issue = issues.get(tid)

        # Solved: the linked issue was closed as completed.
        if issue and issue['state'] == 'closed' and issue.get('state_reason') == 'completed' \
                and tags['solved'] and tags['solved'] not in thread.get('applied_tags', []):
            print(f'  post {tid}: solved by #{issue["number"]}')
            open_thread(thread)
            set_tags(thread, tags, add=['solved'], remove=['review', 'approved'])
            say(tid, TEXT[lang]['solved'].format(url=issue['html_url']))

        try:
            starter = discord('GET', f'/channels/{tid}/messages/{tid}')
        except RuntimeError:
            continue  # the first message was deleted
        todo = pending(tid, starter)
        if not todo:
            continue
        print(f'  post {tid} "{thread["name"]}": {" ".join(sorted(todo))}')
        text = starter.get('content') or ''
        files = [a['url'] for a in starter.get('attachments', [])]

        if GLOBE in todo:
            if text and reply_translation(tid, tid, f'{thread["name"]}\n\n{text}', lang) is not False:
                mark(tid, tid, GLOBE)
        if CHECK in todo and CROSS in todo:
            print('    both ✅ and ❌: waiting for the admin to remove one')
            continue
        if EYES in todo:
            open_thread(thread)
            set_tags(thread, tags, add=['review'])
            say(tid, TEXT[lang]['review'])
            mark(tid, tid, EYES)
        if CHECK in todo:
            if not text and not files:
                print('    empty first message: is the Message Content Intent on? skipping')
                continue
            if not issue:
                body = clean(text) + ''.join(f'\n\n![adjunto]({u})' for u in files)
                body += (f'\n\n---\nReported on Discord by **{starter["author"]["username"]}** · '
                         f'[open the post](https://discord.com/channels/{GUILD}/{tid})\n<!-- discord-thread:{tid} -->')
                issue = github('POST', '/issues', {'title': thread['name'][:250], 'body': body,
                                                   'labels': [LABEL_DISCORD, LABEL_CLAUDE]})
                issues[tid] = issue
            elif issue['state'] == 'closed':
                github('PATCH', f'/issues/{issue["number"]}', {'state': 'open'})
            ask_claude(issue['number'])
            open_thread(thread)
            set_tags(thread, tags, add=['approved'], remove=['review', 'rejected'])
            say(tid, TEXT[lang]['approved'].format(url=issue['html_url']))
            say(GITHUB_CHANNEL, f'📥 **Reporte aprobado en Discord** → issue #{issue["number"]}: {issue["html_url"]}\n'
                                f'🤖 Claude está trabajando en el arreglo. Post: https://discord.com/channels/{GUILD}/{tid}')
            mark(tid, tid, CHECK)
        if CROSS in todo:
            if issue and issue['state'] == 'open':
                github('PATCH', f'/issues/{issue["number"]}', {'state': 'closed', 'state_reason': 'not_planned'})
            open_thread(thread)
            set_tags(thread, tags, add=['rejected'], remove=['review', 'approved'])
            say(tid, TEXT[lang]['rejected'])
            mark(tid, tid, CROSS)
            discord('PATCH', f'/channels/{tid}', {'archived': True, 'locked': True})


# ---------------------------------------------------------------- GitHub channel

def translate_item(reply_to, is_pr, number):
    """🌐 on a card: the whole issue or pull request, from GitHub, in Spanish."""
    item = github('GET', f'/pulls/{number}' if is_pr else f'/issues/{number}')
    name = f'{"PR" if is_pr else "Issue"} #{number}'
    text = f'# {item["title"]}\n\n{clean(item.get("body") or "")}'
    if language(text) == 'es':
        say(GITHUB_CHANNEL, f'🌐 El {name} ya está escrito en español.', reply_to)
        return True
    if len(text) > 3500:  # the free translator allows a limited amount a day
        text = text[:3500].rsplit('\n', 1)[0] + '\n…'
        cut = f'\n-# Traduje el principio; el resto está en {item["html_url"]}'
    else:
        cut = ''
    result = translate(text, 'es')
    if result is None:
        return False
    chunks, cur = [], f'🌐 **Traducción del {name}** · 🇪🇸 Español\n'
    for para in (result + cut).split('\n'):
        if len(cur) + len(para) > 1900:
            chunks.append(cur)
            cur = ''
        cur += para[:1900] + '\n'
    chunks.append(cur)
    for i, chunk in enumerate(chunks[:5]):
        say(GITHUB_CHANNEL, chunk, reply_to if i == 0 else None)
    return True


CARD_URL = re.compile(rf'https://github\.com/{re.escape(REPO)}/(issues|pull)/(\d+)')


def handle_github_channel():
    for msg in discord('GET', f'/channels/{GITHUB_CHANNEL}/messages?limit=100'):
        if not msg.get('reactions'):
            continue
        url = next((e.get('url') for e in msg.get('embeds', []) if e.get('url') and CARD_URL.match(e['url'])), None)
        todo = pending(GITHUB_CHANNEL, msg)
        if not todo:
            continue
        if GLOBE in todo:
            if url:
                kind, number = CARD_URL.match(url).groups()
                if translate_item(msg['id'], kind == 'pull', number):
                    mark(GITHUB_CHANNEL, msg['id'], GLOBE)
            else:
                e = (msg.get('embeds') or [{}])[0]
                text = '\n\n'.join(x for x in [e.get('title', ''), e.get('description', ''), msg.get('content', '')] if x)
                if text and reply_translation(GITHUB_CHANNEL, msg['id'], text, 'es') is not False:
                    mark(GITHUB_CHANNEL, msg['id'], GLOBE)
        todo -= {GLOBE}
        if not url or not todo:
            continue
        kind, number = CARD_URL.match(url).groups()
        is_pr = kind == 'pull'
        print(f'  card {msg["id"]} {"PR" if is_pr else "issue"} #{number}: {" ".join(sorted(todo))}')
        if CHECK in todo and CROSS in todo:
            print('    both ✅ and ❌: waiting for the admin to remove one')
            continue
        item = github('GET', f'/pulls/{number}' if is_pr else f'/issues/{number}')
        name = f'{"PR" if is_pr else "Issue"} #{number}'
        if item.get('state') != 'open':
            say(GITHUB_CHANNEL, f'ℹ️ {name} ya no está abierto en GitHub: no hice nada.', msg['id'])
            for e in todo:
                mark(GITHUB_CHANNEL, msg['id'], e)
            continue
        if EYES in todo:
            github('POST', f'/issues/{number}/labels', {'labels': [LABEL_REVIEW]})
            comment(number, '👀 The team is reviewing this. / El equipo lo está revisando.')
            say(GITHUB_CHANNEL, f'👀 {name} marcado **en revisión** en GitHub.', msg['id'])
            mark(GITHUB_CHANNEL, msg['id'], EYES)
        if CHECK in todo and is_pr:
            try:
                github('PUT', f'/pulls/{number}/merge', {'merge_method': 'merge'})
                say(GITHUB_CHANNEL, f'🟣 {name} **fusionado** en Norbanner.', msg['id'])
            except RuntimeError as e:
                print('    merge failed:', e)
                reason = re.sub(r'^.*?"message":"([^"]+)".*$', r'\1', str(e))
                say(GITHUB_CHANNEL, f'⚠️ No pude fusionar el {name}: {reason[:300]}\nRevísalo en GitHub: {url}', msg['id'])
            mark(GITHUB_CHANNEL, msg['id'], CHECK)
        elif CHECK in todo:
            labels = {l['name'] for l in item.get('labels', [])}
            if LABEL_CLAUDE not in labels:
                github('POST', f'/issues/{number}/labels', {'labels': [LABEL_CLAUDE]})
                ask_claude(number)
                say(GITHUB_CHANNEL, f'🤖 Claude está trabajando en el {name}. Cuando termine, su pull request llegará aquí.', msg['id'])
            else:
                say(GITHUB_CHANNEL, f'🤖 Claude ya estaba trabajando en el {name}.', msg['id'])
            mark(GITHUB_CHANNEL, msg['id'], CHECK)
        if CROSS in todo:
            body = {'state': 'closed'}
            if not is_pr:
                body['state_reason'] = 'not_planned'
            comment(number, "❌ The team decided not to go ahead with this. Thanks! / El equipo decidió no seguir con esto. ¡Gracias!")
            github('PATCH', f'/pulls/{number}' if is_pr else f'/issues/{number}', body)
            say(GITHUB_CHANNEL, f'❌ {name} **cerrado** en GitHub.', msg['id'])
            mark(GITHUB_CHANNEL, msg['id'], CROSS)


# ---------------------------------------------------------------- 🌐 everywhere else

def handle_translations():
    skip = SKIP_TRANSLATE | {GITHUB_CHANNEL}
    for ch in discord('GET', f'/guilds/{GUILD}/channels'):
        if ch['type'] not in (0, 5) or ch['id'] in skip:
            continue
        try:
            messages = discord('GET', f'/channels/{ch["id"]}/messages?limit=50')
        except RuntimeError:
            continue  # the bot cannot read this channel
        for msg in messages:
            if not any(r['emoji'].get('name') == GLOBE and not r.get('me') for r in msg.get('reactions') or []):
                continue
            if GLOBE not in pending(ch['id'], msg):
                continue
            text = msg.get('content') or '\n\n'.join(
                x for e in msg.get('embeds', []) for x in [e.get('title', ''), e.get('description', '')] if x)
            print(f'  🌐 message {msg["id"]} in #{ch["name"]}')
            if text and reply_translation(ch['id'], msg['id'], text, 'es') is not False:
                mark(ch['id'], msg['id'], GLOBE)


def main():
    ensure_labels()
    failed = False
    for step in (handle_forums, handle_github_channel, handle_translations):
        print(step.__name__)
        try:
            step()
        except Exception as e:  # one broken part should not stop the others
            failed = True
            print(f'  ERROR in {step.__name__}: {e}')
    sys.exit(1 if failed else 0)


if __name__ == '__main__':
    main()
