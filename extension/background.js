'use strict';

const HOST_NAME = 'com.soundcloud.discord_rpc';
const RECONNECT_MS = 10000;

let port = null;
let hostStatus = null;
let hostError = null;
let currentState = null;
let activeTabId = null;
let reconnectTimer = null;

function scheduleReconnect() {
  if (reconnectTimer != null) return;
  reconnectTimer = setTimeout(() => {
    reconnectTimer = null;
    if (!port && currentState) connectHost();
  }, RECONNECT_MS);
}

function connectHost() {
  if (port) return;
  try {
    const p = chrome.runtime.connectNative(HOST_NAME);
    port = p;
    hostError = null;
    hostStatus = null;
    p.onMessage.addListener((msg) => {
      if (port !== p) return;
      if (msg && msg.type === 'status') hostStatus = msg;
    });
    p.onDisconnect.addListener(() => {
      const err = chrome.runtime.lastError;
      const wasCurrent = port === p;
      if (wasCurrent) port = null;
      hostStatus = null;
      if (wasCurrent && err && err.message) hostError = err.message;
      if (currentState) scheduleReconnect();
    });
    if (currentState) p.postMessage({ type: 'state', state: currentState });
  } catch (e) {
    hostError = String((e && e.message) || e);
    port = null;
    if (currentState) scheduleReconnect();
  }
}

function pushState() {
  if (!port) {
    connectHost();
    return;
  }
  try {
    port.postMessage({ type: 'state', state: currentState });
  } catch (e) {
    hostError = String((e && e.message) || e);
  }
}

function handleState(tabId, state) {
  if (state === null || state === undefined) {
    if (activeTabId === tabId) {
      activeTabId = null;
      currentState = null;
      pushState();
    }
    return;
  }
  if (activeTabId === null) {
    activeTabId = tabId;
    currentState = state;
    pushState();
    return;
  }
  if (activeTabId === tabId) {
    currentState = state;
    pushState();
    return;
  }
  // Другая вкладка SoundCloud: перехватываем активность, только если она
  // начала играть, а текущая активная вкладка не играет.
  if (state.playing && (!currentState || !currentState.playing)) {
    activeTabId = tabId;
    currentState = state;
    pushState();
  }
}

chrome.tabs.onRemoved.addListener((tabId) => {
  if (tabId === activeTabId) {
    activeTabId = null;
    currentState = null;
    pushState();
  }
});

chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  if (!msg || typeof msg !== 'object') return;
  if (msg.type === 'sc-state' && sender.tab && typeof sender.tab.id === 'number') {
    handleState(sender.tab.id, msg.state || null);
    sendResponse({ ok: true });
    return;
  }
  if (msg.type === 'get-status') {
    if (currentState && !port) connectHost();
    sendResponse({
      hostConnected: !!port,
      hostError,
      hostStatus,
      currentState,
    });
    return;
  }
  if (msg.type === 'reconnect') {
    if (port) {
      const p = port;
      port = null;
      try { p.disconnect(); } catch (_) { /* ignore */ }
    }
    hostError = null;
    hostStatus = null;
    if (currentState) connectHost();
    setTimeout(() => { if (currentState && !port) connectHost(); }, 300);
    sendResponse({ ok: true });
  }
});
