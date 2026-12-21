import { api } from '../api.js';
import { showToast } from '../components/toast.js';
import { icon } from '../icons.js';
import { state } from '../state.js';
import { esc, timeAgo } from '../utils.js';

const root = () => document.getElementById('view-pipelines');

function statusMeta(run) {
  if (run.status === 'in_progress' || run.status === 'queued' || run.status === 'waiting') {
    return {
      cls: 'lozenge-warn',
      label: run.status,
      svg: `<svg class="pipeline-status-svg spin" viewBox="0 0 24 24" fill="none" stroke="var(--amber)" stroke-width="2.5"><circle cx="12" cy="12" r="9" stroke-opacity="0.25"/><path d="M12 3a9 9 0 0 1 9 9" stroke-linecap="round"/></svg>`,
    };
  }
  if (run.conclusion === 'success') {
    return {
      cls: 'lozenge-ok',
      label: 'success',
      svg: `<svg class="pipeline-status-svg" viewBox="0 0 24 24" fill="none"><circle cx="12" cy="12" r="10" fill="var(--green-soft)" stroke="var(--green)" stroke-width="2"/><path d="M8 12.5l2.8 2.8L16.5 9" stroke="var(--green)" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/></svg>`,
    };
  }
  if (run.conclusion === 'failure' || run.conclusion === 'timed_out') {
    return {
      cls: 'lozenge-err',
      label: run.conclusion,
      svg: `<svg class="pipeline-status-svg" viewBox="0 0 24 24" fill="none"><circle cx="12" cy="12" r="10" fill="var(--red-soft)" stroke="var(--red)" stroke-width="2"/><path d="M9 9l6 6M15 9l-6 6" stroke="var(--red)" stroke-width="2.2" stroke-linecap="round"/></svg>`,
    };
  }
  return {
    cls: 'lozenge-neutral',
    label: run.conclusion || run.status || 'unknown',
    svg: `<svg class="pipeline-status-svg" viewBox="0 0 24 24" fill="none"><circle cx="12" cy="12" r="10" fill="var(--surface-subtle)" stroke="var(--text-muted)" stroke-width="2"/><circle cx="12" cy="12" r="3" fill="var(--text-muted)"/></svg>`,
  };
}

function repoLogoSvg(repo) {
  const r = String(repo || '').toLowerCase();
  if (r === 'jo3' || r === 'helmscharts') {
    return `<div class="pipeline-logo" style="background:#326ce522;color:#326ce5;border-color:#326ce555;" title="Kubernetes / GitOps">
      <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2"><polygon points="12 2 20 7 20 17 12 22 4 17 4 7"/><circle cx="12" cy="12" r="3"/></svg>
    </div>`;
  }
  if (r.includes('jira') || r.includes('validator')) {
    return `<div class="pipeline-logo" style="background:#0052cc22;color:#4c9aff;border-color:#4c9aff55;" title="Rust / PR Cockpit">
      <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2"><circle cx="6" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="18" r="3"/><path d="M6 9v6M9 6h5a4 4 0 0 1 4 4v5"/></svg>
    </div>`;
  }
  if (r.includes('amaraki') || r.includes('kusanagi') || r.includes('iris') || r.includes('pylos') || r.includes('mnemosyne') || r.includes('moshi')) {
    return `<div class="pipeline-logo" style="background:#a371f722;color:#a371f7;border-color:#a371f755;" title="Section 9 AI">
      <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 2l2.4 6.6L21 11l-6.6 2.4L12 20l-2.4-6.6L3 11l6.6-2.4z"/></svg>
    </div>`;
  }
  if (r.includes('mcp')) {
    return `<div class="pipeline-logo" style="background:#007a5222;color:#3fb950;border-color:#3fb95055;" title="MCP Server">
      <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 2v6M8 8h8l-1 7H9L8 8zM10 15v5M14 15v5"/></svg>
    </div>`;
  }
  return `<div class="pipeline-logo" style="background:var(--accent-soft);color:var(--accent);border-color:var(--border);" title="GitHub Actions">
    <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2"><polygon points="6 4 20 12 6 20 6 4"/></svg>
  </div>`;
}

function eventIcon(ev) {
  if (ev === 'push') return icon('refresh', { size: 12 });
  if (ev === 'pull_request') return icon('git-pull-request', { size: 12 });
  if (ev === 'schedule') return icon('clock', { size: 12 });
  if (ev === 'workflow_dispatch') return icon('play', { size: 12 });
  return icon('zap', { size: 12 });
}

let onTabChangeHook = null;

export function setPipelineTab(tab, { render = true } = {}) {
  const valid = ['all', 'running', 'failed', 'success'];
  state.pipelineTab = valid.includes(tab) ? tab : 'all';
  localStorage.setItem('pipeline_tab', state.pipelineTab);
  document.querySelectorAll('#pipelineTabs .pill-tab').forEach((b) => {
    b.classList.toggle('active', b.dataset.ptab === state.pipelineTab);
  });
  if (render) renderPipelines();
}

export function initPipelinesView({ onTabChange } = {}) {
  onTabChangeHook = onTabChange || null;
  root().innerHTML = `
    <div class="toolbar">
      <div class="pill-tabs" id="pipelineTabs">
        <button type="button" class="pill-tab active" data-ptab="all">Tous (<span id="pcAll">0</span>)</button>
        <button type="button" class="pill-tab" data-ptab="running">En cours (<span id="pcRun">0</span>)</button>
        <button type="button" class="pill-tab" data-ptab="failed">Échecs (<span id="pcFail">0</span>)</button>
        <button type="button" class="pill-tab" data-ptab="success">Réussis (<span id="pcOk">0</span>)</button>
      </div>
      <div class="filter-controls">
        <input type="search" id="pipelineSearch" placeholder="Filtrer workflow, branche, SHA..." />
        <select id="pipelineRepoFilter"><option value="">Tous les dépôts</option></select>
      </div>
    </div>
    <div class="card" id="pipelinesList"></div>
  `;

  document.getElementById('pipelineTabs').addEventListener('click', (evt) => {
    const btn = evt.target.closest('[data-ptab]');
    if (!btn) return;
    setPipelineTab(btn.dataset.ptab);
    onTabChangeHook?.(state.pipelineTab);
  });

  document.getElementById('pipelineSearch').addEventListener('input', (evt) => {
    state.pipelineSearch = evt.target.value;
    renderPipelines();
  });

  document.getElementById('pipelineRepoFilter').addEventListener('change', (evt) => {
    state.pipelineRepo = evt.target.value;
    renderPipelines();
  });
}

export async function loadPipelines(refresh = false) {
  const list = document.getElementById('pipelinesList');
  if (list && !state.pipelines.length) {
    list.innerHTML = '<div class="empty-state">Chargement des workflows GitHub Actions...</div>';
  }
  try {
    const data = await api.listPipelines(state.settings.owner, refresh);
    state.pipelines = Array.isArray(data.runs) ? data.runs : [];
    const badge = document.getElementById('navPipelineCount');
    if (badge) badge.textContent = String(state.pipelines.length);
    updateRepoOptions();
    updateCounts();
    renderPipelines();
  } catch (err) {
    if (list) list.innerHTML = `<div class="empty-state">${icon('alert-triangle', { size: 22 })}<span>${esc(err.message)}</span></div>`;
    showToast(err.message, 'error');
  }
}

function updateRepoOptions() {
  const sel = document.getElementById('pipelineRepoFilter');
  if (!sel) return;
  const repos = [...new Set(state.pipelines.map((r) => r.repo))].sort((a, b) => a.localeCompare(b));
  sel.innerHTML = `<option value="">Tous les dépôts (${repos.length})</option>` +
    repos.map((r) => `<option value="${esc(r)}">${esc(r)}</option>`).join('');
  sel.value = state.pipelineRepo;
}

function updateCounts() {
  const runs = state.pipelines;
  const running = runs.filter((r) => r.status === 'in_progress' || r.status === 'queued' || r.status === 'waiting').length;
  const failed = runs.filter((r) => r.conclusion === 'failure' || r.conclusion === 'timed_out').length;
  const ok = runs.filter((r) => r.conclusion === 'success').length;
  document.getElementById('pcAll').textContent = String(runs.length);
  document.getElementById('pcRun').textContent = String(running);
  document.getElementById('pcFail').textContent = String(failed);
  document.getElementById('pcOk').textContent = String(ok);
}

function renderPipelines() {
  const list = document.getElementById('pipelinesList');
  if (!list) return;

  const q = state.pipelineSearch.trim().toLowerCase();
  const filtered = state.pipelines.filter((r) => {
    if (state.pipelineTab === 'running' && !['in_progress', 'queued', 'waiting'].includes(r.status)) return false;
    if (state.pipelineTab === 'failed' && !['failure', 'timed_out'].includes(r.conclusion)) return false;
    if (state.pipelineTab === 'success' && r.conclusion !== 'success') return false;
    if (state.pipelineRepo && r.repo !== state.pipelineRepo) return false;
    if (q) {
      const hay = `${r.repo} ${r.workflowName} ${r.displayTitle} ${r.headBranch} ${r.headSha} ${r.actor}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });

  if (!filtered.length) {
    list.innerHTML = '<div class="empty-state">Aucun pipeline ne correspond aux filtres.</div>';
    return;
  }

  list.innerHTML = filtered
    .map((r) => {
      const meta = statusMeta(r);
      const prLinks = (r.pullRequests || [])
        .map((p) => `<a class="lozenge lozenge-neutral" href="${esc(p.url)}" target="_blank" rel="noopener">PR #${p.number}</a>`)
        .join(' ');
      return `
      <div class="row pipeline-row">
        <div class="pipeline-icon" title="${esc(meta.label)}">${repoLogoSvg(r.repo)}</div>
        <div style="min-width:0;">
          <div class="row-title-line">
            ${meta.svg}
            <span class="repo-tag">${esc(r.repo)}</span>
            <a class="row-title" href="${esc(r.htmlUrl)}" target="_blank" rel="noopener">${esc(r.workflowName)}</a>
            <span class="lozenge ${meta.cls}">${esc(meta.label)}</span>
            ${prLinks}
          </div>
          ${r.displayTitle ? `<div class="pipeline-subtitle">${esc(r.displayTitle)}</div>` : ''}
          <div class="row-meta">
            ${r.headBranch ? `<span class="pipeline-chip">${icon('git-branch', { size: 12 })} <code>${esc(r.headBranch)}</code></span>` : ''}
            ${r.headSha ? `<span class="pipeline-chip"><code>${esc(r.headSha)}</code></span>` : ''}
            ${r.event ? `<span class="pipeline-chip">${eventIcon(r.event)} ${esc(r.event)}</span>` : ''}
            ${r.actor ? `<span class="pipeline-chip">${r.actorAvatar ? `<img class="avatar" src="${esc(r.actorAvatar)}" alt="" loading="lazy" /> ` : ''}${esc(r.actor)}</span>` : ''}
            ${r.updatedAt ? `<span class="muted">${timeAgo(r.updatedAt)}</span>` : ''}
          </div>
        </div>
        <div class="row-actions pipeline-actions">
          <a class="btn btn-sm pipeline-log-btn" href="${esc(r.htmlUrl)}" target="_blank" rel="noopener">${icon('external-link', { size: 13 })} Logs GitHub</a>
        </div>
      </div>`;
    })
    .join('');
}
