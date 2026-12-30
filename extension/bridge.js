// MAIN-world content script: читает состояние плеера SoundCloud и передаёт его
// изолированному content script через window.postMessage.
(() => {
  'use strict';
  if (window.__scDiscordRpcBridgeLoaded) return;
  window.__scDiscordRpcBridgeLoaded = true;

  const TAG = 'sc-discord-rpc';
  const POLL_MS = 1000;
  const HEARTBEAT_MS = 30000;
  const SEEK_TOLERANCE_SEC = 2.5;
  const MEDIA_EVENTS = ['play', 'playing', 'pause', 'ended', 'seeked', 'loadedmetadata', 'durationchange'];

  let audioEl = null;
  let lastSent = null;
  let lastSentAt = 0;
  let publishTimer = 0;

  function isMedia(el) {
    return typeof HTMLMediaElement !== 'undefined' && el instanceof HTMLMediaElement;
  }

  function ensureHooked(el) {
    if (!isMedia(el) || el.__scRpcHooked) return;
    el.__scRpcHooked = true;
    for (const ev of MEDIA_EVENTS) el.addEventListener(ev, onMediaEvent, true);
  }

  function onMediaEvent(ev) {
    const el = ev.target;
    if (!isMedia(el)) return;
    ensureHooked(el);
    if (ev.type === 'play' || ev.type === 'playing') audioEl = el;
    else if (!audioEl) audioEl = el;
    schedulePublish();
  }

  try {
    const proto = HTMLMediaElement.prototype;
    const origPlay = proto.play;
    if (typeof origPlay === 'function' && !proto.__scRpcPlayHooked) {
      proto.__scRpcPlayHooked = true;
      proto.play = function (...args) {
        try {
          ensureHooked(this);
          audioEl = this;
          schedulePublish();
        } catch (_) { /* ignore */ }
        return origPlay.apply(this, args);
      };
    }
  } catch (_) { /* ignore */ }

  for (const ev of MEDIA_EVENTS) {
    window.addEventListener(ev, (e) => {
      if (isMedia(e.target)) onMediaEvent(e);
    }, true);
  }

  // Мгновенная реакция на обновление Media Session метаданных SoundCloud.
  try {
    const ms = navigator.mediaSession;
    if (ms) {
      const proto = Object.getPrototypeOf(ms);
      for (const prop of ['metadata', 'playbackState']) {
        const desc = Object.getOwnPropertyDescriptor(proto, prop);
        if (desc && desc.set && desc.configurable) {
          Object.defineProperty(proto, prop, {
            configurable: true,
            enumerable: desc.enumerable,
            get() { return desc.get.call(this); },
            set(v) {
              desc.set.call(this, v);
              schedulePublish();
            },
          });
        }
      }
    }
  } catch (_) { /* ignore */ }

  function pickArtwork(artwork) {
    if (!artwork || !artwork.length) return '';
    for (let i = artwork.length - 1; i >= 0; i--) {
      const src = artwork[i] && artwork[i].src;
      if (typeof src === 'string' && /^https:\/\//.test(src) && src.length <= 256) return src;
    }
    return '';
  }

  function domInfo() {
    const info = { title: '', artist: '', artwork: '', url: '' };
    try {
      const titleEl = document.querySelector('.playbackSoundBadge__titleLink');
      if (titleEl) {
        info.title = (titleEl.getAttribute('title') || titleEl.textContent || '').trim();
        const href = titleEl.href || '';
        if (/^https:\/\/soundcloud\.com\//.test(href)) info.url = href;
      }
      const artistEl = document.querySelector('.playbackSoundBadge__lightLink');
      if (artistEl) info.artist = (artistEl.getAttribute('title') || artistEl.textContent || '').trim();
      if (!info.artwork) {
        const avatar = document.querySelector('.playbackSoundBadge__avatar span, .playbackSoundBadge__avatar img');
        if (avatar) {
          let bg = avatar.getAttribute('style') || '';
          if (avatar.tagName === 'IMG') bg = 'url("' + (avatar.getAttribute('src') || '') + '")';
          const m = /url\(["']?([^"')]+)["']?\)/.exec(bg);
          if (m) {
            let u = m[1];
            if (u.startsWith('//')) u = 'https:' + u;
            u = u.replace(/-(t\d+x\d+|large|crop|small|mini|tiny|badge)\./, '-t500x500.');
            if (/^https:\/\//.test(u) && u.length <= 256) info.artwork = u;
          }
        }
      }
    } catch (_) { /* ignore */ }
    return info;
  }

  function snapshot() {
    const ms = navigator.mediaSession;
    const md = ms && ms.metadata;
    const dom = domInfo();
    let title = md && md.title ? String(md.title).trim() : '';
    let artist = md && md.artist ? String(md.artist).trim() : '';
    const artwork = pickArtwork(md && md.artwork) || dom.artwork;
    if (!title) title = dom.title;
    if (!artist) artist = dom.artist;

    let playing = false;
    let position = 0;
    let duration = 0;
    if (isMedia(audioEl)) {
      playing = !audioEl.paused && !audioEl.ended;
      position = Number.isFinite(audioEl.currentTime) ? Math.max(0, audioEl.currentTime) : 0;
      duration = Number.isFinite(audioEl.duration) && audioEl.duration > 0 ? audioEl.duration : 0;
    } else if (ms && ms.playbackState === 'playing') {
      playing = true;
    }

    if (!title && !artist) return null;
    if (!title) title = artist;
    return {
      title: title.slice(0, 512),
      artist: artist.slice(0, 512),
      artwork: artwork || '',
      url: dom.url || '',
      playing,
      position: Math.round(position * 1000) / 1000,
      duration: Math.round(duration * 1000) / 1000,
    };
  }

  function send(state) {
    try {
      window.postMessage({ source: TAG, kind: 'state', state }, window.location.origin);
    } catch (_) { /* ignore */ }
  }

  function publish(force) {
    const now = Date.now();
    const s = snapshot();
    if (!s) {
      if (lastSent !== null) {
        lastSent = null;
        lastSentAt = now;
        send(null);
      }
      return;
    }
    const prev = lastSent;
    let need = !!force || !prev;
    if (!need) {
      need = prev.title !== s.title || prev.artist !== s.artist ||
        prev.artwork !== s.artwork || prev.url !== s.url || prev.playing !== s.playing;
    }
    if (!need && prev.playing && s.playing) {
      const expected = prev.position + (now - lastSentAt) / 1000;
      if (Math.abs(s.position - expected) > SEEK_TOLERANCE_SEC) need = true;
    }
    if (!need && !prev.playing && !s.playing && Math.abs(s.position - prev.position) > 1) need = true;
    if (!need && now - lastSentAt >= HEARTBEAT_MS) need = true;
    if (!need) return;
    lastSent = s;
    lastSentAt = now;
    send({ ...s, at: now });
  }

  function schedulePublish() {
    if (publishTimer) return;
    publishTimer = setTimeout(() => {
      publishTimer = 0;
      publish(false);
    }, 60);
  }

  window.addEventListener('message', (ev) => {
    if (ev.source !== window || !ev.data || ev.data.source !== TAG) return;
    if (ev.data.kind === 'request') publish(true);
  });

  setInterval(() => publish(false), POLL_MS);
})();
