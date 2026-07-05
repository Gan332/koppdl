const { invoke, listen } = window.__TAURI__;

let currentSource = 'all';
let allResults = [];
let downloadQueue = [];

function updateClock() {
  const now = new Date();
  const h = now.getHours();
  const m = now.getMinutes().toString().padStart(2, '0');
  document.getElementById('clock').textContent = `${h}:${m}`;
}
updateClock();
setInterval(updateClock, 30000);

const searchInput = document.getElementById('search-input');
const searchClear = document.getElementById('search-clear');
const resultsContainer = document.getElementById('results-container');
const emptyState = document.getElementById('empty-state');
const loadingOverlay = document.getElementById('loading-overlay');
const downloadsList = document.getElementById('downloads-list');
const downloadsEmpty = document.getElementById('downloads-empty');

searchInput.addEventListener('input', () => {
  searchClear.classList.toggle('hidden', !searchInput.value);
});

searchInput.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') doSearch();
});

searchClear.addEventListener('click', () => {
  searchInput.value = '';
  searchClear.classList.add('hidden');
  searchInput.focus();
});

document.querySelectorAll('.source-filter .pill').forEach(pill => {
  pill.addEventListener('click', () => {
    document.querySelectorAll('.source-filter .pill').forEach(p => p.classList.remove('active'));
    pill.classList.add('active');
    currentSource = pill.dataset.source;
    if (searchInput.value.trim()) doSearch();
  });
});

async function doSearch() {
  const query = searchInput.value.trim();
  if (!query) return;

  loadingOverlay.classList.remove('hidden');

  try {
    const source = currentSource === 'all' ? null : currentSource;
    allResults = await invoke('search', { query, source, limit: 20 });
    renderResults();
  } catch (e) {
    console.error('Search failed:', e);
  } finally {
    loadingOverlay.classList.add('hidden');
  }
}

function renderResults() {
  if (allResults.length === 0 || allResults.every(r => r.tracks.length === 0)) {
    resultsContainer.innerHTML = '';
    emptyState.classList.remove('hidden');
    return;
  }

  emptyState.classList.add('hidden');
  let html = '';
  let globalIdx = 0;

  allResults.forEach(result => {
    if (result.tracks.length === 0) return;

    const srcClass = result.source.toLowerCase();
    html += `<div class="source-section">
      <div class="source-header">
        <span class="source-badge ${srcClass}">${result.source}</span>
        <span class="source-count">${result.tracks.length} results</span>
      </div>`;

    result.tracks.forEach(track => {
      const inQueue = downloadQueue.find(d => d.idx === globalIdx);
      const statusClass = inQueue ? (inQueue.completed ? 'downloaded' : 'downloading') : '';

      html += `<div class="track-card" data-idx="${globalIdx}">
        <div class="track-cover">
          <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>
          </svg>
        </div>
        <div class="track-info">
          <div class="track-title">${esc(track.title)}</div>
          <div class="track-artist">${esc(track.artist)}</div>
          ${track.album ? `<div class="track-album">${esc(track.album)}</div>` : ''}
        </div>
        <div class="track-actions">
          ${renderDownloadBtn(globalIdx, inQueue)}
        </div>
      </div>`;
      globalIdx++;
    });

    html += '</div>';
  });

  resultsContainer.innerHTML = html;

  resultsContainer.querySelectorAll('.btn-download').forEach(btn => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      const idx = parseInt(btn.dataset.idx);
      startDownload(idx);
    });
  });
}

function renderDownloadBtn(idx, inQueue) {
  if (inQueue && inQueue.completed) {
    return `<button class="btn-download downloaded" data-idx="${idx}">
      <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><polyline points="20 6 9 17 4 12"/></svg>
    </button>`;
  }
  if (inQueue && inQueue.downloading) {
    const pct = inQueue.progress || 0;
    const circumference = 2 * Math.PI * 14;
    const offset = circumference - (pct / 100) * circumference;
    return `<div class="progress-ring" data-idx="${idx}">
      <svg width="36" height="36" viewBox="0 0 36 36">
        <circle class="bg" cx="18" cy="18" r="14"/>
        <circle class="fg" cx="18" cy="18" r="14" stroke-dasharray="${circumference}" stroke-dashoffset="${offset}"/>
      </svg>
      <span class="pct">${pct}%</span>
    </div>`;
  }
  return `<button class="btn-download" data-idx="${idx}">
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><path d="M21 15v4a2 2 0 01-2 2H5a2 2 0 01-2-2v-4M7 10l5 5 5-5M12 15V3"/></svg>
  </button>`;
}

async function startDownload(idx) {
  const existing = downloadQueue.find(d => d.idx === idx);
  if (existing) return;

  const item = { idx, downloading: true, progress: 0, completed: false, error: null };
  downloadQueue.push(item);
  renderResults();
  renderDownloads();

  try {
    const outputDir = document.getElementById('output-dir').textContent !== '~/Music/kpop-dl'
      ? document.getElementById('output-dir').textContent
      : null;
    const result = await invoke('download_track', { index: idx, outputDir });
    item.completed = true;
    item.downloading = false;
    item.path = result;
  } catch (e) {
    item.error = e;
    item.downloading = false;
  }

  renderResults();
  renderDownloads();
}

function renderDownloads() {
  const active = downloadQueue.filter(d => !d.error || d.completed);
  if (active.length === 0) {
    downloadsEmpty.classList.remove('hidden');
    downloadsList.innerHTML = '';
    return;
  }
  downloadsEmpty.classList.add('hidden');

  let html = '';
  downloadQueue.forEach(d => {
    const result = allResults.flatMap(r => r.tracks);
    const track = result[d.idx];
    if (!track) return;

    const statusClass = d.completed ? 'completed' : (d.error ? 'error' : '');
    const statusText = d.completed ? 'Completed' : (d.error ? 'Failed' : `${d.progress}%`);
    const fillClass = d.completed ? 'completed' : '';
    const fillWidth = d.completed ? '100' : d.progress;

    html += `<div class="download-item">
      <div class="track-cover">
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>
        </svg>
      </div>
      <div class="track-info">
        <div class="track-title">${esc(track.title)}</div>
        <div class="track-artist">${esc(track.artist)}</div>
        <div class="download-status ${statusClass}">${statusText}</div>
        ${!d.completed && !d.error ? `<div class="progress-bar-track"><div class="progress-bar-fill ${fillClass}" style="width:${fillWidth}%"></div></div>` : ''}
      </div>
    </div>`;
  });

  downloadsList.innerHTML = html;
}

function switchTab(name) {
  document.querySelectorAll('.view').forEach(v => v.classList.remove('active'));
  document.getElementById(`view-${name}`).classList.add('active');
  document.querySelectorAll('.tab-item').forEach(t => {
    t.classList.toggle('active', t.dataset.view === name);
  });
}

async function chooseDirectory() {
  try {
    const dir = await invoke('choose_directory');
    if (dir) {
      document.getElementById('output-dir').textContent = dir;
    }
  } catch (e) {
    console.error('Directory pick failed:', e);
  }
}

if (listen) {
  listen('download-progress', (event) => {
    const { percent } = event.payload;
    const active = downloadQueue.find(d => d.downloading);
    if (active) {
      active.progress = percent;
      renderDownloads();
    }
  });
}

function esc(s) {
  const d = document.createElement('div');
  d.textContent = s;
  return d.innerHTML;
}
