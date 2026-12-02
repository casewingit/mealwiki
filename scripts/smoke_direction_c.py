#!/usr/bin/env python3
"""Check the built binary and Vite output on a temporary loopback port, without live integrations."""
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
            probe.bind(('127.0.0.1', 0))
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
            for path in ['/', '/cost/momstouch-cajun-fries', '/pb/gomgom-19860379001263',
                         '/factory/dom-19860379001', '/about', '/methodology', '/privacy', '/terms']:
                html = get(path)
                assert '<h1' in html and '/assets/' in html and 'application/ld+json' in html
                assert '\u00b7' not in html
            assert len(ET.fromstring(get('/sitemap.xml'))) == 638
            assert '/cost/momstouch-cajun-fries' in get('/llms.txt')
            assert len(json.loads(get('/api/v2/overview'))['featured']) == 12
            assert json.loads(get('/api/v2/pb?brand=%EA%B3%B0%EA%B3%B0'))['total'] == 217
            get('/api/health')
            for path in ['/cost/non-existent-slug', '/pb/missing', '/factory/missing', '/missing']:
                assert '404' in get(path, 404)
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
