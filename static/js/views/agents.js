import { api } from '../api.js';
import { openAgentLogsDrawer } from '../components/drawer.js';
import { showToast } from '../components/toast.js';
import { icon } from '../icons.js';
import { state } from '../state.js';
import { esc, timeAgo } from '../utils.js';

const root = () => document.getElementById('view-agents');
let pollTimer = null;

function parseTokenCount(raw) {
  if (typeof raw === 'number' && Number.isFinite(raw)) return raw;
  if (!raw) return 0;
  const s = String(raw).trim().toLowerCase().replace(/\s+/g, '');
  const m = s.match(/^([0-9]+(?:[.,][0-9]+)?)\s*([km])?$/);
  if (!m) return 0;
  const n = parseFloat(m[1].replace(',', '.'));
  if (m[2] === 'm') return Math.round(n * 1_000_000);
  if (m[2] === 'k') return Math.round(n * 1_000);
  return Math.round(n);
}

function fmtTokens(n) {
  if (!n || n <= 0) return '0';
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}k`;
  return String(n);
}

function updateBadge(count) {
  const badge = document.getElementById('navAgentCount');
  const dot = document.getElementById('navAgentDot');
  if (badge) badge.textContent = String(count);
  if (dot) dot.style.display = count > 0 ? 'inline-block' : 'none';
}

let onOpenAgentHook = null;

export function openAgentByParams(jobId, label) {
  return openAgentLogsDrawer(jobId, label || jobId);
}

export function initAgentsView({ onOpenAgent } = {}) {
  onOpenAgentHook = onOpenAgent || null;
  root().innerHTML = `
    <div class="toolbar">
      <div class="meta-inline">
        <h2 class="section-heading">${icon('bot', { size: 18 })} Cockpit Agents Amaraki</h2>
        <span class="muted small" id="agentsUpdatedAt"></span>
      </div>
      <div class="meta-inline">
        <button type="button" class="btn btn-sm" id="agentsRefreshBtn">${icon('refresh', { size: 13 })} Actualiser</button>
      </div>
    </div>
    <div id="harnessesPanel"></div>
    <div id="agentsList"></div>
  `;

  document.getElementById('agentsRefreshBtn').addEventListener('click', () => loadAgents(true));

  root().addEventListener('submit', async (evt) => {
    const form = evt.target.closest('#launchHarnessAgentForm');
    if (!form) return;
    evt.preventDefault();
    const harness = form.querySelector('#launchHarnessSelect')?.value || '';
    const model = form.querySelector('#launchModelSelect')?.value || '';
    const repo = form.querySelector('#launchRepoInput')?.value.trim() || '';
    const instruction = form.querySelector('#launchInstructionInput')?.value.trim() || '';
    const submitBtn = form.querySelector('button[type="submit"]');
    if (!harness || !instruction) {
      showToast('Sélectionnez un harness et saisissez une instruction.', 'error');
      return;
    }
    if (submitBtn) submitBtn.disabled = true;
    try {
      const res = await api.launchAgent({
        harness,
        model: model || undefined,
        repo: repo || undefined,
        instruction,
      });
      showToast(
        `Agent lancé via ${res.harness} (${res.model || 'modèle par défaut'})`,
        'success',
      );
      const instrInput = form.querySelector('#launchInstructionInput');
      if (instrInput) instrInput.value = '';
      await loadAgents(false);
    } catch (err) {
      showToast(err.message, 'error');
    } finally {
      if (submitBtn) submitBtn.disabled = false;
    }
  });

  root().addEventListener('click', async (evt) => {
    const logsBtn = evt.target.closest('[data-agent-logs]');
    if (logsBtn) {
      const jobId = logsBtn.dataset.agentLogs;
      const label = logsBtn.dataset.agentLabel || jobId;
      if (onOpenAgentHook) {
        onOpenAgentHook(jobId, label);
      } else {
        openAgentByParams(jobId, label);
      }
      return;
    }

    const stopBtn = evt.target.closest('[data-agent-stop]');
    if (stopBtn) {
      const jobId = stopBtn.dataset.agentStop;
      const reason = window.prompt(
        `Motif d'arrêt pour le job ${jobId} :`,
        'Arrêt manuel depuis le cockpit PR Validator',
      );
      if (reason === null) return;
      stopBtn.disabled = true;
      stopBtn.textContent = 'Arrêt...';
      try {
        await api.stopAgent(jobId, reason);
        showToast(`Agent ${jobId} arrêté`, 'success');
        await loadAgents(true);
      } catch (err) {
        showToast(err.message, 'error');
        stopBtn.disabled = false;
        stopBtn.textContent = 'Stopper';
      }
    }
  });
}

export function startAgentsPolling() {
  if (pollTimer) clearInterval(pollTimer);
  pollTimer = setInterval(() => {
    loadAgents(false);
  }, state.view === 'agents' ? 10000 : 25000);
}

export async function loadAgents(showFeedback = false) {
  try {
    const [runRes, recRes, harnessRes, quotaRes] = await Promise.allSettled([
      api.listRunningAgents(),
      api.listRecentAgents(20),
      api.listHarnesses(),
      api.getQuotaOverview(false),
    ]);
    const data = runRes.status === 'fulfilled' ? runRes.value : { jobs: [], error: runRes.reason?.message || '' };
    const recData = recRes.status === 'fulfilled' ? recRes.value : { jobs: [] };
    if (harnessRes.status === 'fulfilled') {
      state.harnesses = Array.isArray(harnessRes.value.harnesses) ? harnessRes.value.harnesses : [];
    }
    if (quotaRes.status === 'fulfilled') {
      state.quotaOverview = quotaRes.value;
    }
    state.agents = Array.isArray(data.jobs) ? data.jobs : [];
    state.recentAgents = Array.isArray(recData.jobs) ? recData.jobs : [];
    state.agentsError = data.error || '';
    updateBadge(state.agents.length);
    if (state.view === 'agents' || document.getElementById('agentsList')) {
      renderHarnessesPanel();
      renderAgents();
    }
    const ts = document.getElementById('agentsUpdatedAt');
    if (ts) ts.textContent = `Mis à jour ${new Date().toLocaleTimeString('fr-FR')}`;
    if (showFeedback) showToast(`${state.agents.length} agent(s) actif(s), ${state.recentAgents.length} récent(s)`, 'success');
  } catch (err) {
    state.agentsError = err.message;
    if (state.view === 'agents') renderAgents();
  }
}

function renderHarnessesPanel() {
  const panel = document.getElementById('harnessesPanel');
  if (!panel) return;
  const harnesses = Array.isArray(state.harnesses) ? state.harnesses : [];
  const freeLlms = Array.isArray(state.quotaOverview?.free_llms) ? state.quotaOverview.free_llms : [];

  if (!harnesses.length) {
    panel.innerHTML = '';
    return;
  }

  const cardsHtml = harnesses
    .map(
      (h) => `
      <div class="quota-card">
        <div class="row-title-line" style="justify-content:space-between;">
          <strong>${esc(h.display_name || h.name)}</strong>
          <span class="lozenge ${h.enabled ? 'lozenge-ok' : 'lozenge-neutral'}">${h.enabled ? 'Disponible' : 'Désactivé'}</span>
        </div>
        <div class="meta-inline" style="margin-top:6px;">
          <span class="lozenge lozenge-neutral">${esc(h.name)}</span>
          <a class="small" href="${esc(h.repo_url)}" target="_blank" rel="noopener">${esc(h.repo_url)} ↗</a>
        </div>
        ${h.description ? `<p class="muted small" style="margin:6px 0;">${esc(h.description)}</p>` : ''}
        <div class="muted small">Entrypoint: <code>${esc(h.entrypoint)}</code></div>
        ${
          Array.isArray(h.supported_providers) && h.supported_providers.length
            ? `<div class="meta-inline" style="margin-top:6px;">${h.supported_providers
                .map((p) => `<span class="lozenge lozenge-neutral">${esc(p)}</span>`)
                .join('')}</div>`
            : ''
        }
      </div>
    `,
    )
    .join('');

  const harnessOpts = harnesses
    .filter((h) => h.enabled)
    .map((h) => `<option value="${esc(h.name)}">${esc(h.display_name || h.name)}</option>`)
    .join('');

  const modelOpts = [
    ...freeLlms.map(
      (m) =>
        `<option value="${esc(m.id)}">${esc(m.display_name || m.model)} (${esc(m.provider)} · ${Math.round(m.remaining_percent ?? 100)}% restant)</option>`,
    ),
    '<option value="kirokli/default">KiroKli Default (Quota KiroKli)</option>',
  ].join('');

  panel.innerHTML = `
    <div style="margin-bottom:18px;">
      <div class="row-title-line" style="justify-content:space-between;margin-bottom:10px;">
        <h3 style="margin:0;font-size:14px;">Harnesses disponibles (${harnesses.length})</h3>
        <span class="muted small">Opencode (pi) &amp; KiroKli CLI</span>
      </div>
      <div class="quota-grid" style="margin-bottom:14px;">${cardsHtml}</div>

      <div class="card card-padded">
        <strong style="display:block;margin-bottom:10px;font-size:13.5px;">Lancer un agent avec Harness &amp; Modèle LLM</strong>
        <form id="launchHarnessAgentForm" style="display:grid;gap:10px;">
          <div class="form-grid">
            <div class="field" style="margin:0;">
              <label for="launchHarnessSelect">Harness</label>
              <select id="launchHarnessSelect">${harnessOpts}</select>
            </div>
            <div class="field" style="margin:0;">
              <label for="launchModelSelect">Source LLM / Modèle</label>
              <select id="launchModelSelect">${modelOpts}</select>
            </div>
            <div class="field" style="margin:0;">
              <label for="launchRepoInput">Dépôt cible (optionnel)</label>
              <input type="text" id="launchRepoInput" placeholder="JZacharie/Togusa" />
            </div>
          </div>
          <div class="field" style="margin:0;">
            <label for="launchInstructionInput">Instruction</label>
            <textarea id="launchInstructionInput" rows="2" placeholder="Décrivez la tâche à exécuter avec ce harness..."></textarea>
          </div>
          <div class="meta-inline" style="justify-content:flex-end;">
            <button type="submit" class="btn btn-sm btn-primary">${icon('rocket', { size: 13 })} Lancer l'agent</button>
          </div>
        </form>
      </div>
    </div>
  `;
}

function fmtElapsed(secs) {
  const s = Math.max(0, Math.floor(Number(secs) || 0));
  if (s < 60) return `${s}s`;
  const m = Math.floor(s / 60);
  const rem = s % 60;
  if (m < 60) return `${m}m ${rem}s`;
  const h = Math.floor(m / 60);
  return `${h}h ${m % 60}m`;
}

function renderJobCard(job, isRunning) {
  const jobId = job.job_id || job.id || '';
  const agentName = job.agent_name || job.agent || 'amaraki-agent';
  const status = job.status || (isRunning ? 'running' : 'completed');
  const statusLabel = status === 'completed' ? 'Terminé' : status === 'failed' ? 'Échoué' : status;
  const statusCls = status === 'failed' ? 'lozenge-err' : status === 'completed' ? 'lozenge-ok' : 'lozenge-neutral';
  const issue = job.issue && typeof job.issue === 'object' ? job.issue : {};
  const repo = issue.repo || job.repo || '';
  const issueNum = issue.number ?? job.issue_number;
  const issueTitle = issue.title || job.issue_title || job.title || '';
  const issueUrl = issue.url || job.issue_url || '';
  const startedAt = job.started_at || job.created_at;
  const elapsed = job.elapsed_secs !== undefined ? fmtElapsed(job.elapsed_secs) : '';
  const model = job.model || '';
  const tu = job.token_usage && typeof job.token_usage === 'object' ? job.token_usage : {};

  const realTokens = Number(tu.total_tokens ?? job.tokens_used ?? job.total_tokens ?? 0);
  const plannedNum = parseTokenCount(job.planned_tokens);
  const pct = plannedNum > 0 ? Math.min(100, Math.round((realTokens / plannedNum) * 100)) : 0;
  const barCls = pct >= 90 ? 'err' : pct >= 70 ? 'warn' : 'ok';

  return `
  <div class="agent-card">
    <img class="agent-avatar" src="/api/agents/avatars/${encodeURIComponent(agentName)}" alt="${esc(agentName)}" loading="lazy" />
    <div style="min-width:0;">
      <div class="row-title-line">
        ${isRunning ? '<span class="pulse-dot"></span>' : ''}
        <strong>${esc(agentName)}</strong>
        <span class="lozenge ${isRunning ? 'lozenge-ok' : statusCls}">${esc(statusLabel)}</span>
        ${repo ? `<span class="repo-tag">${esc(repo)}</span>` : ''}
        ${issueNum ? `<span class="item-num">#${esc(issueNum)}</span>` : ''}
        ${model ? `<span class="lozenge lozenge-neutral">${esc(model)}</span>` : ''}
        <span class="muted small"><code>${esc(jobId)}</code></span>
      </div>
      ${
        issueTitle
          ? `<div style="margin:6px 0;font-weight:500;">${
              issueUrl
                ? `<a class="row-title" href="${esc(issueUrl)}" target="_blank" rel="noopener">${esc(issueTitle)} ↗</a>`
                : esc(issueTitle)
            }</div>`
          : issueUrl
            ? `<div style="margin:6px 0;"><a class="row-title" href="${esc(issueUrl)}" target="_blank" rel="noopener">${esc(issueUrl)} ↗</a></div>`
            : ''
      }
      ${job.current_step ? `<div class="muted small meta-inline" style="gap:5px;">${icon('zap', { size: 13 })} ${esc(job.current_step)}</div>` : ''}
      ${job.summary_note ? `<div class="muted small">${esc(job.summary_note)}</div>` : ''}
      <div class="row-meta" style="margin-top:6px;">
        ${elapsed ? `<span>${icon('clock', { size: 13 })} Durée : <strong>${esc(elapsed)}</strong></span>` : ''}
        ${startedAt ? `<span>${isRunning ? 'Démarré' : 'Lancé'} ${timeAgo(startedAt)}</span>` : ''}
        ${job.channel ? `<span>${icon('radio', { size: 13 })} ${esc(job.channel)}</span>` : ''}
        ${job.planned_time ? `<span>Estimé : ${esc(job.planned_time)}</span>` : ''}
        ${
          realTokens > 0 || plannedNum > 0
            ? `<span>${icon('coins', { size: 13 })} Tokens : <strong>${fmtTokens(realTokens)}</strong>${plannedNum > 0 ? ` / ${fmtTokens(plannedNum)} (${pct}%)` : ''}</span>`
            : ''
        }
      </div>
      ${
        plannedNum > 0
          ? `<div class="progress-track"><div class="progress-fill ${barCls}" style="width:${pct}%"></div></div>`
          : ''
      }
    </div>
    <div class="row-actions">
      <button type="button" class="btn btn-sm" data-agent-logs="${esc(jobId)}" data-agent-label="${esc(`${agentName} (${jobId})`)}">${icon('terminal', { size: 13 })} Logs</button>
      ${isRunning ? `<button type="button" class="btn btn-sm btn-danger" data-agent-stop="${esc(jobId)}">${icon('square', { size: 12 })} Stopper</button>` : ''}
    </div>
  </div>`;
}

function renderAgents() {
  const list = document.getElementById('agentsList');
  if (!list) return;

  const agyAccounts = Array.isArray(state.quotaOverview?.antigravity?.accounts)
    ? state.quotaOverview.antigravity.accounts
    : [];
  const reauthAccounts = agyAccounts.filter(
    (a) => a.needs_reauth || String(a.status || '').toUpperCase() === 'REAUTH_REQUIRED',
  );
  const reauthBannerHtml = reauthAccounts.length
    ? `<div class="card card-padded" style="margin-bottom:14px;border-color:var(--red);background:rgba(239,68,68,0.08);">
        <div class="meta-inline" style="margin-bottom:4px;">
          ${icon('alert-triangle', { size: 16 })}
          <strong style="color:var(--red);">Compte(s) Antigravity à ré-authentifier (${reauthAccounts.length})</strong>
        </div>
        <div class="small">
          Ré-authentification OAuth requise pour : <strong>${reauthAccounts.map((a) => esc(a.email || a.name || 'compte')).join(', ')}</strong>.
          Amaraki bascule automatiquement sur un autre compte sain en attendant.
        </div>
      </div>`
    : '';

  const runningIds = new Set(state.agents.map((j) => j.job_id || j.id || ''));
  const recentHistory = (state.recentAgents || []).filter((j) => !runningIds.has(j.job_id || j.id || ''));

  if (state.agentsError && !state.agents.length && !recentHistory.length) {
    list.innerHTML = `${reauthBannerHtml}<div class="card empty-state">${icon('alert-triangle', { size: 22 })}<span>${esc(state.agentsError)}</span></div>`;
    return;
  }

  const runningHtml = state.agents.length
    ? state.agents.map((job) => renderJobCard(job, true)).join('')
    : `
      <div class="card empty-state" style="margin-bottom:16px;">
        ${icon('bot', { size: 26 })}
        <div>Aucun agent Amaraki en cours d'exécution.</div>
        <div class="muted small">Lancez un agent ci-dessus ou depuis l'onglet <strong>Issues</strong> pour suivre son exécution en direct ici.</div>
      </div>`;

  const recentHtml = recentHistory.length
    ? `
      <div style="margin-top:20px;">
        <h3 style="margin:0 0 10px 0;font-size:14px;color:var(--text-muted);">Dernières exécutions (${recentHistory.length})</h3>
        ${recentHistory.map((job) => renderJobCard(job, false)).join('')}
      </div>`
    : '';

  list.innerHTML = reauthBannerHtml + runningHtml + recentHtml;
}
