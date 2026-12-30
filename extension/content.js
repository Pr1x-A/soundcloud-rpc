// Isolated-world content script: принимает состояние от bridge.js и передаёт
// его в service worker расширения.
(() => {
  'use strict';
  const TAG = 'sc-discord-rpc';
  const HEARTBEAT_MS = 30000;
  let last = null;

  function cleanStr(v, max) {
    if (typeof v !== 'string') return '';
    const s = v.trim();
    return s.length > max ? s.slice(0, max) : s;
  }

  function sanitize(s) {
    if (!s || typeof s !== 'object') return null;
    const title = cleanStr(s.title, 512);
    const artist = cleanStr(s.artist, 512);
    if (!title && !artist) return null;
    const artwork = typeof s.artwork === 'string' && /^https:\/\//.test(s.artwork) ? cleanStr(s.artwork, 512) : '';
    const url = typeof s.url === 'string' && /^https:\/\//.test(s.url) ? cleanStr(s.url, 512) : '';
    const position = Number(s.position);
    const duration = Number(s.duration);
    const at = Number(s.at);
    return {
      title,
      artist,
      artwork,
      url,
      playing: !!s.playing,
      position: Number.isFinite(position) ? Math.max(0, position) : 0,
      duration: Number.isFinite(duration) ? Math.max(0, duration) : 0,
      at: Number.isFinite(at) ? at : Date.now(),
    };
  }

  function forward(state) {
    last = state;
    try {
      const p = chrome.runtime.sendMessage({ type: 'sc-state', state });
      if (p && typeof p.catch === 'function') p.catch(() => {});
    } catch (_) { /* extension reloaded / invalidated */ }
  }

  window.addEventListener('message', (ev) => {
    if (ev.source !== window || !ev.data || ev.data.source !== TAG) return;
    if (ev.data.kind === 'state') forward(sanitize(ev.data.state));
  });

  window.addEventListener('pagehide', () => forward(null));

  setInterval(() => {
    if (last) forward(last);
    else window.postMessage({ source: TAG, kind: 'request' }, window.location.origin);
  }, HEARTBEAT_MS);

  window.postMessage({ source: TAG, kind: 'request' }, window.location.origin);
})();
