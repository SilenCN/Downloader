// Downloader 浏览器扩展 - 后台脚本
// 同一份逻辑同时兼容：
//   - Chromium 系：Chrome / Edge / Brave / Opera / Vivaldi / Arc / 360 / QQ 等（service_worker）
//   - Firefox 115+（后台事件页 background.scripts）
// 功能：自动接管浏览器下载、右键下载链接/媒体、连通状态徽标与弹窗消息。

// 加载多语言文案（Firefox 由 manifest 先加载；Chromium service worker 用 importScripts）
if (typeof importScripts === 'function' && typeof globalThis.DL_t === 'undefined') {
  try {
    importScripts('i18n.js');
  } catch {
    // 文案文件缺失时回退到键名
  }
}

// 取本地化文案；i18n.js 未加载时回退到键名
function tr(key, vars) {
  return typeof globalThis.DL_t === 'function' ? globalThis.DL_t(key, vars) : key;
}

const API_BASE = 'http://127.0.0.1:16888';
const STORAGE_KEY = 'takeoverEnabled';
const ALARM_NAME = 'downloader-health';
const HEALTH_TTL_MS = 5000;
const OFFLINE_NOTICE_INTERVAL_MS = 60000;

// Firefox 同时暴露 browser 与 chrome；优先使用 browser 以获得 Promise 风格 API
const IS_FIREFOX =
  typeof globalThis.browser !== 'undefined' && !!globalThis.browser.runtime;
const ext = IS_FIREFOX ? globalThis.browser : globalThis.chrome;

// 已处理的下载 ID，避免同一事件被重复接管
const handledDownloads = new Set();
let healthCache = { at: 0, online: false };
let lastOfflineNoticeAt = 0;

// ---------------- 基础工具 ----------------

async function storageGet(key) {
  try {
    return (await ext.storage.sync.get(key)) || {};
  } catch {
    return {};
  }
}

async function storageSet(value) {
  try {
    await ext.storage.sync.set(value);
  } catch {
    // 存储失败不影响本次接管
  }
}

async function isTakeoverEnabled() {
  const data = await storageGet(STORAGE_KEY);
  return data[STORAGE_KEY] !== false;
}

function fetchWithTimeout(url, options = {}, timeoutMs = 2500) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  return fetch(url, { ...options, signal: controller.signal }).finally(() =>
    clearTimeout(timer)
  );
}

function filenameFromUrl(rawUrl) {
  try {
    const url = new URL(rawUrl);
    const path = decodeURIComponent(url.pathname || '');
    const name = path.split('/').filter(Boolean).pop();
    if (name) return name;
  } catch {
    // 无法解析 URL 时交给下载器自行推导文件名
  }
  return null;
}

function extractBrowserFilename(item) {
  const path = item && typeof item.filename === 'string' ? item.filename : '';
  if (path) {
    const parts = path.split(/[\\/]/);
    const name = parts[parts.length - 1];
    if (name) return name;
  }
  return filenameFromUrl(item && item.url);
}

async function notify(title, message) {
  try {
    const options = {
      type: 'basic',
      iconUrl: ext.runtime.getURL('icon.png'),
      title,
      message,
    };
    const result = ext.notifications.create(options);
    if (result && typeof result.catch === 'function') await result.catch(() => {});
  } catch {
    // 用户关闭通知权限时静默失败
  }
}

// 离线提示节流，避免连续点击下载时刷屏
function notifyOfflineOnce(force = false) {
  const now = Date.now();
  if (!force && now - lastOfflineNoticeAt < OFFLINE_NOTICE_INTERVAL_MS) return;
  lastOfflineNoticeAt = now;
  void notify(tr('notifyNotRunning'), tr('notifyNotRunningOffline'));
}

// ---------------- 本地服务通信 ----------------

async function fetchHealth(force = false) {
  const now = Date.now();
  if (!force && now - healthCache.at < HEALTH_TTL_MS) return healthCache.online;
  let online = false;
  try {
    const res = await fetchWithTimeout(
      `${API_BASE}/api/health`,
      { method: 'GET' },
      1500
    );
    online = res.ok;
  } catch {
    online = false;
  }
  healthCache = { at: Date.now(), online };
  return online;
}

// 提交任务到本地下载器；离线时抛出带 offline 标记的错误
async function submitTask(url, filename) {
  let response;
  try {
    response = await fetchWithTimeout(
      `${API_BASE}/api/tasks`,
      {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ url, file_name: filename || null }),
      },
      3000
    );
  } catch (cause) {
    healthCache = { at: Date.now(), online: false };
    const err = new Error(tr('offline'));
    err.offline = true;
    err.cause = cause;
    throw err;
  }

  if (!response.ok) {
    throw new Error(`HTTP ${response.status}`);
  }

  let result = null;
  try {
    result = await response.json();
  } catch {
    result = null;
  }
  if (result && result.ok === 'error') {
    throw new Error(result.message || tr('notifyAddFailed'));
  }
  healthCache = { at: Date.now(), online: true };
  return result && result.data ? result.data : result;
}

async function cancelBrowserDownload(downloadId) {
  try {
    await ext.downloads.cancel(downloadId);
  } catch {
    // 浏览器下载可能已经结束
  }
  try {
    await ext.downloads.removeFile(downloadId);
  } catch {
    // 没有本地临时文件可删除
  }
}

// ---------------- 状态徽标 ----------------

async function setBadge(enabled, online) {
  try {
    const text = enabled ? '●' : '';
    const color = online ? '#22c55e' : '#ef4444';
    const title = !enabled
      ? tr('badgeOff')
      : online
        ? tr('badgeOn')
        : tr('badgeOffline');
    await ext.action.setBadgeText({ text });
    await ext.action.setBadgeBackgroundColor({ color });
    await ext.action.setTitle({ title });
  } catch {
    // 部分浏览器不支持徽标时忽略
  }
}

async function refreshStatus(force = false) {
  const enabled = await isTakeoverEnabled();
  const online = await fetchHealth(force);
  await setBadge(enabled, online);
  return { enabled, online };
}

async function collectStatus() {
  const { enabled, online } = await refreshStatus(true);
  let active = 0;
  let total = 0;
  if (online) {
    try {
      const res = await fetchWithTimeout(
        `${API_BASE}/api/tasks`,
        { method: 'GET' },
        1500
      );
      if (res.ok) {
        const list = await res.json();
        if (Array.isArray(list)) {
          const visible = list.filter((t) => !t.in_trash);
          total = visible.length;
          active = visible.filter(
            (t) => t.state === 'downloading' || t.state === 'queued'
          ).length;
        }
      }
    } catch {
      // 任务数仅用于展示，失败不影响连接状态
    }
  }
  return {
    online,
    enabled,
    active,
    total,
    browser: IS_FIREFOX ? 'firefox' : 'chromium',
  };
}

// ---------------- 自动接管浏览器下载 ----------------

ext.downloads.onCreated.addListener((item) => {
  void handleBrowserDownload(item);
});

async function handleBrowserDownload(item) {
  if (!item || !item.url || !/^https?:\/\//i.test(item.url)) return;
  if (handledDownloads.has(item.id)) return;
  handledDownloads.add(item.id);

  try {
    if (!(await isTakeoverEnabled())) return;

    const filename = extractBrowserFilename(item);

    // 先提交任务，成功后再取消原生下载；失败时保留浏览器原生下载，避免丢文件
    try {
      await submitTask(item.url, filename);
    } catch (err) {
      console.warn('[Downloader] 提交失败，保留浏览器原生下载:', err);
      if (err && err.offline) {
        notifyOfflineOnce();
      } else {
        await notify(
          tr('notifyTakeoverFailed'),
          tr('notifyTakeoverFailedBody', { e: err && err.message ? err.message : err })
        );
      }
      return;
    }

    await cancelBrowserDownload(item.id);
    await notify(tr('notifyTakenOver'), tr('notifyTakenOverBody', { n: filename || tr('newTask') }));
    void refreshStatus(true);
  } finally {
    setTimeout(() => handledDownloads.delete(item.id), 10000);
  }
}

// ---------------- 右键菜单 ----------------

const CONTEXT_MENUS = [
  {
    id: 'downloader-link',
    title: tr('menuLink'),
    contexts: ['link'],
  },
  {
    id: 'downloader-media',
    title: tr('menuMedia'),
    contexts: ['image', 'video', 'audio'],
  },
];

function createContextMenus() {
  for (const menu of CONTEXT_MENUS) {
    try {
      if (IS_FIREFOX) {
        const maybe = ext.contextMenus.create(menu);
        if (maybe && typeof maybe.catch === 'function') maybe.catch(() => {});
      } else {
        ext.contextMenus.create(menu, () => {
          void ext.runtime.lastError;
        });
      }
    } catch {
      // 菜单已存在时忽略
    }
  }
}

function setupContextMenus() {
  try {
    if (IS_FIREFOX) {
      ext.contextMenus
        .removeAll()
        .then(createContextMenus, createContextMenus);
    } else {
      ext.contextMenus.removeAll(() => {
        void ext.runtime.lastError;
        createContextMenus();
      });
    }
  } catch {
    createContextMenus();
  }
}

async function handleContextDownload(url, kind) {
  if (!url || !/^https?:\/\//i.test(url)) {
    await notify(tr('notifyCannotDownload'), tr('notifySchemeOnly', { kind }));
    return;
  }
  const filename = filenameFromUrl(url);
  try {
    await submitTask(url, filename);
    await notify(tr('notifyAdded'), tr('notifyStartBody', { kind, n: filename || url }));
    void refreshStatus(true);
  } catch (err) {
    if (err && err.offline) {
      await notify(tr('notifyNotRunning'), tr('notifyNotRunningStart'));
    } else {
      await notify(tr('notifyAddFailed'), err && err.message ? err.message : String(err));
    }
  }
}

ext.contextMenus.onClicked.addListener((info) => {
  if (info.menuItemId === 'downloader-link') {
    void handleContextDownload(info.linkUrl, tr('kindLink'));
  } else if (info.menuItemId === 'downloader-media') {
    void handleContextDownload(info.srcUrl, tr('kindMedia'));
  }
});

// ---------------- 生命周期与消息 ----------------

function ensureAlarm() {
  try {
    const maybe = ext.alarms.create(ALARM_NAME, { periodInMinutes: 1 });
    if (maybe && typeof maybe.catch === 'function') maybe.catch(() => {});
  } catch {
    // 忽略
  }
}

ext.alarms.onAlarm.addListener((alarm) => {
  if (alarm && alarm.name === ALARM_NAME) {
    void refreshStatus(true);
  }
});

async function initialize() {
  const data = await storageGet(STORAGE_KEY);
  if (data[STORAGE_KEY] === undefined) {
    await storageSet({ [STORAGE_KEY]: true });
  }
  setupContextMenus();
  ensureAlarm();
  await refreshStatus(true);
}

ext.runtime.onInstalled.addListener(() => {
  void initialize();
});

ext.runtime.onStartup.addListener(() => {
  void initialize();
});

async function handleMessage(message) {
  if (!message || typeof message !== 'object') return null;
  if (message.action === 'getStatus') {
    return collectStatus();
  }
  if (message.action === 'setEnabled') {
    const enabled = !!message.value;
    await storageSet({ [STORAGE_KEY]: enabled });
    const status = await refreshStatus(true);
    return { success: true, ...status };
  }
  return null;
}

ext.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (IS_FIREFOX) {
    // Firefox 支持从监听器返回 Promise
    return handleMessage(message);
  }
  handleMessage(message).then(sendResponse, (err) =>
    sendResponse({ error: String(err) })
  );
  return true;
});

// 后台脚本每次被唤醒时刷新一次徽标状态
ensureAlarm();
void refreshStatus(true);
