// Downloader 下载接管 - Background Service Worker
// 监听浏览器下载事件，取消原生下载并转发到本地下载管理器。

const API_BASE = 'http://127.0.0.1:16888';
const STORAGE_KEY = 'takeoverEnabled';

// 记录已被本扩展处理的下载 ID，避免 onCreated 与确定文件名事件重复处理
const handledDownloads = new Set();

// ---------------- 初始化默认配置 ----------------
chrome.runtime.onInstalled.addListener(async () => {
  const data = await chrome.storage.sync.get(STORAGE_KEY);
  if (data[STORAGE_KEY] === undefined) {
    await chrome.storage.sync.set({ [STORAGE_KEY]: true });
  }
  console.log('[Downloader] 扩展已安装，接管默认开启');
});

// ---------------- 监听下载创建 ----------------
chrome.downloads.onCreated.addListener(async (item) => {
  try {
    const data = await chrome.storage.sync.get(STORAGE_KEY);
    const enabled = data[STORAGE_KEY] !== false;

    if (!enabled) {
      console.log('[Downloader] 接管已关闭，跳过:', item.url);
      return;
    }

    // 只接管 http/https 下载（跳过 data: blob: 等）
    if (!item.url || !/^https?:\/\//i.test(item.url)) {
      return;
    }

    // 避免重复处理
    if (handledDownloads.has(item.id)) {
      return;
    }
    handledDownloads.add(item.id);

    console.log('[Downloader] 接管下载:', item.url);

    // 1. 取消浏览器原生下载
    try {
      await chrome.downloads.cancel(item.id);
      await chrome.downloads.removeFile(item.id).catch(() => {});
    } catch (err) {
      console.warn('[Downloader] 取消原生下载失败:', err);
    }

    // 2. 提取文件名
    const filename = extractFilename(item);

    // 3. 提交到本地下载管理器
    await submitToLocalApp(item.url, filename);

    // 4. 清理已处理记录
    setTimeout(() => handledDownloads.delete(item.id), 5000);
  } catch (err) {
    console.error('[Downloader] 处理下载失败:', err);
  }
});

// 从下载项中提取文件名
function extractFilename(item) {
  // 优先使用建议文件名
  if (item.filename) {
    const parts = item.filename.split(/[\\/]/);
    const name = parts[parts.length - 1];
    if (name) return name;
  }
  // 其次从 URL 解析
  try {
    const url = new URL(item.url);
    const pathname = decodeURIComponent(url.pathname);
    const parts = pathname.split('/');
    const name = parts[parts.length - 1];
    if (name) return name;
  } catch (e) {
    // ignore
  }
  return null;
}

// 提交到本地应用
async function submitToLocalApp(url, filename) {
  try {
    const response = await fetch(`${API_BASE}/api/tasks`, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
      },
      body: JSON.stringify({
        url: url,
        file_name: filename,
      }),
    });

    if (!response.ok) {
      throw new Error(`HTTP ${response.status}`);
    }

    const result = await response.json();
    console.log('[Downloader] 已提交到下载管理器:', result);

    // 通知用户
    chrome.notifications?.create({
      type: 'basic',
      iconUrl: 'icon.png',
      title: '已接管下载',
      message: `已添加到 Downloader: ${filename || '新任务'}`,
    }).catch(() => {});
  } catch (err) {
    console.error('[Downloader] 连接本地服务失败:', err);
    chrome.notifications?.create({
      type: 'basic',
      iconUrl: 'icon.png',
      title: 'Downloader 未运行',
      message: '无法连接本地下载服务，请先启动下载管理器',
    }).catch(() => {});
  }
}

// ---------------- 检查服务状态 ----------------
async function checkService() {
  try {
    const response = await fetch(`${API_BASE}/api/health`, {
      method: 'GET',
      signal: AbortSignal.timeout(2000),
    });
    return response.ok;
  } catch (err) {
    return false;
  }
}

// 供 popup 调用：获取状态
chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (message.action === 'getStatus') {
    Promise.all([
      checkService(),
      chrome.storage.sync.get(STORAGE_KEY),
    ]).then(([online, data]) => {
      sendResponse({
        online: online,
        enabled: data[STORAGE_KEY] !== false,
      });
    });
    return true; // 保持消息通道开放以异步响应
  }

  if (message.action === 'setEnabled') {
    chrome.storage.sync.set({ [STORAGE_KEY]: message.value }, () => {
      sendResponse({ success: true });
    });
    return true;
  }
});
