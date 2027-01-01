import { api } from '../api.js';
import { openIssueDrawer } from '../components/drawer.js';
import { showToast } from '../components/toast.js';
import { icon } from '../icons.js';
import { state } from '../state.js';
import {
  collectTagStats,
  esc,
  matchesTags,
  priorityLozenge,
  renderLabelPill,
  statusLozenge,
  timeAgo,
} from '../utils.js';

const root = () => document.getElementById('view-issues');
let onOpenIssueHook = null;
let onTabChangeHook = null;

export function setIssueTab(tab, { render = true } = {}) {
  const valid = ['ready', 'all', 'p01', 'in-progress', 'blocked'];
  state.issueTab = valid.includes(tab) ? tab : 'ready';
  localStorage.setItem('issue_tab', state.issueTab);
  document.querySelectorAll('#issueTabs .pill-tab').forEach((t) => {
    t.classList.toggle('active', t.dataset.itab === state.issueTab);
  });
  if (render) renderIssues();
}

export function openIssueByParams(owner, repo, number) {
  return openIssueDrawer(owner, repo, Number(number), {
    onLaunch: launchIssue,
    onToggleTag: toggleIssueTag,
  });
}

export function initIssuesView({ onOpenIssue, onTabChange } = {}) {
  onOpenIssueHook = onOpenIssue || null;
  onTabChangeHook = onTabChange || null;
  root().innerHTML = `
    <div class="toolbar">
      <div class="pill-tabs" id="issueTabs">
        <button type="button" class="pill-tab active" data-itab="ready">Prêtes (<span id="icReady">0</span>)</button>
        <button type="button" class="pill-tab" data-itab="all">Toutes (<span id="icAll">0</span>)</button>
        <button type="button" class="pill-tab" data-itab="p01">P0 / P1 (<span id="icP01">0</span>)</button>
        <button type="button" class="pill-tab" data-itab="in-progress">En cours (<span id="icProg">0</span>)</button>
        <button type="button" class="pill-tab" data-itab="blocked">Bloquées (<span id="icBlocked">0</span>)</button>
      </div>
      <div class="filter-controls">
        <input type="search" id="issueSearch" placeholder="Rechercher issue, dépôt, tag..." />
        <select id="issueRepoFilter"><option value="">Tous les dépôts</option></select>
        <select id="issueTagFilter"><option value="">Tag...</option></select>
        <button type="button" id="newIssueBtn" class="btn btn-primary hidden" title="Créer une nouvelle issue GitHub">${icon('plus', { size: 14 })} Nouvelle issue</button>
        <button type="button" id="planPoBtn" class="btn btn-approve">${icon('compass', { size: 14 })} Planifier (PO)</button>
        <button type="button" id="deliveryLoopBtn" class="btn btn-primary">${icon('rocket', { size: 14 })} Boucle Agentique</button>
      </div>
    </div>

    <div id="issueTagBar" class="tag-bar"></div>
    <div id="createIssuePanel" class="card hidden" style="margin-bottom: 12px; padding: 14px;" role="region" aria-label="Créer une issue GitHub">
      <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px;">
        <strong>Créer une issue GitHub <span id="createIssueTargetRepo" class="label-chip" style="margin-left:6px;"></span></strong>
        <button type="button" id="cancelCreateIssueBtn" class="btn" aria-label="Fermer le formulaire">Fermer</button>
      </div>
      <form id="createIssueForm" style="display:flex;flex-direction:column;gap:10px;">
        <label style="display:flex;flex-direction:column;gap:4px;">
          <span>Titre *</span>
          <input type="text" id="createIssueTitle" maxlength="256" required placeholder="Ex: Amélioration UX du tiroir PR" />
        </label>
        <label style="display:flex;flex-direction:column;gap:4px;">
          <span>Description</span>
          <textarea id="createIssueBody" rows="4" placeholder="Décrivez le contexte, les étapes de reproduction ou la suggestion..."></textarea>
        </label>
        <label style="display:flex;flex-direction:column;gap:4px;">
          <span>Labels (séparés par des virgules, optionnel)</span>
          <input type="text" id="createIssueLabels" placeholder="ux, feedback, bug" />
        </label>
        <div id="createIssueError" class="hidden" style="color:var(--danger, #e5484d);font-size:0.9rem;"></div>
        <div style="display:flex;justify-content:flex-end;gap:8px;">
          <button type="submit" id="submitCreateIssueBtn" class="btn btn-primary">Créer l'issue</button>
        </div>
      </form>
    </div>
    <div id="deliveryLoopResult" class="card hidden" style="margin-bottom: 12px; padding: 12px;"></div>

    <div id="issueList" class="card">
      <div class="empty-state">Chargement des issues...</div>
    </div>
  `;

  document.getElementById('issueTabs').addEventListener('click', (evt) => {
    const btn = evt.target.closest('[data-itab]');
    if (!btn) return;
    setIssueTab(btn.dataset.itab);
    onTabChangeHook?.(state.issueTab);
  });

  document.getElementById('issueSearch').addEventListener('input', (evt) => {
    state.issueSearch = evt.target.value;
    renderIssues();
  });

  document.getElementById('issueRepoFilter').addEventListener('change', (evt) => {
    state.issueRepo = evt.target.value;
    renderIssues();
  });

  document.getElementById('issueTagFilter').addEventListener('change', (evt) => {
    const val = evt.target.value;
    evt.target.value = '';
    if (val) toggleIssueTag(val);
  });

  document.getElementById('deliveryLoopBtn').addEventListener('click', runDeliveryLoop);

  document.getElementById('planPoBtn').addEventListener('click', triggerPlan);

  document.getElementById('newIssueBtn')?.addEventListener('click', () => {
    const panel = document.getElementById('createIssuePanel');
    if (!panel) return;
    panel.classList.toggle('hidden');
    if (!panel.classList.contains('hidden')) {
      document.getElementById('createIssueTitle')?.focus();
    }
  });
  document.getElementById('cancelCreateIssueBtn')?.addEventListener('click', () => {
    document.getElementById('createIssuePanel')?.classList.add('hidden');
  });
  document.getElementById('createIssueForm')?.addEventListener('submit', handleCreateIssueSubmit);
  updateIssueCreationVisibility();

  document.getElementById('issueList').addEventListener('click', (evt) => {
    const tagPill = evt.target.closest('[data-tag-name]');
    if (tagPill) {
      evt.stopPropagation();
      toggleIssueTag(tagPill.dataset.tagName);
      return;
    }

    const launchBtn = evt.target.closest('[data-launch-issue]');
    if (launchBtn) {
      evt.stopPropagation();
      const { owner, repo, number, launchAgent } = launchBtn.dataset;
      launchIssue(owner, repo, Number(number), launchBtn, launchAgent || null);
      return;
    }

    const rowMain = evt.target.closest('[data-open-issue]');
    if (rowMain) {
      const { owner, repo, number } = rowMain.dataset;
      if (onOpenIssueHook) {
        onOpenIssueHook(owner, repo, Number(number));
      } else {
        openIssueByParams(owner, repo, Number(number));
      }
    }
  });
}

export async function loadIssues(refresh = false, { silent = false } = {}) {
  try {
    const data = await api.listIssues(state.settings.owner, refresh);
    state.issues = data.issues || [];
    syncIssueControls();
    renderIssues();
  } catch (err) {
    if (!silent || !state.issues.length) {
      document.getElementById('issueList').innerHTML = `<div class="empty-state">Erreur : ${esc(err.message)}</div>`;
      if (!silent) showToast(err.message, 'error');
    }
    throw err;
  }
}

function toggleIssueTag(tag) {
  if (state.issueTags.has(tag)) state.issueTags.delete(tag);
  else state.issueTags.add(tag);
  syncTagSelect();
  renderTagBar();
  renderIssues();
}

function syncIssueControls() {
  document.getElementById('navIssueCount').textContent = state.issues.length;
  document.getElementById('icAll').textContent = state.issues.length;
  document.getElementById('icReady').textContent = state.issues.filter((i) => i.status === 'ready').length;
  document.getElementById('icP01').textContent = state.issues.filter(
    (i) => i.priority === 'P0' || i.priority === 'P1',
  ).length;
  document.getElementById('icProg').textContent = state.issues.filter(
    (i) => i.status === 'in-progress',
  ).length;
  document.getElementById('icBlocked').textContent = state.issues.filter(
    (i) => i.status === 'blocked',
  ).length;

  const repoSel = document.getElementById('issueRepoFilter');
  const repos = [...new Set(state.issues.map((i) => i.repo))].sort((a, b) => a.localeCompare(b));
  repoSel.innerHTML =
    `<option value="">Tous les dépôts (${repos.length})</option>` +
    repos.map((r) => `<option value="${esc(r)}">${esc(r)}</option>`).join('');
  if (repos.includes(state.issueRepo)) repoSel.value = state.issueRepo;
  else state.issueRepo = '';

  syncTagSelect();
  renderTagBar();
}

function syncTagSelect() {
  const sel = document.getElementById('issueTagFilter');
  const { tags, untagged } = collectTagStats(state.issues);
  let html = `<option value="">Tag (${tags.length})...</option>`;
  if (untagged > 0) {
    const mark = state.issueTags.has('__none__') ? '✓ ' : '';
    html += `<option value="__none__">${mark}Sans tag (${untagged})</option>`;
  }
  html += tags
    .map((t) => {
      const mark = state.issueTags.has(t.name) ? '✓ ' : '';
      return `<option value="${esc(t.name)}">${mark}${esc(t.name)} (${t.count})</option>`;
    })
    .join('');
  sel.innerHTML = html;
  sel.value = '';
}

function renderTagBar() {
  const bar = document.getElementById('issueTagBar');
  if (!state.issueTags.size) {
    bar.classList.remove('visible');
    bar.innerHTML = '';
    return;
  }
  const { map } = collectTagStats(state.issues);
  const chips = [...state.issueTags]
    .map((tag) => {
      const label = tag === '__none__' ? 'Sans tag' : tag;
      const color = tag === '__none__' ? '5E6C84' : map.get(tag)?.color || '0052CC';
      return `<span class="tag-chip"><span class="tag-dot" style="background:#${esc(color)}"></span>${esc(label)}<button type="button" data-remove-tag="${esc(tag)}">×</button></span>`;
    })
    .join('');

  const modeBtn =
    state.issueTags.size >= 2
      ? `<button type="button" class="btn btn-sm" id="issueTagModeBtn">Mode : ${state.issueTagMode === 'AND' ? 'ET' : 'OU'}</button>`
      : '';

  bar.innerHTML = `<span class="muted"><strong>Tags :</strong></span>${chips}${modeBtn}<button type="button" class="btn btn-sm" id="issueClearTagsBtn">Effacer</button>`;
  bar.classList.add('visible');

  bar.querySelectorAll('[data-remove-tag]').forEach((btn) => {
    btn.addEventListener('click', () => toggleIssueTag(btn.dataset.removeTag));
  });
  bar.querySelector('#issueTagModeBtn')?.addEventListener('click', () => {
    state.issueTagMode = state.issueTagMode === 'AND' ? 'OR' : 'AND';
    renderTagBar();
    renderIssues();
  });
  bar.querySelector('#issueClearTagsBtn')?.addEventListener('click', () => {
    state.issueTags.clear();
    syncTagSelect();
    renderTagBar();
    renderIssues();
  });
}

export function renderIssues() {
  const q = state.issueSearch.trim().toLowerCase();
  const list = state.issues.filter((i) => {
    if (state.issueTab === 'ready' && i.status !== 'ready') return false;
    if (state.issueTab === 'p01' && i.priority !== 'P0' && i.priority !== 'P1') return false;
    if (state.issueTab === 'in-progress' && i.status !== 'in-progress') return false;
    if (state.issueTab === 'blocked' && i.status !== 'blocked') return false;
    if (state.issueRepo && i.repo !== state.issueRepo) return false;
    if (!matchesTags(i, state.issueTags, state.issueTagMode)) return false;
    if (q) {
      const tags = (i.labels || []).map((l) => l.name).join(' ');
      const hay = `${i.repo} #${i.number} ${i.title} ${i.priority} ${i.status} ${tags}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });

  const container = document.getElementById('issueList');
  if (!list.length) {
    container.innerHTML = '<div class="empty-state">Aucune issue correspondante dans ce filtre.</div>';
    return;
  }

  container.innerHTML = list
    .map(
      (i) => `
      <div class="row row-no-check">
        <div>${priorityLozenge(i.priority)}</div>
        <div class="row-main" data-open-issue="1" data-owner="${esc(i.owner)}" data-repo="${esc(i.repo)}" data-number="${i.number}">
          <div class="row-title-line">
            <span class="repo-tag">${esc(i.repo)}</span>
            <span class="item-num">#${i.number}</span>
            <span class="row-title">${esc(i.title)}</span>
            ${statusLozenge(i.status)}
            ${i.issueType ? `<span class="lozenge lozenge-neutral">${esc(i.issueType)}</span>` : ''}
          </div>
          <div class="row-meta">
            <span>${timeAgo(i.updatedAt)}</span>
            <span>•</span>
            <span>${i.comments} comm.</span>
            ${(i.labels || []).map((l) => renderLabelPill('issues', l, state.issueTags)).join('')}
          </div>
        </div>
        <div class="row-actions">
          <a class="btn btn-sm btn-ghost" href="${esc(i.url)}" target="_blank" rel="noopener">${icon('external-link', { size: 13 })} GitHub</a>
          <button type="button" class="btn btn-sm btn-approve" data-launch-issue="1" data-launch-agent="agent-ishikawa-strata" data-owner="${esc(i.owner)}" data-repo="${esc(i.repo)}" data-number="${i.number}" title="Lancer sur OpenCode + Strata (glimmer-gsq-rco-iq3_s)">${icon('zap', { size: 13 })} Strata</button>
          <button type="button" class="btn btn-sm btn-primary" data-launch-issue="1" data-owner="${esc(i.owner)}" data-repo="${esc(i.repo)}" data-number="${i.number}" title="Lancer sur Amaraki (${esc(state.settings.agent || 'agent-ishikawa')})">${icon('rocket', { size: 13 })} Lancer</button>
        </div>
      </div>`,
    )
    .join('');
}

async function launchIssue(owner, repo, number, btnEl, agentOverride = null) {
  const issue = state.issues.find(
    (i) => i.owner === owner && i.repo === repo && i.number === number,
  );
  const agent = agentOverride || state.settings.agent || 'agent-ishikawa';
  if (btnEl) btnEl.disabled = true;
  try {
    const data = await api.launchIssue(owner, repo, number, {
      agent,
      title: issue?.title || '',
      harness: state.settings.harness || undefined,
      model: state.settings.model || undefined,
    });
    showToast(`Lancé sur ${data.agent_selected || agent} (job ${data.job_id || 'ok'})`, 'success');
  } catch (err) {
    showToast(err.message, 'error');
  } finally {
    if (btnEl) btnEl.disabled = false;
  }
}

async function triggerPlan(evt) {
  const btn = evt.currentTarget;
  btn.disabled = true;
  try {
    const data = await api.triggerPlan();
    showToast(
      `Planification PO lancée (${data.agent_selected || 'agent-product-owner'}, job ${data.job_id || 'ok'})`,
      'success',
    );
  } catch (err) {
    showToast(err.message, 'error');
  } finally {
    btn.disabled = false;
  }
}

async function runDeliveryLoop(evt) {
  const btn = evt.currentTarget;
  const panel = document.getElementById('deliveryLoopResult');
  btn.disabled = true;
  if (panel) {
    panel.classList.remove('hidden');
    panel.innerHTML = '<div class="empty-state">Analyse des issues prêtes et validation des raisons de blocage...</div>';
  }
  try {
    const data = await api.triggerDeliveryLoop();
    renderDeliveryLoopResult(data);
    if (data.ok && data.trigger?.job_id) {
      showToast(`Boucle agentique lancée (job ${data.trigger.job_id})`, 'success');
    } else if (data.triggerError) {
      showToast(`Analyse terminée, blocage orchestrateur : ${data.triggerError}`, 'error');
    } else {
      showToast('Analyse de la boucle agentique terminée', 'success');
    }
  } catch (err) {
    if (panel) {
      panel.classList.remove('hidden');
      panel.innerHTML = `<div class="empty-state">Erreur boucle agentique : ${esc(err.message)}</div>`;
    }
    showToast(err.message, 'error');
  } finally {
    btn.disabled = false;
  }
}

function renderDeliveryLoopResult(data) {
  const panel = document.getElementById('deliveryLoopResult');
  if (!panel) return;
  panel.classList.remove('hidden');
  const candidates = data.candidates || [];
  const quotaBadge = data.quotaAvailable
    ? '<span class="badge badge-approved">Quota OK</span>'
    : '<span class="badge badge-failed">Quota saturé</span>';
  const jobInfo = data.trigger?.job_id
    ? `<span class="badge badge-approved">Orchestrateur : ${esc(data.trigger.job_id)}</span>`
    : data.triggerError
      ? `<span class="badge badge-failed">Refus orchestrateur : ${esc(data.triggerError)}</span>`
      : '';

  const rows = candidates.length
    ? candidates.map((c) => {
        const badge = c.launchable
          ? '<span class="badge badge-approved">Prête à lancer</span>'
          : '<span class="badge badge-changes">Bloquée</span>';
        const reasons = (c.blockingReasons || []).length
          ? `<div class="pr-meta">${c.blockingReasons.map((r) => `<span class="label-chip">${esc(r)}</span>`).join(' ')}</div>`
          : '<div class="pr-meta"><span class="label-chip">Aucun blocage détecté</span></div>';
        return `
          <div style="display:flex;justify-content:space-between;align-items:flex-start;gap:10px;padding:8px 0;border-top:1px solid var(--border-subtle);">
            <div>
              <a href="${esc(c.url)}" target="_blank" rel="noopener"><strong>${esc(c.repo)}#${c.number}</strong></a>
              <span> — ${esc(c.title)}</span>
              ${reasons}
            </div>
            <div>${badge}</div>
          </div>`;
      }).join('')
    : '<div class="empty-state">Aucune issue status/ready trouvée.</div>';

  panel.innerHTML = `
    <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:8px;margin-bottom:8px;">
      <strong>Boucle agentique : ${data.readyCount ?? 0} prête(s) · ${data.launchableCount ?? 0} lançable(s) · ${data.blockedCount ?? 0} bloquée(s)</strong>
      <div style="display:flex;gap:6px;flex-wrap:wrap;">${quotaBadge}${jobInfo}</div>
    </div>
    ${rows}
  `;
}

export function updateIssueCreationVisibility() {
  const btn = document.getElementById('newIssueBtn');
  const repoChip = document.getElementById('createIssueTargetRepo');
  const enabled = Boolean(state.auth?.issueCreationEnabled);
  if (btn) btn.classList.toggle('hidden', !enabled);
  if (repoChip) repoChip.textContent = state.auth?.targetIssueRepo || '';
}

async function handleCreateIssueSubmit(evt) {
  evt.preventDefault();
  const titleEl = document.getElementById('createIssueTitle');
  const bodyEl = document.getElementById('createIssueBody');
  const labelsEl = document.getElementById('createIssueLabels');
  const errEl = document.getElementById('createIssueError');
  const submitBtn = document.getElementById('submitCreateIssueBtn');

  const title = (titleEl?.value || '').trim();
  const body = (bodyEl?.value || '').trim();
  const labels = (labelsEl?.value || '')
    .split(',')
    .map((s) => s.trim())
    .filter(Boolean);

  if (errEl) {
    errEl.classList.add('hidden');
    errEl.textContent = '';
  }
  if (!title) {
    if (errEl) {
      errEl.textContent = "Le titre de l'issue est obligatoire.";
      errEl.classList.remove('hidden');
    }
    return;
  }

  if (submitBtn) submitBtn.disabled = true;
  try {
    const created = await api.createIssue({
      title,
      body,
      labels,
      repo: state.auth?.targetIssueRepo || undefined,
    });
    showToast(`Issue #${created.number} créée sur ${created.repo}`, 'ok');
    if (titleEl) titleEl.value = '';
    if (bodyEl) bodyEl.value = '';
    if (labelsEl) labelsEl.value = '';
    document.getElementById('createIssuePanel')?.classList.add('hidden');
    const resultPanel = document.getElementById('deliveryLoopResult');
    if (resultPanel) {
      resultPanel.classList.remove('hidden');
      resultPanel.innerHTML = `<strong>Issue créée :</strong> <a href="${esc(created.htmlUrl)}" target="_blank" rel="noopener">${esc(created.repo)}#${created.number} — ${esc(created.title)}</a>`;
    }
  } catch (err) {
    if (errEl) {
      errEl.textContent = err.message || "Échec de la création de l'issue.";
      errEl.classList.remove('hidden');
    }
    showToast(err.message || "Échec de la création de l'issue", 'error');
  } finally {
    if (submitBtn) submitBtn.disabled = false;
  }
}
