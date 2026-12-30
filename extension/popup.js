'use strict';

const $ = (id) => document.getElementById(id);

function describe(res) {
  if (!res) return { cls: 'err', text: 'Нет ответа от service worker' };
  const s = res.hostStatus;
  if (!res.hostConnected) {
    if (res.hostError) {
      return {
        cls: 'err',
        text: 'Companion недоступен',
        detail: res.hostError + '. Установите его: soundcloud-rpc.exe --install, затем перезагрузите браузер.',
      };
    }
    return { cls: 'idle', text: 'Ожидание трека из SoundCloud', detail: 'Откройте soundcloud.com и включите воспроизведение.' };
  }
  if (!s) return { cls: 'idle', text: 'Подключение к companion…' };
  switch (s.discord) {
    case 'connected':
      return { cls: 'ok', text: 'Discord подключён', detail: s.message || '' };
    case 'discord_not_running':
      return { cls: 'warn', text: 'Discord не запущен', detail: 'Запустите Discord — активность появится автоматически.' };
    case 'no_client_id':
      return { cls: 'err', text: 'Не указан Discord Client ID', detail: s.message || '' };
    case 'error':
      return { cls: 'err', text: 'Ошибка', detail: s.message || '' };
    case 'waiting':
      return { cls: 'idle', text: 'Ожидание трека из SoundCloud', detail: '' };
    default:
      return { cls: 'idle', text: s.message || s.discord || 'Неизвестный статус' };
  }
}

function render(res) {
  const st = describe(res);
  const box = $('status');
  box.className = 'status ' + st.cls;
  box.textContent = '';
  const main = document.createElement('div');
  main.textContent = st.text;
  box.appendChild(main);
  if (st.detail) {
    const d = document.createElement('div');
    d.className = 'detail';
    d.textContent = st.detail;
    box.appendChild(d);
  }

  const trackEl = $('track');
  const cur = res && res.currentState;
  if (!cur) {
    trackEl.hidden = true;
    return;
  }
  trackEl.hidden = false;
  $('title').textContent = cur.title || cur.artist || '';
  $('artist').textContent = cur.artist || '';
  $('playstate').textContent = cur.playing ? 'Играет сейчас' : 'Пауза';
  const art = $('art');
  if (typeof cur.artwork === 'string' && /^https:\/\//.test(cur.artwork)) {
    art.src = cur.artwork;
    art.hidden = false;
  } else {
    art.removeAttribute('src');
    art.hidden = true;
  }
}

function refresh() {
  try {
    chrome.runtime.sendMessage({ type: 'get-status' })
      .then((res) => render(res))
      .catch(() => render(null));
  } catch (_) {
    render(null);
  }
}

$('retry').addEventListener('click', () => {
  try {
    chrome.runtime.sendMessage({ type: 'reconnect' }).then(() => {
      setTimeout(refresh, 350);
    }).catch(() => refresh());
  } catch (_) { /* ignore */ }
  $('status').className = 'status idle';
  $('status').textContent = 'Переподключение…';
});

refresh();
setInterval(refresh, 2000);
