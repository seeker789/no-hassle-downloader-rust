const els = {
  statusBadges: document.getElementById('statusBadges'),
  ffmpegBanner: document.getElementById('ffmpegBanner'),
  workspaceDirHint: document.getElementById('workspaceDirHint'),
  recheckBtn: document.getElementById('recheckBtn'),
  bannerSettingsBtn: document.getElementById('bannerSettingsBtn'),
  openFolderBtn: document.getElementById('openFolderBtn'),
  settingsBtn: document.getElementById('settingsBtn'),

  tabSingle: document.getElementById('tabSingle'),
  tabBatch: document.getElementById('tabBatch'),
  singleSection: document.getElementById('singleSection'),
  batchSection: document.getElementById('batchSection'),
  batchUrlsInput: document.getElementById('batchUrlsInput'),
  batchCountBadge: document.getElementById('batchCountBadge'),
  batchClearBtn: document.getElementById('batchClearBtn'),
  batchDownloadBtn: document.getElementById('batchDownloadBtn'),

  urlForm: document.getElementById('urlForm'),
  urlInput: document.getElementById('urlInput'),
  inspectBtn: document.getElementById('inspectBtn'),
  downloadBtn: document.getElementById('downloadBtn'),
  formError: document.getElementById('formError'),

  previewCard: document.getElementById('previewCard'),
  previewThumb: document.getElementById('previewThumb'),
  previewExtractor: document.getElementById('previewExtractor'),
  previewDuration: document.getElementById('previewDuration'),
  previewViews: document.getElementById('previewViews'),
  previewTitle: document.getElementById('previewTitle'),
  previewUploader: document.getElementById('previewUploader'),
  bestPairBox: document.getElementById('bestPairBox'),
  bestPairDetails: document.getElementById('bestPairDetails'),

  streamsBox: document.getElementById('streamsBox'),
  streamTabVideo: document.getElementById('streamTabVideo'),
  streamTabAudio: document.getElementById('streamTabAudio'),
  videoStreamCount: document.getElementById('videoStreamCount'),
  audioStreamCount: document.getElementById('audioStreamCount'),
  videoStreamsList: document.getElementById('videoStreamsList'),
  audioStreamsList: document.getElementById('audioStreamsList'),

  playlistCard: document.getElementById('playlistCard'),
  playlistTitle: document.getElementById('playlistTitle'),
  playlistUploader: document.getElementById('playlistUploader'),
  playlistCountChip: document.getElementById('playlistCountChip'),
  playlistSelectAllBtn: document.getElementById('playlistSelectAllBtn'),
  playlistDeselectAllBtn: document.getElementById('playlistDeselectAllBtn'),
  downloadPlaylistBtn: document.getElementById('downloadPlaylistBtn'),
  playlistSelectedCount: document.getElementById('playlistSelectedCount'),
  playlistItemsList: document.getElementById('playlistItemsList'),

  presetSelect: document.getElementById('presetSelect'),
  containerField: document.getElementById('containerField'),
  containerSelect: document.getElementById('containerSelect'),
  audioFormatField: document.getElementById('audioFormatField'),
  audioFormatSelect: document.getElementById('audioFormatSelect'),
  customStreamsRow: document.getElementById('customStreamsRow'),
  videoStreamSelect: document.getElementById('videoStreamSelect'),
  audioStreamSelect: document.getElementById('audioStreamSelect'),

  embedMetadata: document.getElementById('embedMetadata'),
  embedThumbnail: document.getElementById('embedThumbnail'),
  subtitles: document.getElementById('subtitles'),
  allowPlaylist: document.getElementById('allowPlaylist'),

  jobCount: document.getElementById('jobCount'),
  jobsList: document.getElementById('jobsList'),
  clearQueueBtn: document.getElementById('clearQueueBtn'),
  outputDirLabel: document.getElementById('outputDirLabel'),
  refreshFilesBtn: document.getElementById('refreshFilesBtn'),
  filesList: document.getElementById('filesList'),

  settingsModal: document.getElementById('settingsModal'),
  closeSettingsBtn: document.getElementById('closeSettingsBtn'),
  cancelSettingsBtn: document.getElementById('cancelSettingsBtn'),
  settingsForm: document.getElementById('settingsForm'),
  outputDirInput: document.getElementById('outputDirInput'),
  ffmpegPathInput: document.getElementById('ffmpegPathInput'),
  settingsError: document.getElementById('settingsError'),
};

let currentStatus = null;
let currentInfo = null;
const jobsMap = new Map();

function escapeHtml(str) {
  return String(str ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function formatBytes(bytes) {
  if (!bytes || bytes <= 0) return '';
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  let i = 0;
  let n = bytes;
  while (n >= 1024 && i < units.length - 1) {
    n /= 1024;
    i++;
  }
  return `${n.toFixed(n >= 100 ? 0 : 1)} ${units[i]}`;
}

function formatNumber(n) {
  if (!n && n !== 0) return '';
  return Number(n).toLocaleString();
}

function showError(msg) {
  if (!msg) {
    els.formError.classList.add('hidden');
    els.formError.textContent = '';
  } else {
    els.formError.textContent = msg;
    els.formError.classList.remove('hidden');
  }
}

async function api(path, options = {}) {
  const res = await fetch(path, {
    headers: { 'Content-Type': 'application/json', ...(options.headers || {}) },
    ...options,
  });
  const data = await res.json().catch(() => ({}));
  if (!res.ok) {
    throw new Error(data.error || `Request failed (${res.status})`);
  }
  return data;
}

// --- Status ---

async function refreshStatus() {
  try {
    const status = await api('/api/status');
    currentStatus = status;

    const badges = [];
    if (status.ytdlp.found) {
      badges.push(
        `<span class="badge badge-ok" title="${escapeHtml(status.ytdlp.path)}"><span class="badge-dot"></span>yt-dlp ${escapeHtml(status.ytdlp.version || 'OK')}</span>`
      );
    } else {
      badges.push(`<span class="badge badge-err"><span class="badge-dot"></span>yt-dlp missing</span>`);
    }

    if (status.ffmpeg.found) {
      badges.push(
        `<span class="badge badge-ok" title="${escapeHtml(status.ffmpeg.path)}"><span class="badge-dot"></span>FFmpeg Ready</span>`
      );
      els.ffmpegBanner.classList.add('hidden');
    } else {
      badges.push(`<span class="badge badge-warn"><span class="badge-dot"></span>FFmpeg missing</span>`);
      els.workspaceDirHint.textContent = status.workspaceDir;
      els.ffmpegBanner.classList.remove('hidden');
    }

    els.statusBadges.innerHTML = badges.join('');
    els.outputDirLabel.textContent = status.outputDir;
  } catch (err) {
    els.statusBadges.innerHTML = `<span class="badge badge-err">Server error</span>`;
  }
}

// --- Mode Switcher (Single vs Batch) ---

function switchMode(mode) {
  const isSingle = mode === 'single';
  els.tabSingle.classList.toggle('active', isSingle);
  els.tabSingle.setAttribute('aria-selected', isSingle);
  els.tabBatch.classList.toggle('active', !isSingle);
  els.tabBatch.setAttribute('aria-selected', !isSingle);

  els.singleSection.classList.toggle('hidden', !isSingle);
  els.batchSection.classList.toggle('hidden', isSingle);
  showError('');
}

els.tabSingle.addEventListener('click', () => switchMode('single'));
els.tabBatch.addEventListener('click', () => switchMode('batch'));

// --- Batch / URL List Parsing & Actions ---

function parseBatchUrls() {
  const raw = els.batchUrlsInput.value;
  const lines = raw.split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
  const valid = lines.filter((l) => /^https?:\/\/\S+/i.test(l));
  return valid;
}

els.batchUrlsInput.addEventListener('input', () => {
  const valid = parseBatchUrls();
  const count = valid.length;
  els.batchCountBadge.textContent = `${count} URL${count === 1 ? '' : 's'} detected`;
  els.batchCountBadge.className = `badge ${count > 0 ? 'badge-ok' : 'badge-muted'}`;
  els.batchDownloadBtn.disabled = count === 0;
  els.batchDownloadBtn.textContent = `Download All in List (${count})`;
});

els.batchClearBtn.addEventListener('click', () => {
  els.batchUrlsInput.value = '';
  els.batchCountBadge.textContent = '0 URLs detected';
  els.batchCountBadge.className = 'badge badge-muted';
  els.batchDownloadBtn.disabled = true;
  els.batchDownloadBtn.textContent = 'Download All in List';
  showError('');
});

els.batchDownloadBtn.addEventListener('click', async () => {
  const validUrls = parseBatchUrls();
  if (!validUrls.length) return;

  showError('');
  els.batchDownloadBtn.disabled = true;
  els.batchDownloadBtn.textContent = 'Queuing downloads...';

  try {
    const payload = {
      urls: validUrls,
      preset: els.presetSelect.value,
      container: els.containerSelect.value,
      audioFormat: els.audioFormatSelect.value,
      embedMetadata: els.embedMetadata.checked,
      embedThumbnail: els.embedThumbnail.checked,
      subtitles: els.subtitles.checked,
    };

    const res = await api('/api/download-batch', {
      method: 'POST',
      body: JSON.stringify(payload),
    });

    if (Array.isArray(res.jobs)) {
      for (const j of res.jobs) {
        jobsMap.set(j.id, j);
      }
      renderJobs();
    }

    els.batchUrlsInput.value = '';
    els.batchCountBadge.textContent = '0 URLs detected';
    els.batchCountBadge.className = 'badge badge-muted';
    els.batchDownloadBtn.textContent = 'Download All in List';
    els.batchDownloadBtn.disabled = true;
  } catch (err) {
    showError(err.message);
    els.batchDownloadBtn.disabled = false;
    els.batchDownloadBtn.textContent = `Download All in List (${validUrls.length})`;
  }
});

// --- Stream Tabs (Video vs Audio) ---

els.streamTabVideo.addEventListener('click', () => {
  els.streamTabVideo.classList.add('active');
  els.streamTabAudio.classList.remove('active');
  els.videoStreamsList.classList.remove('hidden');
  els.audioStreamsList.classList.add('hidden');
});

els.streamTabAudio.addEventListener('click', () => {
  els.streamTabAudio.classList.add('active');
  els.streamTabVideo.classList.remove('active');
  els.audioStreamsList.classList.remove('hidden');
  els.videoStreamsList.classList.add('hidden');
});

// --- Preset UI Switching ---

function syncOptionVisibility() {
  const preset = els.presetSelect.value;
  const isAudio = preset === 'audio';
  const isCustom = preset === 'custom';

  els.containerField.classList.toggle('hidden', isAudio);
  els.audioFormatField.classList.toggle('hidden', !isAudio);
  els.customStreamsRow.classList.toggle('hidden', !isCustom);

  els.downloadBtn.textContent = isAudio ? 'Download Audio' : 'Download Best';
  if (isCustom) els.downloadBtn.textContent = 'Download & Merge';
}

els.presetSelect.addEventListener('change', syncOptionVisibility);

// --- Inspect URL ---

function formatVideoStreamLabel(v) {
  const res = v.height ? `${v.height}p` : 'video';
  const fps = v.fps ? `${v.fps}fps` : '';
  const hdr = v.dynamicRange && v.dynamicRange !== 'SDR' ? v.dynamicRange : '';
  const codec = v.vcodec ? v.vcodec.split('.')[0] : '';
  const size = v.filesize ? formatBytes(v.filesize) : '';
  const br = v.vbr || v.tbr ? `${v.vbr || v.tbr}k` : '';
  return [res, fps, hdr, `(${v.ext} / ${codec})`, br, size, `[id:${v.id}]`].filter(Boolean).join(' ');
}

function formatAudioStreamLabel(a) {
  const codec = a.acodec ? a.acodec.split('.')[0] : '';
  const br = a.abr ? `${a.abr}kbps` : '';
  const lang = a.language ? `[${a.language}]` : '';
  const size = a.filesize ? formatBytes(a.filesize) : '';
  return [br || 'audio', `(${a.ext} / ${codec})`, lang, size, `[id:${a.id}]`].filter(Boolean).join(' ');
}

function renderStreamsList(info) {
  const vStreams = info.videoStreams || [];
  const aStreams = info.audioStreams || [];

  els.videoStreamCount.textContent = String(vStreams.length);
  els.audioStreamCount.textContent = String(aStreams.length);

  if (!vStreams.length) {
    els.videoStreamsList.innerHTML = `<div class="empty-state">No separate video streams detected.</div>`;
  } else {
    els.videoStreamsList.innerHTML = vStreams
      .map((v) => {
        const resLabel = v.height ? `${v.height}p` : 'Video';
        const fpsLabel = v.fps ? `${v.fps}fps` : '';
        const hdrLabel = v.dynamicRange && v.dynamicRange !== 'SDR' ? v.dynamicRange : '';
        const qualityText = [resLabel, fpsLabel, hdrLabel].filter(Boolean).join(' ');
        const codec = v.vcodec ? v.vcodec.split('.')[0] : v.ext;
        const br = v.vbr || v.tbr ? `${formatNumber(v.vbr || v.tbr)} kbps` : '';
        const size = v.filesize ? formatBytes(v.filesize) : '';
        const metaLine = [br, size].filter(Boolean).join(' · ');

        return `
          <div class="stream-row">
            <div class="stream-info">
              <span class="stream-res-badge">${escapeHtml(qualityText)}</span>
              <span class="stream-codec-badge">${escapeHtml(v.ext.toUpperCase())} · ${escapeHtml(codec)}</span>
              ${metaLine ? `<span class="stream-meta-text">${escapeHtml(metaLine)}</span>` : ''}
              <span class="chip">id:${escapeHtml(v.id)}</span>
            </div>
            <div class="stream-actions">
              <button
                type="button"
                class="btn btn-sm btn-primary"
                data-download-stream="${escapeHtml(v.id)}"
                data-action="merged"
                title="Download this ${v.height || ''}p stream merged with highest-quality audio"
              >
                Download + Audio
              </button>
              <button
                type="button"
                class="btn btn-sm btn-ghost"
                data-download-stream="${escapeHtml(v.id)}"
                data-action="video-only"
                title="Download this video stream only (no audio)"
              >
                Video Only
              </button>
            </div>
          </div>
        `;
      })
      .join('');
  }

  if (!aStreams.length) {
    els.audioStreamsList.innerHTML = `<div class="empty-state">No separate audio streams detected.</div>`;
  } else {
    els.audioStreamsList.innerHTML = aStreams
      .map((a) => {
        const brLabel = a.abr ? `${a.abr} kbps` : 'Audio';
        const codec = a.acodec ? a.acodec.split('.')[0] : a.ext;
        const lang = a.language ? `[${a.language}]` : '';
        const size = a.filesize ? formatBytes(a.filesize) : '';
        const metaLine = [lang, size].filter(Boolean).join(' · ');

        return `
          <div class="stream-row">
            <div class="stream-info">
              <span class="stream-res-badge" style="background:var(--purple-soft);color:var(--purple);border-color:rgba(167,139,250,0.3)">${escapeHtml(brLabel)}</span>
              <span class="stream-codec-badge">${escapeHtml(a.ext.toUpperCase())} · ${escapeHtml(codec)}</span>
              ${metaLine ? `<span class="stream-meta-text">${escapeHtml(metaLine)}</span>` : ''}
              <span class="chip">id:${escapeHtml(a.id)}</span>
            </div>
            <div class="stream-actions">
              <button
                type="button"
                class="btn btn-sm btn-primary"
                data-download-audio="${escapeHtml(a.id)}"
                title="Download this audio stream"
              >
                Download Audio
              </button>
            </div>
          </div>
        `;
      })
      .join('');
  }

  // Attach direct download click handlers for individual video streams
  els.videoStreamsList.querySelectorAll('[data-download-stream]').forEach((btn) => {
    btn.addEventListener('click', async (e) => {
      e.preventDefault();
      const streamId = btn.getAttribute('data-download-stream');
      const action = btn.getAttribute('data-action');
      const isVideoOnly = action === 'video-only';

      btn.disabled = true;
      btn.textContent = 'Queuing...';

      try {
        const payload = {
          url: info.webpageUrl || els.urlInput.value.trim(),
          title: info.title || '',
          thumbnail: info.thumbnail || '',
          preset: 'custom',
          videoFormatId: streamId,
          videoOnly: isVideoOnly,
          container: els.containerSelect.value,
          embedMetadata: els.embedMetadata.checked,
          embedThumbnail: els.embedThumbnail.checked,
          subtitles: els.subtitles.checked,
        };

        const { job } = await api('/api/download', {
          method: 'POST',
          body: JSON.stringify(payload),
        });
        jobsMap.set(job.id, job);
        renderJobs();
      } catch (err) {
        showError(err.message);
      } finally {
        btn.disabled = false;
        btn.textContent = isVideoOnly ? 'Video Only' : 'Download + Audio';
      }
    });
  });

  // Attach direct download click handlers for individual audio tracks
  els.audioStreamsList.querySelectorAll('[data-download-audio]').forEach((btn) => {
    btn.addEventListener('click', async (e) => {
      e.preventDefault();
      const audioId = btn.getAttribute('data-download-audio');

      btn.disabled = true;
      btn.textContent = 'Queuing...';

      try {
        const payload = {
          url: info.webpageUrl || els.urlInput.value.trim(),
          title: info.title || '',
          thumbnail: info.thumbnail || '',
          preset: 'audio',
          audioFormatId: audioId,
          audioFormat: els.audioFormatSelect.value,
          embedMetadata: els.embedMetadata.checked,
          embedThumbnail: els.embedThumbnail.checked,
        };

        const { job } = await api('/api/download', {
          method: 'POST',
          body: JSON.stringify(payload),
        });
        jobsMap.set(job.id, job);
        renderJobs();
      } catch (err) {
        showError(err.message);
      } finally {
        btn.disabled = false;
        btn.textContent = 'Download Audio';
      }
    });
  });
}

let currentPlaylistEntries = [];

function renderPlaylist(info) {
  currentPlaylistEntries = info.entries || [];
  els.previewCard.classList.add('hidden');

  els.playlistTitle.textContent = info.title;
  els.playlistUploader.textContent = info.uploader ? `By ${info.uploader}` : '';
  els.playlistCountChip.textContent = `${info.videoCount} videos`;
  els.playlistSelectedCount.textContent = String(currentPlaylistEntries.length);

  els.playlistItemsList.innerHTML = currentPlaylistEntries
    .map((item, idx) => {
      const dur = item.durationString ? `(${item.durationString})` : '';
      return `
        <label class="playlist-item">
          <input type="checkbox" class="playlist-item-checkbox" data-idx="${idx}" checked />
          <span class="playlist-item-idx">${item.index}</span>
          <div class="playlist-item-meta">
            <p class="playlist-item-title">${escapeHtml(item.title)}</p>
            <div class="playlist-item-sub">
              ${item.uploader ? `<span>${escapeHtml(item.uploader)}</span>` : ''}
              ${dur ? `<span>${escapeHtml(dur)}</span>` : ''}
            </div>
          </div>
        </label>
      `;
    })
    .join('');

  const syncPlaylistCount = () => {
    const checked = els.playlistItemsList.querySelectorAll('.playlist-item-checkbox:checked').length;
    els.playlistSelectedCount.textContent = String(checked);
    els.downloadPlaylistBtn.disabled = checked === 0;
  };

  els.playlistItemsList.querySelectorAll('.playlist-item-checkbox').forEach((cb) => {
    cb.addEventListener('change', syncPlaylistCount);
  });

  els.playlistCard.classList.remove('hidden');
}

els.playlistSelectAllBtn.addEventListener('click', () => {
  els.playlistItemsList.querySelectorAll('.playlist-item-checkbox').forEach((cb) => (cb.checked = true));
  els.playlistSelectedCount.textContent = String(currentPlaylistEntries.length);
  els.downloadPlaylistBtn.disabled = false;
});

els.playlistDeselectAllBtn.addEventListener('click', () => {
  els.playlistItemsList.querySelectorAll('.playlist-item-checkbox').forEach((cb) => (cb.checked = false));
  els.playlistSelectedCount.textContent = '0';
  els.downloadPlaylistBtn.disabled = true;
});

els.downloadPlaylistBtn.addEventListener('click', async () => {
  const checkboxes = Array.from(els.playlistItemsList.querySelectorAll('.playlist-item-checkbox:checked'));
  const selectedItems = checkboxes.map((cb) => currentPlaylistEntries[Number(cb.getAttribute('data-idx'))]).filter(Boolean);

  if (!selectedItems.length) return;

  showError('');
  els.downloadPlaylistBtn.disabled = true;
  els.downloadPlaylistBtn.textContent = 'Queuing playlist...';

  try {
    const payload = {
      items: selectedItems.map((item) => ({
        url: item.url,
        title: item.title,
        thumbnail: item.thumbnail,
      })),
      preset: els.presetSelect.value,
      container: els.containerSelect.value,
      audioFormat: els.audioFormatSelect.value,
      embedMetadata: els.embedMetadata.checked,
      embedThumbnail: els.embedThumbnail.checked,
      subtitles: els.subtitles.checked,
    };

    const res = await api('/api/download-batch', {
      method: 'POST',
      body: JSON.stringify(payload),
    });

    if (Array.isArray(res.jobs)) {
      for (const j of res.jobs) {
        jobsMap.set(j.id, j);
      }
      renderJobs();
    }
  } catch (err) {
    showError(err.message);
  } finally {
    els.downloadPlaylistBtn.disabled = false;
    els.downloadPlaylistBtn.textContent = `Download Playlist (${selectedItems.length})`;
  }
});

function renderPreview(info) {
  currentInfo = info;
  els.playlistCard.classList.add('hidden');

  els.previewThumb.src = info.thumbnail || '';
  els.previewThumb.classList.toggle('hidden', !info.thumbnail);
  els.previewExtractor.textContent = info.extractor || 'Media';
  els.previewDuration.textContent = info.durationString || `${info.duration || 0}s`;
  if (info.viewCount) {
    els.previewViews.textContent = `${formatNumber(info.viewCount)} views`;
    els.previewViews.classList.remove('hidden');
  } else {
    els.previewViews.classList.add('hidden');
  }

  els.previewTitle.textContent = info.title;
  els.previewUploader.textContent = info.uploader || '';

  if (info.bestVideo || info.bestAudio) {
    const parts = [];
    if (info.bestVideo) parts.push(`Video: ${formatVideoStreamLabel(info.bestVideo)}`);
    if (info.bestAudio) parts.push(`Audio: ${formatAudioStreamLabel(info.bestAudio)}`);
    els.bestPairDetails.textContent = parts.join('  +  ');
    els.bestPairBox.classList.remove('hidden');
  } else {
    els.bestPairBox.classList.add('hidden');
  }

  // Populate custom stream dropdowns
  els.videoStreamSelect.innerHTML = info.videoStreams.length
    ? info.videoStreams
        .map((v, idx) => `<option value="${escapeHtml(v.id)}"${idx === 0 ? ' selected' : ''}>${escapeHtml(formatVideoStreamLabel(v))}</option>`)
        .join('')
    : '<option value="">No separate video streams found</option>';

  els.audioStreamSelect.innerHTML = info.audioStreams.length
    ? info.audioStreams
        .map((a, idx) => `<option value="${escapeHtml(a.id)}"${idx === 0 ? ' selected' : ''}>${escapeHtml(formatAudioStreamLabel(a))}</option>`)
        .join('')
    : '<option value="">No separate audio streams found</option>';

  // Render stream list with direct download buttons
  renderStreamsList(info);

  els.previewCard.classList.remove('hidden');
}

els.inspectBtn.addEventListener('click', async () => {
  const url = els.urlInput.value.trim();
  if (!url) {
    showError('Please paste a URL first.');
    return;
  }
  showError('');
  els.inspectBtn.disabled = true;
  els.inspectBtn.textContent = 'Inspecting...';
  try {
    const info = await api('/api/info', {
      method: 'POST',
      body: JSON.stringify({ url }),
    });
    if (info.isPlaylist) {
      renderPlaylist(info);
    } else {
      renderPreview(info);
    }
  } catch (err) {
    showError(err.message);
  } finally {
    els.inspectBtn.disabled = false;
    els.inspectBtn.textContent = 'Inspect Streams';
  }
});

// --- Start Download ---

els.urlForm.addEventListener('submit', async (e) => {
  e.preventDefault();
  const url = els.urlInput.value.trim();
  if (!url) return;

  showError('');
  els.downloadBtn.disabled = true;

  try {
    const payload = {
      url,
      title: currentInfo && currentInfo.webpageUrl === url ? currentInfo.title : '',
      thumbnail: currentInfo && currentInfo.webpageUrl === url ? currentInfo.thumbnail : '',
      preset: els.presetSelect.value,
      container: els.containerSelect.value,
      audioFormat: els.audioFormatSelect.value,
      videoFormatId: els.videoStreamSelect.value,
      audioFormatId: els.audioStreamSelect.value,
      embedMetadata: els.embedMetadata.checked,
      embedThumbnail: els.embedThumbnail.checked,
      subtitles: els.subtitles.checked,
      allowPlaylist: els.allowPlaylist.checked,
    };

    const { job } = await api('/api/download', {
      method: 'POST',
      body: JSON.stringify(payload),
    });
    jobsMap.set(job.id, job);
    renderJobs();
  } catch (err) {
    showError(err.message);
  } finally {
    els.downloadBtn.disabled = false;
  }
});

// --- Jobs Rendering & SSE ---

function renderJobs() {
  const list = Array.from(jobsMap.values()).sort(
    (a, b) => new Date(b.createdAt) - new Date(a.createdAt)
  );
  els.jobCount.textContent = String(list.length);

  if (!list.length) {
    els.jobsList.innerHTML = `<div class="empty-state">Paste a link above and click <strong>Download Best</strong> to fetch and merge the highest quality video and audio streams.</div>`;
    return;
  }

  // Remember which <details> log drawers are open
  const openLogs = new Set();
  els.jobsList.querySelectorAll('details[data-job-id][open]').forEach((d) => {
    openLogs.add(d.getAttribute('data-job-id'));
  });

  els.jobsList.innerHTML = list
    .map((job) => {
      const isActive = job.status === 'running' || job.status === 'merging' || job.status === 'queued';
      const pct = Math.max(0, Math.min(100, Number(job.percent) || 0));
      const fillClass =
        job.status === 'merging'
          ? 'merging'
          : job.status === 'completed'
            ? 'completed'
            : job.status === 'error'
              ? 'error'
              : '';
      const metaParts = [job.phase];
      if (job.totalSize) metaParts.push(job.totalSize);
      if (job.speed) metaParts.push(job.speed);
      if (job.eta) metaParts.push(`ETA ${job.eta}`);

      const outputName = job.outputFile ? job.outputFile.split(/[\\/]/).pop() : '';

      return `
        <div class="job-card" data-job="${escapeHtml(job.id)}">
          <div class="job-top">
            <div>
              <p class="job-title">${escapeHtml(outputName || job.title)}</p>
              <p class="job-sub">${escapeHtml(job.url)}</p>
            </div>
            <div class="job-controls">
              <span class="status-pill status-${escapeHtml(job.status)}">${escapeHtml(job.status)}</span>
              ${
                isActive
                  ? `<button class="btn btn-danger btn-sm" data-cancel="${escapeHtml(job.id)}">Cancel</button>`
                  : ''
              }
            </div>
          </div>
          <div class="progress-track">
            <div class="progress-fill ${fillClass}" style="width: ${pct}%"></div>
          </div>
          <div class="job-stats">
            <span>${escapeHtml(metaParts.filter(Boolean).join(' • '))}</span>
            <span>${pct.toFixed(1)}%</span>
          </div>
          ${job.error ? `<div class="job-error">${escapeHtml(job.error)}</div>` : ''}
          <details class="job-logs-details" data-job-id="${escapeHtml(job.id)}"${openLogs.has(job.id) ? ' open' : ''}>
            <summary>Show yt-dlp command &amp; logs (${job.logs.length} lines)</summary>
            <pre class="job-logs">${escapeHtml(`$ ${job.command}\n\n${job.logs.join('\n')}`)}</pre>
          </details>
        </div>
      `;
    })
    .join('');
}

els.jobsList.addEventListener('click', async (e) => {
  const btn = e.target.closest('button[data-cancel]');
  if (!btn) return;
  const id = btn.getAttribute('data-cancel');
  btn.disabled = true;
  try {
    await api(`/api/jobs/${id}/cancel`, { method: 'POST' });
  } catch {
    // ignore
  }
});

function connectEvents() {
  const es = new EventSource('/api/events');
  es.addEventListener('init', (ev) => {
    const list = JSON.parse(ev.data);
    jobsMap.clear();
    for (const job of list) jobsMap.set(job.id, job);
    renderJobs();
  });

  es.addEventListener('job-created', (ev) => {
    const job = JSON.parse(ev.data);
    jobsMap.set(job.id, job);
    renderJobs();
  });

  es.addEventListener('job-update', (ev) => {
    const job = JSON.parse(ev.data);
    const prev = jobsMap.get(job.id);
    jobsMap.set(job.id, job);
    renderJobs();
    if (job.status === 'completed' && (!prev || prev.status !== 'completed')) {
      refreshFiles();
    }
  });

  es.addEventListener('jobs-cleared', (ev) => {
    const list = JSON.parse(ev.data);
    jobsMap.clear();
    for (const job of list) jobsMap.set(job.id, job);
    renderJobs();
  });
}

if (els.clearQueueBtn) {
  els.clearQueueBtn.addEventListener('click', async () => {
    try {
      await api('/api/jobs/clear', { method: 'POST' });
      for (const [id, job] of Array.from(jobsMap.entries())) {
        if (job.status !== 'running' && job.status !== 'merging' && job.status !== 'queued') {
          jobsMap.delete(id);
        }
      }
      renderJobs();
    } catch {
      // ignore
    }
  });
}

// --- Files ---

async function refreshFiles() {
  try {
    const data = await api('/api/downloads');
    els.outputDirLabel.textContent = data.outputDir;
    if (!data.files.length) {
      els.filesList.innerHTML = `<div class="empty-state">No downloaded files yet.</div>`;
      return;
    }
    els.filesList.innerHTML = data.files
      .map(
        (f) => `
        <div class="file-row">
          <div class="file-info">
            <div class="file-name">${escapeHtml(f.name)}</div>
            <div class="file-meta">${escapeHtml(f.ext.toUpperCase())} • ${escapeHtml(formatBytes(f.size))} • ${escapeHtml(new Date(f.modifiedAt).toLocaleString())}</div>
          </div>
          <a class="btn btn-secondary btn-sm" href="/api/downloads/file/${encodeURIComponent(f.name)}" download>Save Copy</a>
        </div>
      `
      )
      .join('');
  } catch {
    // ignore
  }
}

els.refreshFilesBtn.addEventListener('click', refreshFiles);
els.openFolderBtn.addEventListener('click', () => {
  api('/api/open-folder', { method: 'POST' }).catch(() => {});
});

// --- Settings Modal ---

function openSettings() {
  els.settingsError.classList.add('hidden');
  if (currentStatus) {
    els.outputDirInput.value = currentStatus.outputDir || '';
    els.ffmpegPathInput.value = currentStatus.customFfmpegPath || '';
  }
  els.settingsModal.classList.remove('hidden');
}

function closeSettings() {
  els.settingsModal.classList.add('hidden');
}

els.settingsBtn.addEventListener('click', openSettings);
els.bannerSettingsBtn.addEventListener('click', openSettings);
els.closeSettingsBtn.addEventListener('click', closeSettings);
els.cancelSettingsBtn.addEventListener('click', closeSettings);
els.recheckBtn.addEventListener('click', refreshStatus);

els.settingsForm.addEventListener('submit', async (e) => {
  e.preventDefault();
  els.settingsError.classList.add('hidden');
  try {
    await api('/api/settings', {
      method: 'POST',
      body: JSON.stringify({
        outputDir: els.outputDirInput.value.trim(),
        ffmpegPath: els.ffmpegPathInput.value.trim(),
      }),
    });
    closeSettings();
    await refreshStatus();
    await refreshFiles();
  } catch (err) {
    els.settingsError.textContent = err.message;
    els.settingsError.classList.remove('hidden');
  }
});

// --- Init ---

syncOptionVisibility();
refreshStatus();
refreshFiles();
connectEvents();
