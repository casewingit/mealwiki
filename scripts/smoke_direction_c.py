#!/usr/bin/env python3
"""Check the built binary and Vite output on a temporary loopback port, without live integrations."""
from collections import Counter
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import time
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
BACKEND = ROOT / 'backend'


def run(extra_check=None):
    assert (ROOT / 'frontend/dist/index.html').is_file(), 'Build frontend first'
    with tempfile.TemporaryDirectory() as tmp:
        with socket.socket() as probe:
            probe.bind(('127.0.0.1', 18466))
            port = probe.getsockname()[1]
        base = f'http://127.0.0.1:{port}'
        env = dict(PATH=os.environ['PATH'], PUBLIC_BASE_URL=base, APP_PORT=str(port),
                   MEALWIKI_BIND_IP='127.0.0.1', DATABASE_PATH=f'{tmp}/check.db')
        proc = subprocess.Popen([BACKEND / 'target/debug/mealwiki-backend'], cwd=BACKEND,
                                env=env, stdout=subprocess.DEVNULL)
        try:
            def get(path, status=200):
                result = subprocess.check_output(['curl', '--noproxy', '*', '-sS', '--max-time', '5',
                                                  '-w', '\n%{http_code}', base + path], text=True)
                body, code = result.rsplit('\n', 1)
                assert int(code) == status, (path, code)
                return body
            for _ in range(60):
                if proc.poll() is not None:
                    raise RuntimeError('Temporary server exited')
                try:
                    with socket.create_connection(('127.0.0.1', port), timeout=.1):
                        break
                except OSError:
                    time.sleep(.1)
            twins = json.loads((BACKEND / 'src/data/direction_c_seed.json').read_text())['twins']
            types = Counter(row['product_type'] for row in twins)
            categories = Counter(row['category_id'] for row in twins)
            counts = {row['slug']: n if (n := types[row['product_type']]) >= 2 else categories[row['category_id']]
                      for row in twins}
            for path in ['/', '/twins', '/twins/gomgom-roast-ham', '/twins/gomgom-namdo-tteokgalbi',
                         '/factories', '/factories/maniker', '/coupang/meat', '/bulk/momstouch-cajun-fries',
                         '/about', '/methodology', '/privacy', '/terms', '/recipes',
                         '/recipes/edward-lee-shin-ramen', '/recipes/ryu-galbae-jeyuk', '/recipes/yano-shiokonbu-egg']:
                html = get(path)
                assert '<h1' in html and '/assets/' in html
                assert json.loads(html.split('application/ld+json">')[1].split('</script>')[0])['@graph']
                assert not any(x in html for x in [chr(183), 'data-' + 'copy', 'mw-ticker' + '-bar',
                                                   'mw-' + 'versus', '>' + 'vs' + '<', '100%' + ' 일치',
                                                   '쌍' + '둥이', '족' + '보', '쟁여' + '템', '전수' + '조사', '12' + '선',
                                                   '검증' + '된', '원' + '조', '대조' + '군']), path
                if path in ('/', '/twins'):
                    for card in html.split('class="mw-find-card" href="/twins/')[1:]:
                        slug, body = card.split('"', 1)
                        glass = body.split('</a>', 1)[0].split('class="mw-find-glass">', 1)[1]
                        assert '<time' not in glass and f'class="mw-find-label">비슷한 제품 {counts[slug]}종</span>' in glass, slug
                if path == '/':
                    assert 'id="bulk"' not in html and '/#bulk' not in html
                    assert html.count('class="mw-find-card"') == 16
                    assert html.count('class="mw-card mw-pick"') == 3
                    assert 'href="/recipes">전체 6개 보기' in html
                if path.startswith('/recipes'):
                    assert '생성형 이미지' in html
                    if path == '/recipes':
                        assert html.count('class="mw-card mw-pick"') == 6
                    else:
                        assert 'type="checkbox"' in html
                if path == '/twins':
                    assert html.count('class="mw-find-card"') == 77
                    assert 'class="mw-find-photo"' not in html
            grouped = get('/twins/gomgom-flat-tteokgalbi')
            assert grouped.count('<article class="mw-alternative') == 2 and 'mw-alternative is-current' in grouped
            sitemap = get('/sitemap.xml')
            assert len(ET.fromstring(sitemap)) == 148
            assert sitemap.count('/recipes') == 7
            assert '/recipes/nongshim-shin-toowoomba' in get('/llms.txt')
            assert '/bulk/momstouch-cajun-fries' in get('/llms.txt')
            assert json.loads(get('/api/v2/overview'))['stats']['twins_total'] == 77
            assert json.loads(get('/api/v2/twins?filter=coupang'))['total'] == 37
            assert json.loads(get('/api/v2/twins/gomgom-roast-ham'))['pb_report_no'] == '19980476001352'
            get('/calculator')
            get('/api/health')
            get('/cost/momstouch-cajun-fries', 301)
            get('/factory/dom-19830262001', 301)
            for path in ['/cost/missing', '/factory/missing', '/missing', '/recipes/missing', '/api/v2/bulk/missing']:
                get(path, 404)
            if extra_check:
                extra_check(base)
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=3)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()
    print('Local SSR/API/404 checks passed; temporary server stopped.')


if __name__ == '__main__':
    run()
