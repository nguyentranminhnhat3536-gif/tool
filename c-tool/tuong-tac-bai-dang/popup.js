const start = document.getElementById('start');
const status = document.getElementById('status');

async function prepare() {
  try {
    const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
    if (!tab?.id || !/^https:\/\/(?:www\.)?facebook\.com\//i.test(tab.url ?? '')) {
      status.textContent = 'Mở Facebook trong tab hiện tại để chọn một bài đăng.';
      return;
    }

    status.textContent = 'Chọn một bài trên Facebook để mở các nút tương tác.';
    start.disabled = false;
    start.addEventListener('click', async () => {
      start.disabled = true;
      try {
        const [injection] = await chrome.scripting.executeScript({
          target: { tabId: tab.id },
          files: ['content.js'],
        });
        if (!injection?.result) throw new Error('Post picker did not open');
        window.close();
      } catch {
        status.textContent = 'Chưa mở được bộ chọn bài. Hãy tải lại tab Facebook rồi thử lại.';
        start.disabled = false;
      }
    });
  } catch {
    status.textContent = 'Chưa đọc được tab hiện tại. Hãy mở lại tiện ích.';
  }
}

prepare();
