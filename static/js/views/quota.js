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
        <h2 class="section-heading">${icon('gauge', { size: 18 })} Quota Google Antigravity</h2>
        <span class="muted small" id="quotaCheckedAt"></span>
      </div>
      <div class="meta-inline">
        <button type="button" class="btn btn-sm" id="quotaRefreshBtn">${icon('refresh', { size: 13 })} Actualiser</button>
      </div>
    </div>
    <div id="quotaContent"></div>
  `;

  document.getElementById('quotaRefreshBtn').addEventListener('click', () => loadQuota(true));
}

export async function loadQuota(refresh = false) {
  const el = document.getElementById('quotaContent');
  if (el && !state.quota) {
    el.innerHTML = '<div class="card empty-state">Chargement des quotas Antigravity...</div>';
  }
  try {
    const data = await api.getQuota(refresh);
    state.quota = data;
    renderQuota();
    if (refresh) showToast('Quotas actualisés', 'success');
  } catch (err) {
    if (el) el.innerHTML = `<div class="card empty-state">${icon('alert-triangle', { size: 22 })}<span>${esc(err.message)}</span></div>`;
  }
}

function renderQuota() {
  const el = document.getElementById('quotaContent');
  const q = state.quota;
  if (!el || !q) return;

  const ts = document.getElementById('quotaCheckedAt');
  if (ts && q.checked_at) {
    ts.textContent = `Vérifié ${new Date(q.checked_at).toLocaleTimeString('fr-FR')}`;
  }

  if (q.available === false && q.error) {
    el.innerHTML = `<div class="card empty-state">${icon('alert-triangle', { size: 22 })}<span>Quota indisponible : ${esc(q.error)}</span></div>`;
    return;
  }

  const telemetryBannerHtml =
    q.telemetry_available === false && q.error
      ? `<div class="card card-padded meta-inline" style="margin-bottom:14px;border-color:var(--amber);">${icon('alert-triangle', { size: 16 })} <span>Télémétrie OpenObserve dégradée : ${esc(q.error)}</span></div>`
      : '';

  const accounts = Array.isArray(q.accounts) ? q.accounts : [];
  const limits = q.limits || {};
  const total429 = accounts.reduce((acc, a) => acc + Number(a.recent_429_errors || 0), 0);
  const okCount = accounts.filter(
    (a) => !['SATURATED', 'EXHAUSTED', 'ERROR'].includes(String(a.status || '').toUpperCase()),
  ).length;
  const totalUsed5h = accounts.reduce((acc, a) => acc + Number(a.used_tokens_5h ?? a.window_5h?.used_tokens ?? 0), 0);
  const totalUsed24h = accounts.reduce((acc, a) => acc + Number(a.used_tokens_24h ?? a.window_24h?.used_tokens ?? 0), 0);
  const avgRemaining = accounts.length
    ? accounts.reduce((acc, a) => acc + getRemainingPercent(a), 0) / accounts.length
    : 0;

  const kpiHtml = `
    <div class="kpi-grid">
      <div class="kpi-card">
        <span class="kpi-label">Comptes disponibles</span>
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
    el.innerHTML = `${kpiHtml}<div class="card empty-state">Aucun compte Antigravity remonté par Amaraki.</div>`;
    return;
  }

  // Fleet overview bar chart
  const fleetBarsHtml = `
    <div class="card card-padded" style="margin-bottom:14px;">
      <div class="row-title-line" style="justify-content:space-between;margin-bottom:10px;">
        <strong style="font-size:13px;">Vue graphique globale par compte (% quota restant)</strong>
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

  el.innerHTML = `${telemetryBannerHtml}${kpiHtml}${fleetBarsHtml}<div class="quota-grid">${cardsHtml}</div>`;
}
