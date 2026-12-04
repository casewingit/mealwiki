/// <reference types="vite/client" />
// Enhance the actual SSR document instead of maintaining a second rendering of prices or evidence.
import { BRAND } from './constants/brand';
let pending: AbortController | undefined;
let renderedRoute = location.pathname + location.search;
function mount() {
  document.querySelectorAll<HTMLImageElement>('[data-photo]').forEach(img=>{
    img.addEventListener('error',()=>{img.hidden=true},{once:true});
    if(img.complete&&!img.naturalWidth) img.hidden=true;
  });
  const groups=Array.from(document.querySelectorAll<HTMLElement>('[data-filter-group]'));
  groups.forEach(group=>group.addEventListener('click',event=>{
    const button=event.target instanceof Element?event.target.closest<HTMLButtonElement>('button[data-value]'):null;
    if(!button) return;
    group.querySelectorAll('button').forEach(b=>b.setAttribute('aria-pressed',String(b===button)));
    let visible=0;
    document.querySelectorAll<HTMLElement>('[data-row]').forEach(row=>{
      row.hidden=!groups.every(g=>{const val=g.querySelector<HTMLElement>('[aria-pressed=true]')?.dataset.value;return !val||row.getAttribute('data-'+g.dataset.filterGroup)===val;});
      if(!row.hidden) visible++;
    });
    const count=document.querySelector('.mw-table-count');if(count) count.textContent=`${visible}개 상품`;
  }));
}
const headFields = 'title,meta[name="description"],meta[property^="og:"],link[rel="canonical"],script[type="application/ld+json"]';
async function navigate(url: URL, push: boolean) {
  pending?.abort();
  const request = new AbortController();
  pending = request;

  try {
    const prefix = import.meta.env.DEV ? '/__document' : '';
    const response = await fetch(prefix + url.pathname + url.search, { signal: request.signal });
    if (!response.ok && response.status !== 404) throw new Error('page unavailable');
    const doc = new DOMParser().parseFromString(await response.text(), 'text/html');
    const page = doc.querySelector('.dc-page');
    if (!page) throw new Error('not a catalog document');
    if (request.signal.aborted) return;

    document.getElementById('root')!.replaceChildren(page);
    document.head.querySelectorAll(headFields).forEach(el => el.remove());
    doc.head.querySelectorAll(headFields).forEach(el => document.head.append(el));
    if (push) history.pushState(null, '', url);
    renderedRoute = url.pathname + url.search;
    mount();
    if (url.hash) document.getElementById(decodeURIComponent(url.hash.slice(1)))?.scrollIntoView();
    else { window.scrollTo(0,0); document.querySelector<HTMLElement>('main')?.focus({preventScroll:true}); }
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
    if (!a || e.defaultPrevented || e.button || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey || a.pathname === '/calculator' || a.target || a.origin !== location.origin || !a.closest('.dc-page')) return;
    if (a.hash && a.pathname === location.pathname && a.search === location.search) return;
    e.preventDefault(); void navigate(new URL(a.href),true);
  });
  document.addEventListener('submit', e => {
    if (!(e.target instanceof HTMLFormElement) || !e.target.matches('.mw-search-box')) return;
    e.preventDefault(); const url = new URL(e.target.action,location.href);
    url.searchParams.set('q', String(new FormData(e.target).get('q') ?? '').trim());
    void navigate(url,true);
  });
  window.addEventListener('popstate', () => {
    if (location.pathname + location.search === renderedRoute) {
      // Native fragment history should not replace the current document (or close its drawers).
      pending?.abort();
      return;
    }
    void navigate(new URL(location.href),false);
  });
}
