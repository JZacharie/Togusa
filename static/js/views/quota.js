import { api } from '../api.js';
import { showToast } from '../components/toast.js';
import { icon } from '../icons.js';
import { state } from '../state.js';
import { esc } from '../utils.js';

const root = () => document.getElementById('view-quota');

function fmtNum(n) {
  if (typeof n !== 'number' || !Number.isFinite(n)) return '0';
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}k`;
  return String(n);
}

function fmtReset(iso) {
  if (!iso) return '';
  const diffMs = new Date(iso).getTime() - Date.now();
  if (!Number.isFinite(diffMs)) return '';
  if (diffMs <= 0) return 'imminent';
  const totalMin = Math.floor(diffMs / 60000);
  const days = Math.floor(totalMin / 1440);
  const hours = Math.floor((totalMin % 1440) / 60);
  const mins = totalMin % 60;
  if (days > 0) return `dans ${days}j ${hours}h`;
  if (hours > 0) return `dans ${hours}h ${mins}m`;
  return `dans ${mins}m`;
}

function pctColorClass(remainingPct) {
  if (remainingPct <= 15) return 'err';
  if (remainingPct <= 45) return 'warn';
  return 'ok';
}

function pctStrokeColor(remainingPct) {
  if (remainingPct <= 15) return 'var(--red)';
  if (remainingPct <= 45) return 'var(--amber)';
  return 'var(--green)';
}

function renderDonut(remainingPct) {
  const pct = Math.max(0, Math.min(100, Number(remainingPct) || 0));
  const r = 22;
  const c = 2 * Math.PI * r;
  const offset = c * (1 - pct / 100);
  const stroke = pctStrokeColor(pct);
  return `
    <div class="quota-donut" title="${pct.toFixed(1)}% restant">
      <svg width="56" height="56" viewBox="0 0 56 56">
        <circle cx="28" cy="28" r="${r}" fill="none" stroke="var(--border)" stroke-width="5" />
        <circle cx="28" cy="28" r="${r}" fill="none" stroke="${stroke}" stroke-width="5"
          stroke-linecap="round" stroke-dasharray="${c.toFixed(2)}" stroke-dashoffset="${offset.toFixed(2)}"
          transform="rotate(-90 28 28)" />
      </svg>
      <span class="quota-donut-label">${Math.round(pct)}%</span>
    </div>
  `;
}

function getRemainingPercent(acc) {
  if (acc.needs_reauth || String(acc.status || '').toUpperCase() === 'REAUTH_REQUIRED') {
    return 0;
  }
  if (acc.google_quota && acc.google_quota.remaining_percent != null) {
    return Math.max(0, Math.min(100, Number(acc.google_quota.remaining_percent) || 0));
  }
  if (String(acc.status || '').toUpperCase() === 'UNKNOWN') {
    return 0;
  }
  return Math.max(0, Math.min(100, 100 - Number(acc.usage_percent || 0)));
}

function statusBadge(statusRaw) {
  const s = String(statusRaw || 'OK').toUpperCase();
  if (s === 'REAUTH_REQUIRED') {
    return '<span class="lozenge lozenge-err">🔐 À ré-authentifier</span>';
  }
  const cls =
    s === 'SATURATED' || s === 'EXHAUSTED' || s === 'ERROR'
      ? 'lozenge-err'
      : s === 'WARNING' || s === 'DEGRADED' || s === 'LOW'
        ? 'lozenge-warn'
        : s === 'UNKNOWN'
          ? 'lozenge-neutral'
          : 'lozenge-ok';
  return `<span class="lozenge ${cls}">${esc(s)}</span>`;
}

export function initQuotaView() {
  root().innerHTML = `
    <div class="toolbar">
      <div class="meta-inline">
        <h2 class="section-heading">${icon('gauge', { size: 18 })} Quotas LLM &amp; APIs</h2>
        <span class="muted small" id="quotaCheckedAt"></span>
      </div>
      <div class="meta-inline">
        <button type="button" class="btn btn-sm" id="quotaRefreshBtn">${icon('refresh', { size: 13 })} Actualiser</button>
      </div>
    </div>
    <div id="quotaContent"></div>
  `;

  document.getElementById('quotaRefreshBtn').addEventListener('click', () => loadQuota(true));

  root().addEventListener('submit', async (evt) => {
    const form = evt.target.closest('[data-secret-form]');
    if (!form) return;
    evt.preventDefault();
    const envVar = form.dataset.secretForm;
    const input = form.querySelector('input[type="password"]');
    const btn = form.querySelector('button[type="submit"]');
    const val = input?.value.trim() || '';
    if (!val) {
      showToast('Veuillez saisir une clé API non vide.', 'error');
      return;
    }
    if (btn) btn.disabled = true;
    try {
      await api.updateSecret(envVar, val);
      if (input) input.value = '';
      showToast(`Secret ${envVar} enregistré`, 'success');
      await loadQuota(false);
    } catch (err) {
      showToast(err.message, 'error');
    } finally {
      if (btn) btn.disabled = false;
    }
  });
}

export async function loadQuota(refresh = false) {
  const el = document.getElementById('quotaContent');
  if (el && !state.quotaOverview) {
    el.innerHTML = '<div class="card empty-state">Chargement des quotas LLM...</div>';
  }
  try {
    const data = await api.getQuotaOverview(refresh);
    state.quotaOverview = data;
    state.quota = data.antigravity || null;
    state.secrets = Array.isArray(data.secrets) ? data.secrets : [];
    renderQuota();
    if (refresh) showToast('Quotas actualisés', 'success');
  } catch (err) {
    if (el) el.innerHTML = `<div class="card empty-state">${icon('alert-triangle', { size: 22 })}<span>${esc(err.message)}</span></div>`;
  }
}

function renderKiroKliCard(kirokli) {
  if (!kirokli) return '';
  const rem = Math.max(0, Math.min(100, Number(kirokli.remaining_percent ?? 100)));
  const pct5 = Math.min(100, Number(kirokli.usage_percent_5h ?? 0));
  const pct24 = Math.min(100, Number(kirokli.usage_percent_24h ?? 0));

  return `
    <div style="margin-bottom:18px;">
      <div class="row-title-line" style="justify-content:space-between;margin-bottom:10px;">
        <h3 style="margin:0;font-size:14px;">Quota Tokens KiroKli</h3>
        <span class="muted small">Provider: <code>${esc(kirokli.provider_type || 'kirokli')}</code></span>
      </div>
      <div class="quota-grid">
        <div class="quota-card">
          <div class="quota-card-head">
            <div style="min-width:0;">
              <div class="row-title-line">
                <strong>${esc(kirokli.display_name || 'KiroKli Token Quota')}</strong>
              </div>
              <div class="meta-inline" style="margin-top:4px;">
                ${statusBadge(kirokli.status)}
                <span class="lozenge lozenge-neutral">kiro-cli</span>
              </div>
            </div>
            ${renderDonut(rem)}
          </div>
          <div class="quota-windows">
            <div>
              <div class="meta-inline" style="justify-content:space-between;">
                <span class="muted small">Fenêtre 5h (${kirokli.calls_5h ?? 0} appels)</span>
                <span class="small">${fmtNum(kirokli.used_tokens_5h ?? 0)} / ${fmtNum(kirokli.quota_5h_tokens ?? 0)}</span>
              </div>
              <div class="progress-track"><div class="progress-fill ${pctColorClass(100 - pct5)}" style="width:${pct5.toFixed(1)}%"></div></div>
            </div>
            <div>
              <div class="meta-inline" style="justify-content:space-between;">
                <span class="muted small">Fenêtre 24h (${kirokli.calls_24h ?? 0} appels)</span>
                <span class="small">${fmtNum(kirokli.used_tokens_24h ?? 0)} / ${fmtNum(kirokli.quota_24h_tokens ?? 0)}</span>
              </div>
              <div class="progress-track"><div class="progress-fill ${pctColorClass(100 - pct24)}" style="width:${pct24.toFixed(1)}%"></div></div>
            </div>
          </div>
        </div>
      </div>
    </div>
  `;
}

function renderFreeLlmsSection(freeLlms) {
  const list = Array.isArray(freeLlms) ? freeLlms : [];
  const cards = list.length
    ? list
        .map((m) => {
          const rem = Math.max(0, Math.min(100, Number(m.remaining_percent ?? 100)));
          const usage = Math.max(0, Math.min(100, Number(m.usage_percent ?? 0)));
          const cls = pctColorClass(rem);
          return `
            <div class="quota-card">
              <div class="quota-card-head">
                <div style="min-width:0;">
                  <div class="row-title-line">
                    <strong style="word-break:break-word;">${esc(m.display_name || m.model)}</strong>
                  </div>
                  <div class="meta-inline" style="margin-top:4px;">
                    ${statusBadge(m.status)}
                    <span class="lozenge lozenge-neutral">${esc(m.provider || 'puncode')}</span>
                    <span class="muted small"><code>${esc(m.id)}</code></span>
                  </div>
                </div>
                ${renderDonut(rem)}
              </div>
              <div class="quota-windows">
                <div>
                  <div class="meta-inline" style="justify-content:space-between;">
                    <span class="muted small">Tokens (24h)</span>
                    <span class="small">${fmtNum(m.used_tokens_24h ?? 0)} / ${fmtNum(m.limit_tokens_24h ?? 0)}</span>
                  </div>
                  <div class="progress-track"><div class="progress-fill ${cls}" style="width:${usage.toFixed(1)}%"></div></div>
                </div>
                <div>
                  <div class="meta-inline" style="justify-content:space-between;">
                    <span class="muted small">Requêtes (24h)</span>
                    <span class="small">${fmtNum(m.used_requests_24h ?? 0)} / ${fmtNum(m.limit_requests_24h ?? 0)}</span>
                  </div>
                </div>
              </div>
            </div>
          `;
        })
        .join('')
    : '<div class="card empty-state">Aucun modèle LLM gratuit configuré dans config/harnesses.yaml.</div>';

  return `
    <div style="margin-bottom:18px;">
      <div class="row-title-line" style="justify-content:space-between;margin-bottom:10px;">
        <h3 style="margin:0;font-size:14px;">Modèles LLM Gratuits (Puncode · ${list.length})</h3>
        <span class="muted small">Provider type: <code>free-llm</code></span>
      </div>
      <div class="quota-grid">${cards}</div>
    </div>
  `;
}

function renderSecretsSection(secrets) {
  const list = Array.isArray(secrets) ? secrets : [];
  if (!list.length) return '';

  const rows = list
    .map(
      (s) => `
      <div class="quota-card">
        <div class="row-title-line" style="justify-content:space-between;">
          <strong>${esc(s.display_name || s.env_var)}</strong>
          <span class="lozenge ${s.configured ? 'lozenge-ok' : 'lozenge-warn'}">${s.configured ? 'Configurée' : 'Non configurée'}</span>
        </div>
        <div class="meta-inline" style="margin-top:6px;">
          <span class="muted small">Env: <code>${esc(s.env_var)}</code></span>
          <span class="muted small">Vault: <code>${esc(s.vault_path)}</code></span>
          ${s.masked_preview ? `<span class="muted small">Aperçu: <code>${esc(s.masked_preview)}</code></span>` : ''}
        </div>
        ${s.description ? `<p class="muted small" style="margin:6px 0 10px;">${esc(s.description)}</p>` : ''}
        <form data-secret-form="${esc(s.env_var)}" class="meta-inline" style="gap:8px;width:100%;">
          <input type="password" autocomplete="new-password" placeholder="Nouvelle clé ${esc(s.env_var)}..." style="flex:1;min-width:160px;" />
          <button type="submit" class="btn btn-sm btn-primary">Enregistrer</button>
        </form>
      </div>
    `,
    )
    .join('');

  return `
    <div style="margin-bottom:18px;">
      <div class="row-title-line" style="justify-content:space-between;margin-bottom:10px;">
        <h3 style="margin:0;font-size:14px;">Clés API &amp; Secrets (DeepSIC / Mistral)</h3>
        <span class="muted small">Injectés au runtime · jamais exposés en clair</span>
      </div>
      <div class="quota-grid">${rows}</div>
    </div>
  `;
}

function renderAntigravitySection(q) {
  if (!q) return '';
  if (q.available === false && q.error) {
    return `
      <div style="margin-bottom:18px;">
        <h3 style="margin:0 0 10px;font-size:14px;">Google Antigravity</h3>
        <div class="card empty-state">${icon('alert-triangle', { size: 22 })}<span>Quota Antigravity indisponible : ${esc(q.error)}</span></div>
      </div>`;
  }

  const telemetryBannerHtml =
    q.telemetry_available === false && q.error
      ? `<div class="card card-padded meta-inline" style="margin-bottom:14px;border-color:var(--amber);">${icon('alert-triangle', { size: 16 })} <span>Télémétrie OpenObserve dégradée : ${esc(q.error)}</span></div>`
      : '';

  const accounts = Array.isArray(q.accounts) ? q.accounts : [];
  const reauthAccounts = accounts.filter(
    (a) => a.needs_reauth || String(a.status || '').toUpperCase() === 'REAUTH_REQUIRED',
  );
  const reauthBannerHtml = reauthAccounts.length
    ? `<div class="card card-padded" style="margin-bottom:14px;border-color:var(--red);background:rgba(239,68,68,0.08);">
        <div class="meta-inline" style="margin-bottom:4px;">
          ${icon('alert-triangle', { size: 16 })}
          <strong style="color:var(--red);">Ré-authentification OAuth Antigravity requise (${reauthAccounts.length})</strong>
        </div>
        <div class="small">
          Compte(s) à ré-authentifier : <strong>${reauthAccounts.map((a) => esc(a.email || a.name || 'compte')).join(', ')}</strong>.
          Amaraki bascule automatiquement sur les autres comptes actifs en attendant la ré-authentification.
        </div>
      </div>`
    : '';

  const limits = q.limits || {};
  const total429 = accounts.reduce((acc, a) => acc + Number(a.recent_429_errors || 0), 0);
  const okCount = accounts.filter(
    (a) =>
      !a.needs_reauth &&
      !['SATURATED', 'EXHAUSTED', 'ERROR', 'REAUTH_REQUIRED'].includes(String(a.status || '').toUpperCase()),
  ).length;
  const totalUsed5h = accounts.reduce((acc, a) => acc + Number(a.used_tokens_5h ?? a.window_5h?.used_tokens ?? 0), 0);
  const totalUsed24h = accounts.reduce((acc, a) => acc + Number(a.used_tokens_24h ?? a.window_24h?.used_tokens ?? 0), 0);
  const avgRemaining = accounts.length
    ? accounts.reduce((acc, a) => acc + getRemainingPercent(a), 0) / accounts.length
    : 0;

  const kpiHtml = `
    <div class="kpi-grid">
      <div class="kpi-card">
        <span class="kpi-label">Comptes Antigravity</span>
        <span class="kpi-value">${okCount} / ${accounts.length}</span>
      </div>
      <div class="kpi-card">
        <span class="kpi-label">Quota Google moyen</span>
        <span class="kpi-value" style="color:${pctStrokeColor(avgRemaining)}">${avgRemaining.toFixed(1)}%</span>
      </div>
      <div class="kpi-card">
        <span class="kpi-label">Conso 5h / Fenêtre</span>
        <span class="kpi-value">${fmtNum(totalUsed5h)} <span class="muted small">/ ${fmtNum(limits.quota_5h_tokens)}</span></span>
      </div>
      <div class="kpi-card">
        <span class="kpi-label">Conso 24h / Erreurs 429</span>
        <span class="kpi-value">${fmtNum(totalUsed24h)} <span class="muted small">(${total429} err.)</span></span>
      </div>
    </div>
  `;

  if (!accounts.length) {
    return `${telemetryBannerHtml}${kpiHtml}<div class="card empty-state" style="margin-bottom:18px;">Aucun compte Antigravity remonté par Amaraki.</div>`;
  }

  const fleetBarsHtml = `
    <div class="card card-padded" style="margin-bottom:14px;">
      <div class="row-title-line" style="justify-content:space-between;margin-bottom:10px;">
        <strong style="font-size:13px;">Vue graphique globale Antigravity (% quota restant)</strong>
        <span class="muted small">Vert &gt; 45% • Orange 15–45% • Rouge &lt; 15%</span>
      </div>
      <div class="fleet-bars">
        ${accounts
          .map((acc) => {
            const email = acc.email || acc.name || acc.account || 'compte';
            const shortEmail = email.split('@')[0];
            const pct = getRemainingPercent(acc);
            const cls = pctColorClass(pct);
            return `
              <div class="fleet-bar-row">
                <span class="fleet-bar-label" title="${esc(email)}">${esc(shortEmail)}</span>
                <div class="progress-track" style="margin:0;">
                  <div class="progress-fill ${cls}" style="width:${pct.toFixed(1)}%"></div>
                </div>
                <span class="fleet-bar-val">${pct.toFixed(0)}%</span>
              </div>`;
          })
          .join('')}
      </div>
    </div>
  `;

  const cardsHtml = accounts
    .map((acc) => {
      const email = acc.email || acc.name || acc.account || 'compte';
      const role = acc.role || '';
      const gq = acc.google_quota || {};
      const remPct = getRemainingPercent(acc);
      const groups = Array.isArray(gq.groups) ? gq.groups : [];
      const w5 = acc.window_5h || {};
      const w24 = acc.window_24h || {};
      const pct5 = Number(acc.usage_percent_5h ?? w5.usage_percent ?? 0);
      const pct24 = Number(acc.usage_percent_24h ?? w24.usage_percent ?? 0);

      const groupsHtml = groups
        .map((g) => {
          const gRem = Math.max(0, Math.min(100, Number(g.remaining_percent ?? 0)));
          const gCls = pctColorClass(gRem);
          const resetLabel = fmtReset(g.reset_time);
          return `
            <div class="quota-group-row">
              <div class="meta-inline" style="justify-content:space-between;">
                <span class="small" style="font-weight:600;">${esc(g.name)}</span>
                <span class="small"><strong>${gRem.toFixed(1)}%</strong>${resetLabel ? ` <span class="muted">(${esc(resetLabel)})</span>` : ''}</span>
              </div>
              <div class="progress-track"><div class="progress-fill ${gCls}" style="width:${gRem.toFixed(1)}%"></div></div>
            </div>`;
        })
        .join('');

      return `
      <div class="quota-card">
        <div class="quota-card-head">
          <div style="min-width:0;">
            <div class="row-title-line">
              <strong style="word-break:break-all;">${esc(email)}</strong>
            </div>
            <div class="meta-inline" style="margin-top:4px;">
              ${statusBadge(acc.status)}
              ${role ? `<span class="lozenge lozenge-neutral">${esc(role)}</span>` : ''}
              ${acc.google_quota ? `<span class="lozenge lozenge-ok" title="${esc(acc.google_quota.updated_at || '')}">Google</span>` : `<span class="lozenge lozenge-neutral">O2</span>`}
              ${acc.recent_429_errors ? `<span class="lozenge lozenge-err">429: ${acc.recent_429_errors}</span>` : ''}
            </div>
          </div>
          ${renderDonut(remPct)}
        </div>

        ${
          acc.needs_reauth || String(acc.status || '').toUpperCase() === 'REAUTH_REQUIRED'
            ? `<div class="small" style="margin:8px 0;padding:6px 8px;border-radius:6px;border:1px solid var(--red);color:var(--red);">
                🔐 Ré-authentification OAuth requise${acc.reauth_reason ? ` — ${esc(acc.reauth_reason)}` : ''}${acc.reauth_detected_at ? ` <span class="muted">(${esc(acc.reauth_detected_at)})</span>` : ''}
              </div>`
            : ''
        }

        ${groupsHtml ? `<div class="quota-groups">${groupsHtml}</div>` : ''}

        <div class="quota-windows">
          <div>
            <div class="meta-inline" style="justify-content:space-between;">
              <span class="muted small">Fenêtre 5h (${w5.calls ?? 0} appels)</span>
              <span class="small">${fmtNum(w5.used_tokens ?? acc.used_tokens_5h ?? 0)} / ${fmtNum(w5.quota_tokens ?? limits.quota_5h_tokens ?? 0)}</span>
            </div>
            <div class="progress-track"><div class="progress-fill ${pctColorClass(100 - pct5)}" style="width:${Math.min(100, pct5).toFixed(1)}%"></div></div>
          </div>
          <div>
            <div class="meta-inline" style="justify-content:space-between;">
              <span class="muted small">Fenêtre 24h (${w24.calls ?? 0} appels)</span>
              <span class="small">${fmtNum(w24.used_tokens ?? acc.used_tokens_24h ?? 0)} / ${fmtNum(w24.quota_tokens ?? limits.quota_24h_tokens ?? 0)}</span>
            </div>
            <div class="progress-track"><div class="progress-fill ${pctColorClass(100 - pct24)}" style="width:${Math.min(100, pct24).toFixed(1)}%"></div></div>
          </div>
        </div>
      </div>`;
    })
    .join('');

  return `<div style="margin-bottom:18px;">${reauthBannerHtml}${telemetryBannerHtml}${kpiHtml}${fleetBarsHtml}<div class="quota-grid">${cardsHtml}</div></div>`;
}

function renderQuota() {
  const el = document.getElementById('quotaContent');
  const overview = state.quotaOverview;
  if (!el || !overview) return;

  const ts = document.getElementById('quotaCheckedAt');
  const checkedAt = overview.checked_at || overview.antigravity?.checked_at;
  if (ts && checkedAt) {
    ts.textContent = `Vérifié ${new Date(checkedAt).toLocaleTimeString('fr-FR')}`;
  }

  el.innerHTML =
    renderFreeLlmsSection(overview.free_llms) +
    renderKiroKliCard(overview.kirokli) +
    renderSecretsSection(overview.secrets) +
    renderAntigravitySection(overview.antigravity);
}
