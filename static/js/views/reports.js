import { api } from '../api.js';
import { showToast } from '../components/toast.js';
import { icon } from '../icons.js';
import { trackRumAction } from '../rum.js';
import { state } from '../state.js';
import { esc } from '../utils.js';

const root = () => document.getElementById('view-reports');

const PROMOTE_REPOS = [
  'Kusanagi',
  'Amaraki',
  'Pylos',
  'Mnemosyne',
  'Moshi',
  'Iris',
  'Togusa',
  'jo3',
];

export function initReportsView({ onGoToAgents }) {
  const repoOptions = PROMOTE_REPOS.map((r) => `<option value="${esc(r)}">${esc(r)}</option>`).join('');
  const isDesktop = window.matchMedia && window.matchMedia('(min-width: 769px)').matches;

  root().innerHTML = `
    <div class="toolbar">
      <div class="meta-inline">
        <h2 class="section-heading">${icon('file-bar-chart', { size: 18 })} Pilotage &amp; Rapports Journaliers</h2>
      </div>
      <div class="meta-inline">
        <button type="button" class="btn btn-sm" id="goAgentsFromReportsBtn">${icon('bot', { size: 14 })} Suivi Agents</button>
      </div>
    </div>

    <details class="actions-panel" id="reportsActionsPanel" ${isDesktop ? 'open' : ''}>
      <summary class="actions-panel-summary">
        <span class="meta-inline">
          ${icon('zap', { size: 16 })}
          <span>Actions d'orchestration Agents</span>
          <span class="badge">5</span>
        </span>
        ${icon('chevron-down', { size: 16, className: 'actions-chevron' })}
      </summary>

      <div class="actions-grid">
        <div class="action-card">
          <div class="action-card-head">
            <span class="action-icon">${icon('compass', { size: 16 })}</span>
            <div>
              <h3>Planification (PO)</h3>
              <p>Trie les issues JZacharie, estime temps &amp; tokens OpenObserve.</p>
            </div>
          </div>
          <button type="button" class="btn btn-sm btn-primary" id="actPlanBtn">${icon('play', { size: 13 })} Lancer Planification</button>
        </div>

        <div class="action-card">
          <div class="action-card-head">
            <span class="action-icon">${icon('file-text', { size: 16 })}</span>
            <div>
              <h3>Reporting Journalier</h3>
              <p>Génère et publie le rapport du jour (PRs, modules, sécurité).</p>
            </div>
          </div>
          <button type="button" class="btn btn-sm btn-primary" id="actReportBtn">${icon('sparkles', { size: 13 })} Générer Rapport</button>
        </div>

        <div class="action-card">
          <div class="action-card-head">
            <span class="action-icon action-icon-warn">${icon('newspaper', { size: 16 })}</span>
            <div>
              <h3>News &amp; Replanification</h3>
              <p>Lit les news, alertes CVE, OpenObserve et replanifie les issues.</p>
            </div>
          </div>
          <button type="button" class="btn btn-sm" id="actNewsBtn">${icon('refresh', { size: 13 })} Veille &amp; Replanifier</button>
        </div>

        <div class="action-card">
          <div class="action-card-head">
            <span class="action-icon action-icon-ok">${icon('shield-check', { size: 16 })}</span>
            <div>
              <h3>Valider les Tests (QA)</h3>
              <p>Vérifie tests unitaires, linters et workflows CI avant prod.</p>
            </div>
          </div>
          <div class="action-card-controls">
            <select id="qaRepoSelect" aria-label="Dépôt à tester">
              <option value="">Tous Section 9</option>
              ${repoOptions}
            </select>
            <button type="button" class="btn btn-sm btn-approve" id="actQaBtn">${icon('check', { size: 13 })} Valider</button>
          </div>
        </div>

        <div class="action-card">
          <div class="action-card-head">
            <span class="action-icon action-icon-danger">${icon('rocket', { size: 16 })}</span>
            <div>
              <h3>Bascule dev → prod</h3>
              <p>Promeut un service validé de <code>dev</code> vers <code>prod</code> (PR + GitOps).</p>
            </div>
          </div>
          <div class="action-card-controls">
            <select id="promoteRepoSelect" aria-label="Dépôt à promouvoir">
              ${repoOptions}
            </select>
            <button type="button" class="btn btn-sm btn-danger" id="actPromoteBtn">${icon('rocket', { size: 13 })} Prod</button>
          </div>
        </div>
      </div>
    </details>

    <div id="actionBanner" class="result-banner" style="margin-bottom:14px;">
      <div id="actionBannerText"></div>
      <button type="button" class="btn btn-sm btn-approve" id="actionBannerAgentsBtn">${icon('bot', { size: 14 })} Voir dans Agents</button>
    </div>

    <div class="report-controls-bar">
      <div class="meta-inline">
        <label for="reportDateSelect" class="small meta-inline" style="font-weight:650;">
          ${icon('calendar', { size: 14 })} Rapport :
        </label>
        <select id="reportDateSelect"><option value="">Dernier rapport</option></select>
        <span class="muted small" id="reportGeneratedMeta"></span>
      </div>
      <div class="meta-inline">
        <div class="pill-tabs" id="reportLangTabs" style="width:auto;">
          <button type="button" class="pill-tab ${state.reportLang === 'fr' ? 'active' : ''}" data-rlang="fr">FR</button>
          <button type="button" class="pill-tab ${state.reportLang === 'en' ? 'active' : ''}" data-rlang="en">EN</button>
        </div>
        <button type="button" class="btn btn-sm" id="reportRefreshBtn">${icon('refresh', { size: 13 })} Actualiser</button>
      </div>
    </div>

    <div id="reportsContent"></div>

    <section class="card card-padded" id="ldScoringSection" style="margin-top:16px;" aria-labelledby="ldScoringHeading">
      <div class="toolbar" style="margin-bottom:12px;">
        <div class="meta-inline">
          <h2 id="ldScoringHeading" class="section-heading">${icon('file-bar-chart', { size: 18 })} Scoring RH / L&amp;D des Missions</h2>
        </div>
        <div class="meta-inline" style="flex-wrap:wrap;gap:6px;">
          <input type="search" id="ldAgentFilter" placeholder="Filtrer par agent..." aria-label="Filtrer par agent" />
          <button type="button" class="btn btn-sm" id="ldRefreshBtn">${icon('refresh', { size: 13 })} Actualiser L&amp;D</button>
        </div>
      </div>
      <div id="ldScoringSummary" class="kv-grid" style="margin-bottom:12px;"></div>
      <div id="ldScoringBody"><div class="empty-state">Chargement du scoring RH / L&amp;D...</div></div>
    </section>
  `;

  document.getElementById('goAgentsFromReportsBtn').addEventListener('click', onGoToAgents);
  document.getElementById('actionBannerAgentsBtn').addEventListener('click', onGoToAgents);

  const runAgentAction = async (btn, label, fn) => {
    const origHtml = btn.innerHTML;
    btn.disabled = true;
    btn.textContent = 'Envoi...';
    trackRumAction('trigger_report_action', { label });
    try {
      const res = await fn();
      const jobId = res.job_id || '';
      const banner = document.getElementById('actionBanner');
      const textEl = document.getElementById('actionBannerText');
      if (banner && textEl) {
        textEl.innerHTML = `<strong>${esc(label)}</strong> lancé${jobId ? ` (job <code>${esc(jobId)}</code>)` : ''}.`;
        banner.classList.add('visible');
      }
      showToast(`${label} déclenché`, 'success');
    } catch (err) {
      showToast(err.message, 'error');
    } finally {
      btn.disabled = false;
      btn.innerHTML = origHtml;
    }
  };

  document.getElementById('actPlanBtn').addEventListener('click', (e) => {
    runAgentAction(e.currentTarget, 'Planification PO', () => api.triggerPlan());
  });
  document.getElementById('actReportBtn').addEventListener('click', (e) => {
    runAgentAction(e.currentTarget, 'Reporting journalier', () => api.triggerReport());
  });
  document.getElementById('actNewsBtn').addEventListener('click', (e) => {
    runAgentAction(e.currentTarget, 'Veille News & Replanification', () => api.triggerNewsReplan());
  });
  document.getElementById('actQaBtn').addEventListener('click', (e) => {
    const repo = document.getElementById('qaRepoSelect').value;
    runAgentAction(e.currentTarget, `Validation Tests${repo ? ` (${repo})` : ''}`, () =>
      api.validateTests(repo, 'dev'),
    );
  });
  document.getElementById('actPromoteBtn').addEventListener('click', (e) => {
    const repo = document.getElementById('promoteRepoSelect').value;
    if (!repo) return;
    if (!window.confirm(`Confirmer la bascule dev → prod pour ${repo} ?`)) return;
    runAgentAction(e.currentTarget, `Bascule dev → prod (${repo})`, () =>
      api.promoteDevToProd(repo, 'dev', 'prod'),
    );
  });

  document.getElementById('reportDateSelect').addEventListener('change', (evt) => {
    state.reportDate = evt.target.value;
    loadReports(state.reportDate);
  });

  document.getElementById('reportLangTabs').addEventListener('click', (evt) => {
    const btn = evt.target.closest('[data-rlang]');
    if (!btn) return;
    state.reportLang = btn.dataset.rlang;
    localStorage.setItem('report_lang', state.reportLang);
    document.querySelectorAll('#reportLangTabs .pill-tab').forEach((b) => {
      b.classList.toggle('active', b === btn);
    });
    renderReport();
  });

  document.getElementById('reportRefreshBtn').addEventListener('click', () => {
    loadReports(state.reportDate);
    loadLdScores();
  });

  document.getElementById('ldRefreshBtn')?.addEventListener('click', () => {
    loadLdScores();
  });

  document.getElementById('ldAgentFilter')?.addEventListener('input', () => {
    loadLdScores();
  });
}

export async function loadLdScores() {
  const bodyEl = document.getElementById('ldScoringBody');
  const summaryEl = document.getElementById('ldScoringSummary');
  if (!bodyEl || !summaryEl) return;

  const agent = document.getElementById('ldAgentFilter')?.value.trim() || '';
  bodyEl.innerHTML = '<div class="empty-state">Chargement des scores L&amp;D depuis OpenObserve...</div>';

  try {
    const data = await api.getLdScores({ agent });
    const s = data.summary || {};
    summaryEl.innerHTML = `
      <div class="kv-box"><span>Missions</span><strong>${esc(String(s.total_missions ?? 0))}</strong></div>
      <div class="kv-box"><span>Coût moyen / succès</span><strong>${Number(s.avg_cost_per_success_eur || 0).toFixed(4)} €</strong></div>
      <div class="kv-box"><span>Lead time moyen</span><strong>${Number(s.avg_lead_time_min || 0).toFixed(1)} min</strong></div>
      <div class="kv-box"><span>SIT 1st-pass</span><strong>${(Number(s.avg_sit_first_pass_rate || 0) * 100).toFixed(1)}%</strong></div>
      <div class="kv-box"><span>Taux de rework</span><strong>${(Number(s.avg_rework_rate || 0) * 100).toFixed(1)}%</strong></div>
    `;

    if (!data.telemetry_available) {
      bodyEl.innerHTML = `<div class="empty-state">${esc(data.error || 'Télémétrie OpenObserve indisponible.')}</div>`;
      return;
    }

    const scores = Array.isArray(data.scores) ? data.scores : [];
    if (!scores.length) {
      bodyEl.innerHTML = '<div class="empty-state">Aucune mission scorée sur la période sélectionnée.</div>';
      return;
    }

    const rowsHtml = scores
      .map(
        (row) => `
          <tr>
            <td><strong>${esc(row.agent)}</strong></td>
            <td><code>${esc(row.mission_id)}</code></td>
            <td>${Number(row.cost_per_success_eur || 0).toFixed(4)} €</td>
            <td>${Number(row.lead_time_min || 0).toFixed(1)} min</td>
            <td><span class="lozenge ${row.sit_first_pass_rate >= 0.7 ? 'lozenge-ok' : 'lozenge-err'}">${(Number(row.sit_first_pass_rate || 0) * 100).toFixed(1)}%</span></td>
            <td><span class="lozenge ${row.rework_rate <= 0.3 ? 'lozenge-ok' : 'lozenge-p1'}">${(Number(row.rework_rate || 0) * 100).toFixed(1)}%</span></td>
            <td class="small">${esc(row.recommended_skill_tuning || '—')}</td>
          </tr>
        `,
      )
      .join('');

    bodyEl.innerHTML = `
      <div style="overflow-x:auto;">
        <table class="data-table" style="width:100%;border-collapse:collapse;">
          <thead>
            <tr>
              <th>Agent</th>
              <th>Mission</th>
              <th>Coût / succès</th>
              <th>Lead time</th>
              <th>SIT 1st-pass</th>
              <th>Rework</th>
              <th>Skill tuning recommandé</th>
            </tr>
          </thead>
          <tbody>${rowsHtml}</tbody>
        </table>
      </div>
    `;
  } catch (err) {
    summaryEl.innerHTML = '';
    bodyEl.innerHTML = `<div class="empty-state">${esc(err.message || 'Erreur lors du chargement L&amp;D.')}</div>`;
  }
}

export async function loadReports(date = '') {
  loadLdScores();
  const el = document.getElementById('reportsContent');
  if (el && !state.reportData) {
    el.innerHTML = '<div class="card empty-state">Chargement du rapport journalier...</div>';
  }
  try {
    const data = await api.getDailyReport(date);
    state.reportData = data;
    updateDateSelect(data.dates || [], data.date || '');
    renderReport();
  } catch (err) {
    if (el) {
      el.innerHTML = `<div class="card empty-state">${icon('alert-triangle', { size: 22 })}<span>${esc(err.message)}</span></div>`;
    }
  }
}

function updateDateSelect(dates, activeDate) {
  const sel = document.getElementById('reportDateSelect');
  if (!sel) return;
  if (!dates.length) {
    sel.innerHTML = '<option value="">Aucun rapport</option>';
    return;
  }
  sel.innerHTML = dates.map((d) => `<option value="${esc(d)}">${esc(d)}</option>`).join('');
  if (activeDate) sel.value = activeDate;
}

function formatStatLabel(key, lang) {
  const labelsFr = {
    commits: 'Commits',
    prsMerged: 'PRs mergées',
    prs_merged: 'PRs mergées',
    prsOpen: 'PRs ouvertes',
    prs_open: 'PRs ouvertes',
    issuesClosed: 'Issues closes',
    issues_closed: 'Issues closes',
    issuesResolved: 'Issues résolues',
    issues_resolved: 'Issues résolues',
    criticalIssues: 'Issues critiques',
    critical_issues: 'Issues critiques',
    activeRepos: 'Dépôts actifs',
    active_repos: 'Dépôts actifs',
    ciFailures: 'Échecs CI',
    ci_failures: 'Échecs CI',
  };
  const labelsEn = {
    commits: 'Commits',
    prsMerged: 'PRs merged',
    prs_merged: 'PRs merged',
    prsOpen: 'PRs open',
    prs_open: 'PRs open',
    issuesClosed: 'Issues closed',
    issues_closed: 'Issues closed',
    issuesResolved: 'Issues resolved',
    issues_resolved: 'Issues resolved',
    criticalIssues: 'Critical issues',
    critical_issues: 'Critical issues',
    activeRepos: 'Active repos',
    active_repos: 'Active repos',
    ciFailures: 'CI failures',
    ci_failures: 'CI failures',
  };
  const dict = lang === 'en' ? labelsEn : labelsFr;
  return dict[key] || key;
}

function renderReportItems(items, emptyText, lang = 'fr') {
  if (!Array.isArray(items) || !items.length) {
    return `<div class="muted small">${esc(emptyText)}</div>`;
  }
  const labels =
    lang === 'en'
      ? { what: 'What', why: 'Why', gain: 'Gain' }
      : { what: 'Quoi', why: 'Pourquoi', gain: 'Gain' };

  return items
    .map((item) => {
      if (typeof item === 'string') {
        return `<div class="report-item">${esc(item)}</div>`;
      }
      const title = item.title || item.name || item.type || '';
      const repo = item.repo || '';
      const type = item.type && item.title ? item.type : '';
      const summary = item.summary || item.description || item.details || item.detail || item.changes || '';
      const what = item.what || '';
      const why = item.why || '';
      const gain = item.gain || '';
      const links = Array.isArray(item.links)
        ? item.links
            .filter((l) => l && l.url)
            .map(
              (l) =>
                `<a class="repo-tag" href="${esc(l.url)}" target="_blank" rel="noopener" style="text-decoration:none;">${esc(l.label || l.url)}</a>`,
            )
            .join(' ')
        : '';

      const qpgLines = [
        what ? `<div><strong>${labels.what} :</strong> ${esc(what)}</div>` : '',
        why ? `<div><strong>${labels.why} :</strong> ${esc(why)}</div>` : '',
        gain ? `<div><strong>${labels.gain} :</strong> ${esc(gain)}</div>` : '',
      ]
        .filter(Boolean)
        .join('');

      return `
        <div class="report-item">
          <div class="meta-inline" style="gap:6px;">
            ${repo ? `<span class="repo-tag">${esc(repo)}</span>` : ''}
            ${type ? `<span class="lozenge lozenge-neutral">${esc(type)}</span>` : ''}
            ${title ? `<span class="report-item-title">${esc(title)}</span>` : ''}
          </div>
          ${summary && summary !== title ? `<div class="report-item-desc">${esc(summary)}</div>` : ''}
          ${qpgLines ? `<div class="small" style="margin-top:6px;line-height:1.5;display:flex;flex-direction:column;gap:3px;">${qpgLines}</div>` : ''}
          ${links ? `<div class="meta-inline" style="margin-top:7px;gap:6px;">${links}</div>` : ''}
        </div>`;
    })
    .join('');
}

function renderReport() {
  const el = document.getElementById('reportsContent');
  const metaEl = document.getElementById('reportGeneratedMeta');
  if (!el) return;

  const data = state.reportData;
  const lang = state.reportLang === 'en' ? 'en' : 'fr';
  const i18n =
    lang === 'en'
      ? {
          emptyAll: 'No daily report published yet. Click "Générer Rapport" or POST /api/reports/daily.',
          generated: 'Generated',
          reposLabel: 'Impacted repositories:',
          s1: 'New Features (Functional Summary)',
          s2: 'Module Updates (Technical Summary)',
          s3: 'Security & Constraints Improvements',
          emptySection: 'No entries for this section.',
        }
      : {
          emptyAll:
            'Aucun rapport journalier publié pour le moment. Cliquez sur « Générer Rapport » ou envoyez un POST /api/reports/daily.',
          generated: 'Généré le',
          reposLabel: 'Dépôts impactés :',
          s1: 'Nouvelles Features (Fonctionnel)',
          s2: 'Évolutions de Modules (Technique)',
          s3: 'Sécurité & Contraintes',
          emptySection: 'Aucun élément pour cette section.',
        };

  if (!data || !data.report) {
    if (metaEl) metaEl.textContent = '';
    el.innerHTML = `<div class="card empty-state">${icon('file-text', { size: 22 })}<span>${esc(i18n.emptyAll)}</span></div>`;
    return;
  }

  const r = data.report;
  const block = r[lang] || r.fr || r.en || { features: [], modules: [], security: [] };
  if (metaEl) {
    metaEl.textContent = r.generated_at
      ? `${i18n.generated} ${new Date(r.generated_at).toLocaleString(lang === 'en' ? 'en-US' : 'fr-FR')}`
      : '';
  }

  const rawRepos = Array.isArray(r.repos) ? r.repos.filter(Boolean) : [];
  const derivedRepos = [...rawRepos];
  if (!derivedRepos.length) {
    const seen = new Set();
    for (const section of [block.features, block.modules, block.security]) {
      for (const item of Array.isArray(section) ? section : []) {
        if (item && typeof item === 'object' && item.repo) {
          const shortRepo = String(item.repo).split('/').pop().trim();
          if (shortRepo && !seen.has(shortRepo)) {
            seen.add(shortRepo);
            derivedRepos.push(shortRepo);
          }
        }
      }
    }
  }
  const reposHtml = derivedRepos
    .map((repo) => {
      const shortRepo = String(repo).split('/').pop().trim();
      const href = `https://github.com/${encodeURIComponent(state.settings.owner)}/${encodeURIComponent(shortRepo)}`;
      return `<a class="repo-tag" href="${esc(href)}" target="_blank" rel="noopener" style="text-decoration:none;">${esc(shortRepo)}</a>`;
    })
    .join(' ');

  const rawStats = r.stats && typeof r.stats === 'object' ? Object.entries(r.stats) : [];
  const statsHtml = rawStats
    .filter(([, v]) => typeof v === 'number' || typeof v === 'string')
    .map(([k, v]) => `<span class="lozenge lozenge-neutral">${esc(formatStatLabel(k, lang))} : <strong>${esc(v)}</strong></span>`)
    .join(' ');

  const execSummary = r.executive_summary || r.summary || (block && block.executive_summary) || '';
  const summaryTitle = lang === 'en' ? 'Executive Summary' : 'Résumé exécutif';

  el.innerHTML = `
    <div class="card card-padded" style="margin-bottom:14px;">
      <div class="meta-inline" style="justify-content:space-between;flex-wrap:wrap;gap:8px;">
        <div class="meta-inline" style="flex-wrap:wrap;gap:6px;">
          <span class="muted small" style="font-weight:650;">${esc(i18n.reposLabel)}</span>
          ${reposHtml || '<span class="muted small">—</span>'}
        </div>
        <div class="meta-inline" style="flex-wrap:wrap;gap:6px;">${statsHtml}</div>
      </div>
      ${
        execSummary
          ? `<div style="margin-top:12px;padding-top:12px;border-top:1px solid var(--border);">
               <div class="small meta-inline" style="font-weight:650;margin-bottom:6px;gap:6px;">${icon('compass', { size: 14 })} ${esc(summaryTitle)}</div>
               <div class="small" style="line-height:1.55;white-space:pre-line;max-width:72ch;">${esc(execSummary)}</div>
             </div>`
          : ''
      }
    </div>
    <div class="report-sections">
      <section class="report-section">
        <div class="report-section-header">
          <div class="report-section-title">${icon('sparkles', { size: 16 })} ${esc(i18n.s1)}</div>
          <span class="lozenge lozenge-ok">${(block.features || []).length}</span>
        </div>
        <div class="report-items">${renderReportItems(block.features, i18n.emptySection, lang)}</div>
      </section>
      <section class="report-section">
        <div class="report-section-header">
          <div class="report-section-title">${icon('layers', { size: 16 })} ${esc(i18n.s2)}</div>
          <span class="lozenge lozenge-p2">${(block.modules || []).length}</span>
        </div>
        <div class="report-items">${renderReportItems(block.modules, i18n.emptySection, lang)}</div>
      </section>
      <section class="report-section">
        <div class="report-section-header">
          <div class="report-section-title">${icon('shield', { size: 16 })} ${esc(i18n.s3)}</div>
          <span class="lozenge lozenge-p1">${(block.security || []).length}</span>
        </div>
        <div class="report-items">${renderReportItems(block.security, i18n.emptySection, lang)}</div>
      </section>
    </div>
  `;
}
