// Downloader 扩展弹窗逻辑

const toggle = document.getElementById('takeoverToggle');
const statusDot = document.getElementById('statusDot');
const statusText = document.getElementById('statusText');
const hintBox = document.getElementById('hintBox');

// 初始化：读取状态
chrome.runtime.sendMessage({ action: 'getStatus' }, (response) => {
  if (chrome.runtime.lastError) {
    setOffline();
    return;
  }
  if (response) {
    toggle.checked = response.enabled;
    if (response.online) {
      setOnline();
    } else {
      setOffline();
    }
  }
});

// 开关切换
toggle.addEventListener('change', () => {
  chrome.runtime.sendMessage({
    action: 'setEnabled',
    value: toggle.checked,
  });
});

function setOnline() {
  statusDot.className = 'status-dot status-online';
  statusText.textContent = '服务在线';
  statusText.style.color = '#2ecc71';
  hintBox.innerHTML = '✓ 本地服务已连接，浏览器下载将自动接管到 Downloader。';
  hintBox.style.borderColor = 'rgba(46, 204, 113, 0.3)';
  hintBox.style.color = '#a8e0be';
}

function setOffline() {
  statusDot.className = 'status-dot status-offline';
  statusText.textContent = '服务离线';
  statusText.style.color = '#e74c3c';
  hintBox.innerHTML = '⚠ 无法连接本地服务，请先启动桌面下载管理器。';
  hintBox.style.borderColor = 'rgba(231, 76, 60, 0.3)';
  hintBox.style.color = '#e8a8a2';
}
