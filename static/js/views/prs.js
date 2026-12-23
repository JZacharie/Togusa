import { api } from '../api.js';
import { closeDrawer, openPrDrawer } from '../components/drawer.js';
import { openHomojiModal } from '../components/homoji_modal.js';
import { showToast } from '../components/toast.js';
import { icon } from '../icons.js';
import { state } from '../state.js';
import { collectTagStats, esc, matchesTags, renderLabelPill, timeAgo } from '../utils.js';

const root = () => document.getElementById('view-prs');
const prKey = (pr) => `${pr.owner}/${pr.repo}#${pr.number}`;
let onOpenPrHook = null;
let onTabChangeHook = null;

export function setPrTab(tab, { render = true } = {}) {
  const valid = ['all', 'human', 'bot', 'draft'];
  state.prTab = valid.includes(tab) ? tab : 'all';
  localStorage.setItem('pr_tab', state.prTab);
  document.querySelectorAll('#prTabs .pill-tab').forEach((t) => {
    t.classList.toggle('active', t.dataset.tab === state.prTab);
  });
  if (render) renderPrs();
}

export function openPrByParams(owner, repo, number) {
  return openPrDrawer(owner, repo, Number(number), { onAction: runPrAction });
}

export function initPrsView({ onOpenPr, onTabChange } = {}) {
  onOpenPrHook = onOpenPr || null;
  onTabChangeHook = onTabChange || null;
  root().innerHTML = `
    <div class="toolbar">
      <div class="pill-tabs" id="prTabs">
        <button type="button" class="pill-tab active" data-tab="all">Toutes (<span id="cAll">0</span>)</button>
        <button type="button" class="pill-tab" data-tab="human">Humaines (<span id="cHuman">0</span>)</button>
        <button type="button" class="pill-tab" data-tab="bot">Bots (<span id="cBot">0</span>)</button>
        <button type="button" class="pill-tab" data-tab="draft">Drafts (<span id="cDraft">0</span>)</button>
      </div>
      <div class="filter-controls">
        <input type="search" id="prSearch" placeholder="Rechercher PR, dépôt, auteur..." />
        <select id="prRepoFilter"><option value="">Tous les dépôts</option></select>
        <select id="prTagFilter"><option value="">Tag...</option></select>
        <select id="prSort">
          <option value="updated">Récentes</option>
          <option value="oldest">Anciennes</option>
          <option value="repo">Dépôt (A-Z)</option>
        </select>
        <button type="button" id="openHomojiModalBtn" class="btn btn-sm btn-primary">${icon('sparkles', { size: 13 })} Create Homoji PR</button>
      </div>
    </div>

    <div id="prTagBar" class="tag-bar"></div>

    <div id="prBulkBar" class="bulk-bar">
      <span><strong id="prSelectedCount">0</strong> PR(s) sélectionnée(s)</span>
      <div class="bulk-actions">
        <button type="button" class="btn btn-sm" data-bulk="launch">${icon('bot', { size: 13 })} Contrôler &amp; Corriger</button>
        <button type="button" class="btn btn-sm" data-bulk="approve">${icon('check', { size: 13 })} Approuver</button>
        <button type="button" class="btn btn-sm" data-bulk="merge">${icon('git-merge', { size: 13 })} Merger</button>
        <button type="button" class="btn btn-sm" id="prClearSel">Annuler</button>
      </div>
    </div>

    <div id="prList" class="card">
      <div class="empty-state">Chargement des Pull Requests...</div>
    </div>
  `;

  document.getElementById('prTabs').addEventListener('click', (evt) => {
    const btn = evt.target.closest('[data-tab]');
    if (!btn) return;
    setPrTab(btn.dataset.tab);
    onTabChangeHook?.(state.prTab);
  });

  document.getElementById('prSearch').addEventListener('input', (evt) => {
    state.prSearch = evt.target.value;
    renderPrs();
  });

  document.getElementById('prRepoFilter').addEventListener('change', (evt) => {
    state.prRepo = evt.target.value;
    renderPrs();
  });

  document.getElementById('prSort').addEventListener('change', (evt) => {
    state.prSort = evt.target.value;
    renderPrs();
  });

  document.getElementById('prTagFilter').addEventListener('change', (evt) => {
    const val = evt.target.value;
    evt.target.value = '';
    if (val) togglePrTag(val);
  });

  document.getElementById('prClearSel').addEventListener('click', () => {
    state.selectedPrs.clear();
    renderPrs();
  });

  document.getElementById('openHomojiModalBtn')?.addEventListener('click', () => {
    openHomojiModal();
  });

  document.querySelectorAll('#prBulkBar [data-bulk]').forEach((btn) => {
    btn.addEventListener('click', () => runBulkAction(btn.dataset.bulk));
  });

  document.getElementById('prList').addEventListener('click', (evt) => {
    const tagPill = evt.target.closest('[data-tag-name]');
    if (tagPill) {
      evt.stopPropagation();
      togglePrTag(tagPill.dataset.tagName);
      return;
    }

    const actionBtn = evt.target.closest('[data-pr-action]');
    if (actionBtn) {
      evt.stopPropagation();
      const { owner, repo, number, prAction } = actionBtn.dataset;
      runPrAction(owner, repo, Number(number), prAction, actionBtn);
      return;
    }

    const rowMain = evt.target.closest('[data-open-pr]');
    if (rowMain) {
      const { owner, repo, number } = rowMain.dataset;
      if (onOpenPrHook) {
        onOpenPrHook(owner, repo, Number(number));
      } else {
        openPrByParams(owner, repo, Number(number));
      }
    }
  });

  document.getElementById('prList').addEventListener('change', (evt) => {
    const checkbox = evt.target.closest('[data-select-pr]');
    if (!checkbox) return;
    if (checkbox.checked) state.selectedPrs.add(checkbox.dataset.selectPr);
    else state.selectedPrs.delete(checkbox.dataset.selectPr);
    updateBulkBar();
  });
}

export async function loadPrs(refresh = false, { silent = false } = {}) {
  try {
    const data = await api.listPrs(state.settings.owner, refresh);
    state.prs = data.prs || [];
    syncPrControls();
    renderPrs();
  } catch (err) {
    if (!silent || !state.prs.length) {
      document.getElementById('prList').innerHTML = `<div class="empty-state">Erreur : ${esc(err.message)}</div>`;
      if (!silent) showToast(err.message, 'error');
    }
    throw err;
  }
}

function togglePrTag(tag) {
  if (state.prTags.has(tag)) state.prTags.delete(tag);
  else state.prTags.add(tag);
  syncTagSelect();
  renderTagBar();
  renderPrs();
}

function syncPrControls() {
  document.getElementById('navPrCount').textContent = state.prs.length;
  document.getElementById('cAll').textContent = state.prs.length;
  document.getElementById('cHuman').textContent = state.prs.filter((p) => !p.isBot && !p.isDraft).length;
  document.getElementById('cBot').textContent = state.prs.filter((p) => p.isBot).length;
  document.getElementById('cDraft').textContent = state.prs.filter((p) => p.isDraft).length;

  const repoSel = document.getElementById('prRepoFilter');
  const repos = [...new Set(state.prs.map((p) => p.repo))].sort((a, b) => a.localeCompare(b));
  repoSel.innerHTML =
    `<option value="">Tous les dépôts (${repos.length})</option>` +
    repos.map((r) => `<option value="${esc(r)}">${esc(r)}</option>`).join('');
  if (repos.includes(state.prRepo)) repoSel.value = state.prRepo;
  else state.prRepo = '';

  syncTagSelect();
  renderTagBar();
}

function syncTagSelect() {
  const sel = document.getElementById('prTagFilter');
  const { tags, untagged } = collectTagStats(state.prs);
  let html = `<option value="">Tag (${tags.length})...</option>`;
  if (untagged > 0) {
    const mark = state.prTags.has('__none__') ? '✓ ' : '';
    html += `<option value="__none__">${mark}Sans tag (${untagged})</option>`;
  }
  html += tags
    .map((t) => {
      const mark = state.prTags.has(t.name) ? '✓ ' : '';
      return `<option value="${esc(t.name)}">${mark}${esc(t.name)} (${t.count})</option>`;
    })
    .join('');
  sel.innerHTML = html;
  sel.value = '';
}

function renderTagBar() {
  const bar = document.getElementById('prTagBar');
  if (!state.prTags.size) {
    bar.classList.remove('visible');
    bar.innerHTML = '';
    return;
  }
  const { map } = collectTagStats(state.prs);
  const chips = [...state.prTags]
    .map((tag) => {
      const label = tag === '__none__' ? 'Sans tag' : tag;
      const color = tag === '__none__' ? '5E6C84' : map.get(tag)?.color || '0052CC';
      return `<span class="tag-chip"><span class="tag-dot" style="background:#${esc(color)}"></span>${esc(label)}<button type="button" data-remove-tag="${esc(tag)}">×</button></span>`;
    })
    .join('');

  const modeBtn =
    state.prTags.size >= 2
      ? `<button type="button" class="btn btn-sm" id="prTagModeBtn">Mode : ${state.prTagMode === 'AND' ? 'ET' : 'OU'}</button>`
      : '';

  bar.innerHTML = `<span class="muted"><strong>Tags :</strong></span>${chips}${modeBtn}<button type="button" class="btn btn-sm" id="prClearTagsBtn">Effacer</button>`;
  bar.classList.add('visible');

  bar.querySelectorAll('[data-remove-tag]').forEach((btn) => {
    btn.addEventListener('click', () => togglePrTag(btn.dataset.removeTag));
  });
  bar.querySelector('#prTagModeBtn')?.addEventListener('click', () => {
    state.prTagMode = state.prTagMode === 'AND' ? 'OR' : 'AND';
    renderTagBar();
    renderPrs();
  });
  bar.querySelector('#prClearTagsBtn')?.addEventListener('click', () => {
    state.prTags.clear();
    syncTagSelect();
    renderTagBar();
    renderPrs();
  });
}

function getFilteredPrs() {
  const q = state.prSearch.trim().toLowerCase();
  const list = state.prs.filter((p) => {
    if (state.prTab === 'human' && (p.isBot || p.isDraft)) return false;
    if (state.prTab === 'bot' && !p.isBot) return false;
    if (state.prTab === 'draft' && !p.isDraft) return false;
    if (state.prRepo && p.repo !== state.prRepo) return false;
    if (!matchesTags(p, state.prTags, state.prTagMode)) return false;
    if (q) {
      const tags = (p.labels || []).map((l) => l.name).join(' ');
      const hay = `${p.repo} #${p.number} ${p.title} ${p.author} ${tags}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });

  if (state.prSort === 'updated') list.sort((a, b) => new Date(b.updatedAt) - new Date(a.updatedAt));
  else if (state.prSort === 'oldest') list.sort((a, b) => new Date(a.updatedAt) - new Date(b.updatedAt));
  else if (state.prSort === 'repo') list.sort((a, b) => a.repo.localeCompare(b.repo) || b.number - a.number);
  return list;
}

export function renderPrs() {
  const list = getFilteredPrs();
  const container = document.getElementById('prList');
  if (!list.length) {
    container.innerHTML = '<div class="empty-state">Aucune Pull Request correspondante.</div>';
    updateBulkBar();
    return;
  }

  container.innerHTML = list
    .map((pr) => {
      const key = prKey(pr);
      const checked = state.selectedPrs.has(key) ? 'checked' : '';
      return `
      <div class="row">
        <input type="checkbox" ${checked} data-select-pr="${esc(key)}" aria-label="Sélectionner PR #${pr.number}" />
        <div class="row-main" data-open-pr="1" data-owner="${esc(pr.owner)}" data-repo="${esc(pr.repo)}" data-number="${pr.number}">
          <div class="row-title-line">
            <span class="repo-tag">${esc(pr.repo)}</span>
            <span class="item-num">#${pr.number}</span>
            <span class="row-title">${esc(pr.title)}</span>
            ${pr.isDraft ? '<span class="lozenge lozenge-neutral">Draft</span>' : ''}
            ${pr.isBot ? '<span class="lozenge lozenge-warn">Bot</span>' : ''}
          </div>
          <div class="row-meta">
            <span><strong>${esc(pr.author)}</strong></span>
            <span>•</span>
            <span>${timeAgo(pr.updatedAt)}</span>
            ${pr.labels.map((l) => renderLabelPill('prs', l, state.prTags)).join('')}
          </div>
        </div>
        <div class="row-actions">
          <a class="btn btn-sm btn-ghost" href="${esc(pr.url)}" target="_blank" rel="noopener">${icon('external-link', { size: 13 })} GitHub</a>
          <button type="button" class="btn btn-sm" data-pr-action="launch" data-owner="${esc(pr.owner)}" data-repo="${esc(pr.repo)}" data-number="${pr.number}">${icon('bot', { size: 13 })} Corriger</button>
          <button type="button" class="btn btn-sm btn-approve" data-pr-action="approve" data-owner="${esc(pr.owner)}" data-repo="${esc(pr.repo)}" data-number="${pr.number}">${icon('check', { size: 13 })} Approuver</button>
          <button type="button" class="btn btn-sm btn-primary" data-pr-action="merge" data-owner="${esc(pr.owner)}" data-repo="${esc(pr.repo)}" data-number="${pr.number}">${icon('git-merge', { size: 13 })} Merger</button>
        </div>
      </div>`;
    })
    .join('');

  updateBulkBar();
}

function updateBulkBar() {
  const bar = document.getElementById('prBulkBar');
  document.getElementById('prSelectedCount').textContent = state.selectedPrs.size;
  bar.classList.toggle('visible', state.selectedPrs.size > 0);
}

async function runPrAction(owner, repo, number, action, btnEl) {
  if (btnEl) btnEl.disabled = true;
  try {
    if (action === 'launch') {
      const pr = state.prs.find(
        (p) => p.owner === owner && p.repo === repo && p.number === number,
      );
      const data = await api.launchPr(owner, repo, number, { title: pr?.title || '' });
      showToast(
        `Agent lancé sur ${repo}#${number} (${data.agent_selected || 'antigravity-pr-updater'}, job ${data.job_id || 'ok'})`,
        'success',
      );
      return;
    }
    const body = action === 'merge' ? { merge_method: state.settings.mergeMethod } : {};
    await api.prAction(owner, repo, number, action, body);
    if (action === 'merge' || action === 'close') {
      state.prs = state.prs.filter(
        (p) => !(p.owner === owner && p.repo === repo && p.number === number),
      );
      state.selectedPrs.delete(`${owner}/${repo}#${number}`);
      syncPrControls();
      renderPrs();
      closeDrawer();
      showToast(
        action === 'merge' ? `PR #${number} (${repo}) mergée` : `PR #${number} fermée`,
        'success',
      );
    } else {
      showToast(`PR #${number} (${repo}) approuvée`, 'success');
    }
  } catch (err) {
    showToast(err.message, 'error');
  } finally {
    if (btnEl) btnEl.disabled = false;
  }
}

async function runBulkAction(action) {
  const keys = [...state.selectedPrs];
  for (const key of keys) {
    const [ownerRepo, numStr] = key.split('#');
    const [owner, repo] = ownerRepo.split('/');
    await runPrAction(owner, repo, Number(numStr), action, null);
  }
  state.selectedPrs.clear();
  renderPrs();
}
