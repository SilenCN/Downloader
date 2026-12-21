// Downloader 扩展弹窗逻辑（Chromium / Firefox 通用）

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
    statusText.textContent = '接管已关闭';
    statusText.style.color = '#aab1c6';
    statusDesc.textContent = '浏览器将使用原生下载';
    setHint('接管已关闭。打开上方开关后，下载会自动转发到 Downloader。', 'muted');
    return;
  }
  if (!status.online) {
    renderOffline(false);
    return;
  }
  setStatusDot('on');
  statusText.textContent = '服务在线';
  statusText.style.color = '#2ecc71';
  const active = Number(status.active) || 0;
  const total = Number(status.total) || 0;
  statusDesc.textContent =
    active > 0
      ? `127.0.0.1:16888 · 进行中 ${active} · 共 ${total} 个`
      : `127.0.0.1:16888 · 共 ${total} 个任务`;
  setHint('✓ 已连接 Downloader。浏览器下载与右键菜单将自动转发。', 'ok');
}

function renderOffline(unknown) {
  if (unknown) {
    statusText.textContent = '无法连接扩展后台';
    statusDesc.textContent = '请刷新扩展或重新加载';
  } else {
    setStatusDot('offline');
    statusText.textContent = '服务离线';
    statusText.style.color = '#e74c3c';
    statusDesc.textContent = '未连接 127.0.0.1:16888';
  }
  setHint('! 无法连接本地服务，请先启动桌面下载管理器 Downloader。', 'warn');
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
  setHint('正在切换接管状态...', 'muted');
  await sendMessage({ action: 'setEnabled', value: enabled });
  await refresh();
});

refreshBtn.addEventListener('click', () => {
  void refresh(true);
});

void refresh();
setInterval(() => {
  void refresh();
}, 3000);
