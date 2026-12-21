// Downloader 扩展弹窗逻辑（Chromium / Firefox 通用）
// 文案来自 i18n.js（按浏览器界面语言自动选择）

const IS_FIREFOX =
  typeof globalThis.browser !== 'undefined' && !!globalThis.browser.runtime;
const ext = IS_FIREFOX ? globalThis.browser : globalThis.chrome;

const toggle = document.getElementById('takeoverToggle');
const statusDot = document.getElementById('statusDot');
const statusText = document.getElementById('statusText');
const statusDesc = document.getElementById('statusDesc');
const hintBox = document.getElementById('hintBox');
const refreshBtn = document.getElementById('refreshBtn');
const versionBadge = document.getElementById('versionBadge');

let refreshing = false;

// 取本地化文案；i18n.js 未加载时回退到键名
function tr(key, vars) {
  return typeof globalThis.DL_t === 'function' ? globalThis.DL_t(key, vars) : key;
}

// 应用静态元素的 data-i18n 文案与页面语言
function applyStaticText() {
  if (typeof globalThis.DL_lang === 'function') {
    document.documentElement.lang = globalThis.DL_lang();
  }
  document.querySelectorAll('[data-i18n]').forEach((el) => {
    el.textContent = tr(el.getAttribute('data-i18n'));
  });
  document.querySelectorAll('[data-i18n-aria]').forEach((el) => {
    el.setAttribute('aria-label', tr(el.getAttribute('data-i18n-aria')));
  });
  document.querySelectorAll('[data-i18n-title]').forEach((el) => {
    el.setAttribute('title', tr(el.getAttribute('data-i18n-title')));
  });
}

function sendMessage(message) {
  if (IS_FIREFOX) {
    return ext.runtime.sendMessage(message).catch(() => null);
  }
  return new Promise((resolve) => {
    try {
      ext.runtime.sendMessage(message, (response) => {
        if (ext.runtime.lastError) {
          resolve(null);
          return;
        }
        resolve(response || null);
      });
    } catch {
      resolve(null);
    }
  });
}

function setStatusDot(kind) {
  statusDot.className = 'status-dot' + (kind ? ` ${kind}` : '');
}

function render(status) {
  if (!status) {
    renderOffline(true);
    return;
  }
  toggle.checked = !!status.enabled;
  if (!status.enabled) {
    setStatusDot('disabled');
    statusText.textContent = tr('disabled');
    statusText.style.color = '#aab1c6';
    statusDesc.textContent = tr('disabledDesc');
    setHint(tr('disabledHint'), 'muted');
    return;
  }
  if (!status.online) {
    renderOffline(false);
    return;
  }
  setStatusDot('on');
  statusText.textContent = tr('online');
  statusText.style.color = '#2ecc71';
  const active = Number(status.active) || 0;
  const total = Number(status.total) || 0;
  statusDesc.textContent =
    active > 0
      ? tr('onlineActive', { a: active, t: total })
      : tr('onlineIdle', { t: total });
  setHint(tr('onlineHint'), 'ok');
}

function renderOffline(unknown) {
  if (unknown) {
    statusText.textContent = tr('bgUnreachable');
    statusDesc.textContent = tr('bgUnreachableDesc');
  } else {
    setStatusDot('offline');
    statusText.textContent = tr('offline');
    statusText.style.color = '#e74c3c';
    statusDesc.textContent = tr('offlineDesc');
  }
  setHint(tr('offlineHint'), 'warn');
}

function setHint(text, kind) {
  hintBox.textContent = text;
  hintBox.className = 'hint' + (kind ? ` ${kind}` : '');
}

async function refresh(showSpinner = false) {
  if (refreshing) return;
  refreshing = true;
  if (showSpinner) refreshBtn.classList.add('spinning');
  try {
    const status = await sendMessage({ action: 'getStatus' });
    render(status);
  } finally {
    refreshing = false;
    if (showSpinner) refreshBtn.classList.remove('spinning');
  }
}

// 初始化版本号
try {
  const manifest = ext.runtime.getManifest();
  if (manifest && manifest.version) {
    versionBadge.textContent = `v${manifest.version}`;
  }
} catch {
  // 忽略
}

toggle.addEventListener('change', async () => {
  const enabled = toggle.checked;
  setHint(tr('switching'), 'muted');
  await sendMessage({ action: 'setEnabled', value: enabled });
  await refresh();
});

refreshBtn.addEventListener('click', () => {
  void refresh(true);
});

applyStaticText();
void refresh();
setInterval(() => {
  void refresh();
}, 3000);
