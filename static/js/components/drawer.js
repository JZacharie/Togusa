import { api } from '../api.js';
import { icon } from '../icons.js';
import { state } from '../state.js';
import { esc, renderLabelPill, timeAgo } from '../utils.js';

const backdrop = () => document.getElementById('drawerBackdrop');
const metaTop = () => document.getElementById('drawerMetaTop');
const titleEl = () => document.getElementById('drawerTitle');
const bodyEl = () => document.getElementById('drawerBody');
const footerEl = () => document.getElementById('drawerFooter');
let logsRefreshTimer = null;
let onDrawerCloseHook = null;

function stopLogsRefresh() {
  if (logsRefreshTimer) {
    clearInterval(logsRefreshTimer);
    logsRefreshTimer = null;
  }
}

export function initDrawer({ onClose } = {}) {
  onDrawerCloseHook = onClose || null;
  const requestClose = () => {
    if (onDrawerCloseHook) onDrawerCloseHook();
    else closeDrawer();
  };
  document.getElementById('drawerCloseBtn').addEventListener('click', requestClose);
  backdrop().addEventListener('click', (evt) => {
    if (evt.target === backdrop()) requestClose();
  });
}

export function isDrawerOpen() {
  return backdrop().classList.contains('open');
}

export function closeDrawer() {
  stopLogsRefresh();
  backdrop().classList.remove('open');
  backdrop().setAttribute('aria-hidden', 'true');
}

function openShell(repo, number, loadingLabel) {
  stopLogsRefresh();
  backdrop().classList.add('open');
  backdrop().setAttribute('aria-hidden', 'false');
  metaTop().innerHTML = `<span class="repo-tag">${esc(repo)}</span><span class="item-num">#${number}</span>`;
  titleEl().textContent = loadingLabel;
  bodyEl().innerHTML = '<div class="empty-state">Chargement depuis GitHub...</div>';
  footerEl().innerHTML = '';
}

export async function openPrDrawer(owner, repo, number, { onAction }) {
  openShell(repo, number, 'Chargement de la Pull Request...');
  try {
    const d = await api.getPr(owner, repo, number);
    titleEl().textContent = d.title;

    const checksHtml = d.checks.length
      ? d.checks
          .map((c) => {
            const cls =
              c.conclusion === 'success'
                ? 'lozenge-ok'
                : c.conclusion === 'failure'
                  ? 'lozenge-err'
                  : 'lozenge-neutral';
            return `<div class="sub-list-row"><span>${esc(c.name)}</span><span class="lozenge ${cls}">${esc(c.conclusion || c.status)}</span></div>`;
          })
          .join('')
      : '<div class="muted small" style="padding:10px;">Aucun check CI</div>';

    const filesHtml = d.files.length
      ? d.files
          .map(
            (f) =>
              `<div class="sub-list-row"><span>${esc(f.filename)}</span><span>+${f.additions} / -${f.deletions}</span></div>`,
          )
          .join('')
      : '<div class="muted small" style="padding:10px;">Aucun fichier</div>';

    bodyEl().innerHTML = `
      <div class="detail-section kv-grid">
        <div class="kv-box"><span>Branche</span><strong>${esc(d.headRef || '—')} → ${esc(d.baseRef || '—')}</strong></div>
        <div class="kv-box"><span>Diff</span><strong>+${d.additions} / -${d.deletions} (${d.changedFiles} fich.)</strong></div>
        <div class="kv-box"><span>Merge</span><strong>${esc(d.mergeableState || 'inconnu')}</strong></div>
      </div>
      <div class="detail-section">
        <h3>Checks CI / SIT</h3>
        <div class="sub-list">${checksHtml}</div>
      </div>
      <div class="detail-section" id="uatGateSection">
        <h3>${icon('shield-check', { size: 15 })} Gate UAT Pré-Prod</h3>
        <div id="uatGateStatus" class="muted small" style="margin-bottom:8px;">Vérification du statut UAT...</div>
        <form id="uatApproveForm" style="display:grid;gap:8px;">
          <input type="text" id="uatApprovedBy" placeholder="Votre identifiant humain (ex: joseph)" required aria-label="Approving human user" />
          <textarea id="uatUxNotes" rows="2" placeholder="Notes UX / recette fonctionnelle Pré-Prod..." aria-label="UX notes"></textarea>
          <div class="meta-inline">
            <button type="submit" id="uatApproveSubmitBtn" class="btn btn-sm btn-approve">${icon('check', { size: 13 })} Signer UAT Pré-Prod</button>
            <span id="uatApproveFeedback" class="small"></span>
          </div>
        </form>
      </div>
      <div class="detail-section">
        <h3>Description</h3>
        <div class="pre-box">${esc(d.body || '(Aucune description)')}</div>
      </div>
      <div class="detail-section">
        <h3>Fichiers modifiés (${d.files.length})</h3>
        <div class="sub-list">${filesHtml}</div>
      </div>
    `;

    footerEl().innerHTML = `
      <div class="meta-inline">
        <a class="btn" href="${esc(d.url)}" target="_blank" rel="noopener">${icon('external-link', { size: 14 })} GitHub</a>
        <button type="button" class="btn btn-danger" data-drawer-pr-action="close">${icon('x', { size: 14 })} Fermer</button>
      </div>
      <div class="meta-inline">
        <button type="button" class="btn" data-drawer-pr-action="launch">${icon('bot', { size: 14 })} Corriger</button>
        <button type="button" class="btn btn-approve" data-drawer-pr-action="approve">${icon('check', { size: 14 })} Approuver</button>
        <button type="button" class="btn btn-primary" data-drawer-pr-action="merge">${icon('git-merge', { size: 14 })} Valider &amp; Merger</button>
      </div>
    `;

    footerEl()
      .querySelectorAll('[data-drawer-pr-action]')
      .forEach((btn) => {
        btn.addEventListener('click', () =>
          onAction(owner, repo, number, btn.dataset.drawerPrAction, btn),
        );
      });

    const uatStatusEl = document.getElementById('uatGateStatus');
    const uatForm = document.getElementById('uatApproveForm');
    const uatFeedback = document.getElementById('uatApproveFeedback');
    const renderUatBadge = (approval) => {
      if (!uatStatusEl) return;
      if (approval) {
        uatStatusEl.innerHTML = `<span class="lozenge lozenge-ok">UAT validé</span> par <strong>${esc(approval.approved_by)}</strong> — ${esc(approval.ux_notes || 'Sans note')} (${timeAgo(approval.timestamp)})`;
      } else {
        uatStatusEl.innerHTML = '<span class="lozenge lozenge-neutral">En attente de signature humaine</span>';
      }
    };
    api.getPrUatStatus(owner, repo, number)
      .then((res) => renderUatBadge(res.approval))
      .catch(() => {
        if (uatStatusEl) uatStatusEl.textContent = 'Statut UAT indisponible.';
      });
    uatForm?.addEventListener('submit', async (evt) => {
      evt.preventDefault();
      const approvedBy = document.getElementById('uatApprovedBy')?.value.trim() || '';
      const uxNotes = document.getElementById('uatUxNotes')?.value.trim() || '';
      const submitBtn = document.getElementById('uatApproveSubmitBtn');
      if (!approvedBy) return;
      if (submitBtn) submitBtn.disabled = true;
      if (uatFeedback) uatFeedback.textContent = 'Validation...';
      try {
        const res = await api.approvePrUat(owner, repo, number, {
          approved_by: approvedBy,
          ux_notes: uxNotes,
        });
        renderUatBadge(res.approval);
        if (uatFeedback) {
          uatFeedback.className = 'small';
          uatFeedback.textContent = 'Signature UAT enregistrée.';
        }
      } catch (err) {
        if (uatFeedback) {
          uatFeedback.className = 'small';
          uatFeedback.style.color = 'var(--danger, #dc2626)';
          uatFeedback.textContent = err.message || 'Gate UAT bloqué.';
        }
      } finally {
        if (submitBtn) submitBtn.disabled = false;
      }
    });
  } catch (err) {
    bodyEl().innerHTML = `<div class="empty-state">${esc(err.message)}</div>`;
  }
}

export async function openIssueDrawer(owner, repo, number, { onLaunch, onToggleTag }) {
  openShell(repo, number, "Chargement de l'issue...");
  try {
    const d = await api.getIssue(owner, repo, number);
    titleEl().textContent = d.title;

    const planHtml = d.planEstimate
      ? `
      <div class="detail-section kv-grid">
        <div class="kv-box"><span>Temps estimé</span><strong>${esc(d.planEstimate.time || '—')}</strong></div>
        <div class="kv-box"><span>Tokens requis</span><strong>${esc(d.planEstimate.tokens || '—')}</strong></div>
        <div class="kv-box"><span>Quota dispo</span><strong>${esc(d.planEstimate.available || '—')}</strong></div>
        <div class="kv-box"><span>Capacité</span><strong>${esc(d.planEstimate.capacity || '—')}</strong></div>
      </div>`
      : '';

    const stripHtmlComments = (text) => String(text || '').replace(/<!--[\s\S]*?-->/g, '').trim();

    const commentsHtml = d.comments.length
      ? d.comments
          .map(
            (c) => `
          <div style="border-bottom:1px solid var(--border);padding:8px 0;">
            <div class="muted small" style="margin-bottom:4px;"><strong>${esc(c.user)}</strong> • ${timeAgo(c.createdAt)}</div>
            <div class="pre-box" style="max-height:150px;">${esc(stripHtmlComments(c.body))}</div>
          </div>`,
          )
          .join('')
      : '<div class="muted small">Aucun commentaire</div>';

    bodyEl().innerHTML = `
      ${planHtml}
      <div class="detail-section">
        <h3>Labels</h3>
        <div class="meta-inline">
          ${d.labels.map((l) => renderLabelPill('issues', l, state.issueTags)).join('') || '<span class="muted small">Aucun</span>'}
        </div>
      </div>
      <div class="detail-section">
        <h3>Description</h3>
        <div class="pre-box">${esc(stripHtmlComments(d.body) || '(Aucune description)')}</div>
      </div>
      <div class="detail-section">
        <h3>Commentaires (${d.comments.length})</h3>
        <div>${commentsHtml}</div>
      </div>
    `;

    bodyEl()
      .querySelectorAll('[data-tag-name]')
      .forEach((pill) => {
        pill.addEventListener('click', (evt) => {
          evt.stopPropagation();
          onToggleTag(pill.dataset.tagName);
        });
      });

    footerEl().innerHTML = `
      <a class="btn" href="${esc(d.url)}" target="_blank" rel="noopener">${icon('external-link', { size: 14 })} GitHub</a>
      <button type="button" class="btn btn-approve" id="drawerLaunchStrataBtn" title="Lancer sur OpenCode + Strata (glimmer-gsq-rco-iq3_s)">${icon('zap', { size: 14 })} Lancer Strata (OpenCode)</button>
      <button type="button" class="btn btn-primary" id="drawerLaunchBtn">${icon('rocket', { size: 14 })} Lancer sur Amaraki (${esc(state.settings.agent)})</button>
    `;

    document.getElementById('drawerLaunchStrataBtn').addEventListener('click', (evt) => {
      onLaunch(owner, repo, number, evt.currentTarget, 'agent-ishikawa-strata');
    });
    document.getElementById('drawerLaunchBtn').addEventListener('click', (evt) => {
      onLaunch(owner, repo, number, evt.currentTarget);
    });
  } catch (err) {
    bodyEl().innerHTML = `<div class="empty-state">${esc(err.message)}</div>`;
  }
}

export async function openAgentLogsDrawer(jobId, label) {
  stopLogsRefresh();
  backdrop().classList.add('open');
  backdrop().setAttribute('aria-hidden', 'false');
  metaTop().innerHTML = `<span class="repo-tag">AMARAKI</span><span class="item-num">${esc(jobId)}</span>`;
  titleEl().textContent = `Logs — ${label}`;
  bodyEl().innerHTML = '<pre class="log-terminal" id="agentLogsPre">Chargement des logs...</pre>';
  footerEl().innerHTML = `
    <div class="meta-inline">
      <span class="muted small" id="agentLogsMeta">Auto-refresh 3s</span>
      <label class="muted small" style="display:inline-flex;align-items:center;gap:4px;cursor:pointer;">
        <input type="checkbox" id="agentLogsReasoningOnly" /> Raisonnement &amp; Outils
      </label>
    </div>
    <div class="meta-inline">
      <button type="button" class="btn btn-sm" id="agentLogsRefreshBtn">Rafraîchir</button>
      <button type="button" class="btn btn-sm btn-primary" id="agentLogsCloseBtn">Fermer</button>
    </div>
  `;

  let lastRawLines = [];
  const renderLogLines = () => {
    const pre = document.getElementById('agentLogsPre');
    if (!pre) return;
    const onlyReasoning = document.getElementById('agentLogsReasoningOnly')?.checked;
    const filtered = onlyReasoning
      ? lastRawLines.filter((l) => /\[(AGY_THINK|AGY_MSG|AGY_TOOL|AGY_RESULT|AGY_ERR|AGY_STEP)\]/.test(l))
      : lastRawLines;
    const text = filtered.join('\n');
    const atBottom = pre.scrollHeight - pre.scrollTop - pre.clientHeight < 40;
    pre.textContent = text || (onlyReasoning ? '(Aucune trace [AGY_*] trouvée — décochez pour voir les logs bruts)' : '(Aucun log disponible)');
    if (atBottom) pre.scrollTop = pre.scrollHeight;
  };

  const fetchLogs = async () => {
    try {
      const data = await api.agentLogs(jobId, 400);
      lastRawLines = Array.isArray(data.lines)
        ? data.lines
        : String(data.logs || '').split('\n').filter(Boolean);
      renderLogLines();
      const meta = document.getElementById('agentLogsMeta');
      if (meta) meta.textContent = `Mis à jour ${new Date().toLocaleTimeString('fr-FR')} • Auto-refresh 3s`;
    } catch (err) {
      const pre = document.getElementById('agentLogsPre');
      if (pre) pre.textContent = `Erreur : ${err.message}`;
    }
  };

  document.getElementById('agentLogsReasoningOnly').addEventListener('change', renderLogLines);
  document.getElementById('agentLogsRefreshBtn').addEventListener('click', fetchLogs);
  document.getElementById('agentLogsCloseBtn').addEventListener('click', closeDrawer);
  await fetchLogs();
  logsRefreshTimer = setInterval(fetchLogs, 3000);
}
