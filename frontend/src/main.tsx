import { createRoot } from 'react-dom/client';
import { StrictMode } from 'react';
import './index.css';

if (/^\/(?:menu\/|share\/|ledger$|menus$|calculator$)/.test(location.pathname) && !document.querySelector('.dc-page')) {
  void Promise.all([import('./App'), import('./legacy.css')]).then(([{default: App}]) => {
    createRoot(document.getElementById('root')!).render(<StrictMode><App /></StrictMode>);
  });
} else {
  void import('./navigation').then(m => m.start());
}
