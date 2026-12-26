"""Open every page of both sites in headless Chrome and write down what each one fetches.

    python3 browser.py <site built with the skill> <site built without it>

Each page is opened on a phone screen (360 px wide, 2x) and a desktop screen (1440 px),
left until the network is quiet, then scrolled to the end so pictures marked lazy load
too. The lists go to requests.json; sizes.mjs adds them up with the scale's own
arithmetic. Needs Playwright for Python and a Chrome it can start.
"""
import json, sys, pathlib, functools, threading, http.server, socketserver
from playwright.sync_api import sync_playwright

DIRS = {'with': pathlib.Path(sys.argv[1]), 'without': pathlib.Path(sys.argv[2])}
SITES = {'with': 8301, 'without': 8302}
PAGES = ['index.html', 'menu.html', 'gallery.html', 'visit.html']
VIEWS = {'phone': dict(viewport={'width': 360, 'height': 780}, device_scale_factor=2, is_mobile=True, has_touch=True),
         'desktop': dict(viewport={'width': 1440, 'height': 900}, device_scale_factor=1)}

class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a): pass

def serve(name, port):
    h = functools.partial(Quiet, directory=str(DIRS[name]))
    s = socketserver.ThreadingTCPServer(('127.0.0.1', port), h); s.daemon_threads = True
    threading.Thread(target=s.serve_forever, daemon=True).start()

for n, p in SITES.items(): serve(n, p)
out = {}
with sync_playwright() as pw:
    b = pw.chromium.launch(channel='chrome', args=['--no-sandbox'])
    for name, port in SITES.items():
        for view, opts in VIEWS.items():
            for page_name in PAGES:
                ctx = b.new_context(**opts)
                pg = ctx.new_page()
                seen, outside = [], []
                def on(req, seen=seen, outside=outside, port=port):
                    u = req.url
                    if u.startswith(f'http://127.0.0.1:{port}/'): seen.append(u.split(f':{port}', 1)[1].split('?')[0])
                    elif not u.startswith('data:'): outside.append(u)
                pg.on('request', on)
                pg.goto(f'http://127.0.0.1:{port}/{page_name}', wait_until='networkidle')
                opened = list(dict.fromkeys(seen))
                if page_name == 'index.html':
                    pg.screenshot(path=f'{name}-{view}-home.png')
                h = pg.evaluate('document.documentElement.scrollHeight')
                y = 0
                while y < h:
                    y += 500; pg.mouse.wheel(0, 500); pg.wait_for_timeout(120)
                pg.wait_for_load_state('networkidle')
                scrolled = list(dict.fromkeys(seen))
                if page_name == 'gallery.html':
                    pg.evaluate('window.scrollTo(0,0)'); pg.screenshot(path=f'{name}-{view}-gallery.png')
                out[f'{name}|{view}|{page_name}'] = {'opened': opened, 'scrolled': scrolled, 'outside': outside, 'height': h}
                ctx.close()
    b.close()
json.dump(out, open('requests.json', 'w'), indent=1)
