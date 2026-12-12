import { api } from '../api.js';
import { showToast } from '../components/toast.js';
import { state } from '../state.js';
import { esc } from '../utils.js';

const root = () => document.getElementById('view-reports');

const PROMOTE_REPOS = [
  'Kusanagi',
  'Amaraki',
  'Pylos',
  'Funagy',
  'Mnemosyne',
  'Moshi',
  'Iris',
  'jira-pr-validator',
  'jo3',
];

export function initReportsView({ onGoToAgents }) {
  const repoOptions = PROMOTE_REPOS.map((r) => `<option value="${esc(r)}">${esc(r)}</option>`).join('');

  root().innerHTML = `
    <div class="toolbar">
      <div class="meta-inline">
        <h2 style="margin:0;font-size:16px;">Pilotage Agents &amp; Rapports Journaliers</h2>
      </div>
      <div class="meta-inline">
        <button type="button" class="btn btn-sm" id="goAgentsFromReportsBtn">Suivi Agents ↗</button>
      </div>
    </div>

    <div class="actions-grid">
      <div class="action-card">
        <div>
          <h3>🧭 Planification (PO)</h3>
          <p>Trie les issues JZacharie, estime temps &amp; tokens OpenObserve.</p>
        </div>
        <button type="button" class="btn btn-sm btn-primary" id="actPlanBtn">Lancer Planification</button>
      </div>

      <div class="action-card">
        <div>
          <h3>📝 Reporting Journalier</h3>
          <p>Génère et publie le rapport du jour (PRs, modules, sécurité).</p>
        </div>
        <button type="button" class="btn btn-sm btn-primary" id="actReportBtn">Générer Rapport</button>
      </div>

      <div class="action-card">
        <div>
          <h3>📰 News &amp; Replanification</h3>
          <p>Lit les news, alertes CVE, OpenObserve et replanifie les issues.</p>
        </div>
        <button type="button" class="btn btn-sm" id="actNewsBtn">Veille &amp; Replanifier</button>
      </div>

      <div class="action-card">
        <div>
          <h3>✅ Valider les Tests (QA)</h3>
          <p>Vérifie tests unitaires, linters et workflows CI avant prod.</p>
        </div>
        <div class="meta-inline">
          <select id="qaRepoSelect" style="flex:1;min-width:110px;">
            <option value="">Tous Section 9</option>
            ${repoOptions}
          </select>
          <button type="button" class="btn btn-sm btn-approve" id="actQaBtn">Valider Tests</button>
        </div>
      </div>

      <div class="action-card">
        <div>
          <h3>🚀 Bascule dev → prod</h3>
          <p>Promeut un service validé de <code>dev</code> vers <code>prod</code> (PR + GitOps).</p>
        </div>
        <div class="meta-inline">
          <select id="promoteRepoSelect" style="flex:1;min-width:110px;">
            ${repoOptions}
          </select>
          <button type="button" class="btn btn-sm btn-danger" id="actPromoteBtn">Basculer Prod</button>
        </div>
      </div>
    </div>

    <div id="actionBanner" class="result-banner" style="margin-bottom:16px;">
      <div id="actionBannerText"></div>
      <button type="button" class="btn btn-sm btn-approve" id="actionBannerAgentsBtn">Voir dans Agents</button>
    </div>

    <div class="toolbar">
      <div class="meta-inline">
        <label for="reportDateSelect" class="small" style="font-weight:600;">Rapport du :</label>
        <select id="reportDateSelect"><option value="">Dernier rapport</option></select>
        <span class="muted small" id="reportGeneratedMeta"></span>
      </div>
      <div class="meta-inline">
        <div class="pill-tabs" id="reportLangTabs">
          <button type="button" class="pill-tab ${state.reportLang === 'fr' ? 'active' : ''}" data-rlang="fr">FR</button>
          <button type="button" class="pill-tab ${state.reportLang === 'en' ? 'active' : ''}" data-rlang="en">EN</button>
        </div>
        <button type="button" class="btn btn-sm" id="reportRefreshBtn">Actualiser</button>
      </div>
    </div>

    <div id="reportsContent"></div>
  `;

  document.getElementById('goAgentsFromReportsBtn').addEventListener('click', onGoToAgents);
  document.getElementById('actionBannerAgentsBtn').addEventListener('click', onGoToAgents);

  const runAgentAction = async (btn, label, fn) => {
    const orig = btn.textContent;
    btn.disabled = true;
    btn.textContent = 'Envoi...';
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
      btn.textContent = orig;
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
  });
}

export async function loadReports(date = '') {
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
    if (el) el.innerHTML = `<div class="card empty-state">⚠️ ${esc(err.message)}</div>`;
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

function renderReportItems(items, emptyText) {
  if (!Array.isArray(items) || !items.length) {
    return `<div class="muted small">${esc(emptyText)}</div>`;
  }
  return items
    .map((item) => {
      if (typeof item === 'string') {
        return `<div class="report-item">${esc(item)}</div>`;
      }
      const title = item.title || item.name || item.summary || '';
      const desc = item.description || item.details || item.detail || '';
      const repo = item.repo || '';
      return `
        <div class="report-item">
          ${repo ? `<span class="repo-tag">${esc(repo)}</span> ` : ''}
          ${title ? `<strong>${esc(title)}</strong>` : ''}
          ${desc ? `<div class="muted small" style="margin-top:3px;">${esc(desc)}</div>` : ''}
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
          s1: '1. New Features (Functional Summary)',
          s2: '2. Module Updates (Technical Summary)',
          s3: '3. Security & Constraints Improvements',
          emptySection: 'No entries for this section.',
        }
      : {
          emptyAll:
            'Aucun rapport journalier publié pour le moment. Cliquez sur « Générer Rapport » ou envoyez un POST /api/reports/daily.',
          generated: 'Généré le',
          reposLabel: 'Dépôts impactés :',
          s1: '1. Nouvelles Features (Résumé fonctionnel)',
          s2: '2. Évolutions de Modules (Résumé technique)',
          s3: '3. Améliorations Sécurité & Contraintes',
          emptySection: 'Aucun élément pour cette section.',
        };

  if (!data || !data.report) {
    if (metaEl) metaEl.textContent = '';
    el.innerHTML = `<div class="card empty-state">${esc(i18n.emptyAll)}</div>`;
    return;
  }

  const r = data.report;
  const block = r[lang] || r.fr || r.en || { features: [], modules: [], security: [] };
  if (metaEl) {
    metaEl.textContent = r.generated_at
      ? `${i18n.generated} ${new Date(r.generated_at).toLocaleString(lang === 'en' ? 'en-US' : 'fr-FR')}`
      : '';
  }

  const reposHtml = (r.repos || [])
    .map((repo) => {
      const href = `https://github.com/${encodeURIComponent(state.settings.owner)}/${encodeURIComponent(repo)}`;
      return `<a class="repo-tag" href="${esc(href)}" target="_blank" rel="noopener" style="text-decoration:none;">${esc(repo)}</a>`;
    })
    .join(' ');

  const statsHtml = Object.entries(r.stats || {})
    .map(([k, v]) => `<span class="lozenge lozenge-neutral">${esc(k)}: ${esc(v)}</span>`)
    .join(' ');

  el.innerHTML = `
    <div class="card card-padded" style="margin-bottom:12px;">
      <div class="meta-inline" style="justify-content:space-between;flex-wrap:wrap;">
        <div class="meta-inline">
          <span class="muted small" style="font-weight:600;">${esc(i18n.reposLabel)}</span>
          ${reposHtml || '<span class="muted small">—</span>'}
        </div>
        <div class="meta-inline">${statsHtml}</div>
      </div>
    </div>
    <div class="report-sections">
      <section class="report-section">
        <div class="report-section-header">
          <div class="report-section-title">✨ ${esc(i18n.s1)}</div>
          <span class="lozenge lozenge-ok">${(block.features || []).length}</span>
        </div>
        <div class="report-items">${renderReportItems(block.features, i18n.emptySection)}</div>
      </section>
      <section class="report-section">
        <div class="report-section-header">
          <div class="report-section-title">🧩 ${esc(i18n.s2)}</div>
          <span class="lozenge lozenge-p2">${(block.modules || []).length}</span>
        </div>
        <div class="report-items">${renderReportItems(block.modules, i18n.emptySection)}</div>
      </section>
      <section class="report-section">
        <div class="report-section-header">
          <div class="report-section-title">🛡️ ${esc(i18n.s3)}</div>
          <span class="lozenge lozenge-p1">${(block.security || []).length}</span>
        </div>
        <div class="report-items">${renderReportItems(block.security, i18n.emptySection)}</div>
      </section>
    </div>
  `;
}
