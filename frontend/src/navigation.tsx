/// <reference types="vite/client" />
// Enhance the actual SSR document instead of maintaining a second rendering of prices or evidence.
import { createRoot, type Root } from 'react-dom/client';
import { useState } from 'react';
import { BRAND } from './constants/brand';

function CopyKeyword({keyword}: {keyword: string}) {
  const [message, setMessage] = useState('');
  async function copy() {
    try {
      await navigator.clipboard.writeText(keyword);
      setMessage('검색어를 복사했어요. 쿠팡 검색창에 붙여 넣으세요.');
    } catch { setMessage(`이 검색어를 선택해 복사하세요: ${keyword}`); }
  }
  return <><button className="mw-btn-primary" onClick={copy}>쿠팡 검색용 상품명 복사</button><span role="status" hidden={!message}>{message}</span></>;
}

let island: Root | undefined;
let pending: AbortController | undefined;
function mount() {
  document.querySelectorAll<HTMLImageElement>('.mw-cta-thumb img').forEach(img => {
    img.addEventListener('error', () => { img.hidden = true; }, {once:true});
    if (img.complete && !img.naturalWidth) img.hidden = true;
  });
  const toggle = document.querySelector<HTMLButtonElement>('.mw-ticker-toggle');
  toggle?.addEventListener('click', () => {
    const paused = toggle.getAttribute('aria-pressed') !== 'true';
    toggle.setAttribute('aria-pressed', String(paused));
    toggle.setAttribute('aria-label', paused ? '롤링 재생' : '롤링 일시정지');
    toggle.closest<HTMLElement>('.mw-ticker-bar')!.dataset.paused = String(paused);
  });
  const slot = document.querySelector<HTMLElement>('[data-copy]');
  if (slot?.dataset.copy) {
    island = createRoot(slot);
    island.render(<CopyKeyword keyword={slot.dataset.copy} />);
  }
}
const headFields = 'title,meta[name="description"],meta[property^="og:"],link[rel="canonical"],script[type="application/ld+json"]';
async function navigate(url: URL, push: boolean) {
  pending?.abort();
  const request = new AbortController();
  pending = request;
  const sameList = document.querySelector('.mw-mode-tabs') && url.pathname === '/';
  try {
    const prefix = import.meta.env.DEV ? '/__document' : '';
    const response = await fetch(prefix + url.pathname + url.search, { signal: request.signal });
    if (!response.ok && response.status !== 404) throw new Error('page unavailable');
    const doc = new DOMParser().parseFromString(await response.text(), 'text/html');
    const page = doc.querySelector('.dc-page');
    if (!page) throw new Error('not a catalog document');
    if (request.signal.aborted) return;
    island?.unmount(); island = undefined;
    document.getElementById('root')!.replaceChildren(page);
    document.head.querySelectorAll(headFields).forEach(el => el.remove());
    doc.head.querySelectorAll(headFields).forEach(el => document.head.append(el));
    if (push) history.pushState(null, '', url);
    mount();
    if (url.hash) document.getElementById(decodeURIComponent(url.hash.slice(1)))?.scrollIntoView();
    else if (!sameList) { window.scrollTo(0,0); document.querySelector<HTMLElement>('main')?.focus({preventScroll:true}); }
  } catch {
    if (request.signal.aborted) return;
    if (!import.meta.env.DEV) { location.assign(url); return; }
    document.getElementById('root')!.textContent = `${BRAND.name}: 개발용 백엔드 연결을 확인해 주세요.`;
  }
}
export function start() {
  mount();
  if (import.meta.env.DEV && !document.querySelector('.dc-page')) void navigate(new URL(location.href), false);
  document.addEventListener('click', e => {
    const a = e.target instanceof Element ? e.target.closest('a') : null;
    if (!a || e.defaultPrevented || e.button || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey || a.target || a.origin !== location.origin || !a.closest('.dc-page')) return;
    if (a.hash && a.pathname === location.pathname && a.search === location.search) return;
    e.preventDefault(); void navigate(new URL(a.href),true);
  });
  document.addEventListener('submit', e => {
    if (!(e.target instanceof HTMLFormElement) || !e.target.matches('.mw-search-row')) return;
    e.preventDefault(); const url = new URL('/',location.href);
    url.searchParams.set('q', String(new FormData(e.target).get('q') ?? '').trim());
    void navigate(url,true);
  });
  window.addEventListener('popstate', () => void navigate(new URL(location.href),false));
}
