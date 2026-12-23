import { api } from '../api.js';
import { icon } from '../icons.js';
import { esc, timeAgo } from '../utils.js';
import { closeModal, openModal } from './modals.js';
import { showToast } from './toast.js';

let catalogItems = [];
let categories = [];
let selectedId = '';
let activeCategory = 'all';
let defaultTargetRepo = '';
let recentPrs = [];

function statusBadge(status) {
  const norm = String(status || 'open').toLowerCase();
  if (norm === 'merged') return '<span class="lozenge lozenge-ok">merged</span>';
  if (norm === 'closed') return '<span class="lozenge lozenge-danger">closed</span>';
  return '<span class="lozenge lozenge-info">open</span>';
}

function renderCategories() {
  const el = document.getElementById('homojiCategories');
  if (!el) return;
  const all = ['all', ...categories];
  el.innerHTML = all
    .map(
      (cat) => `
      <button type="button" class="pill-tab ${activeCategory === cat ? 'active' : ''}" data-homoji-cat="${esc(cat)}">
        ${esc(cat === 'all' ? 'Tous' : cat)}
      </button>`,
    )
    .join('');
}

function renderCatalog() {
  const grid = document.getElementById('homojiGrid');
  if (!grid) return;

  if (!catalogItems.length) {
    grid.innerHTML = '<div class="empty-state" style="padding:20px;">Aucun homoji ne correspond à la recherche.</div>';
    return;
  }

  if (!selectedId || !catalogItems.some((i) => i.id === selectedId)) {
    selectedId = catalogItems[0].id;
  }

  grid.innerHTML = catalogItems
    .map(
      (item) => `
      <button
        type="button"
        class="homoji-card ${item.id === selectedId ? 'selected' : ''}"
        data-homoji-id="${esc(item.id)}"
        aria-pressed="${item.id === selectedId ? 'true' : 'false'}"
      >
        <span class="homoji-glyph" aria-hidden="true">${esc(item.glyph)}</span>
        <span class="homoji-info">
          <strong class="homoji-name">${esc(item.name)}</strong>
          <code class="homoji-code">${esc(item.shortcode)}</code>
          <span class="homoji-desc">${esc(item.description)}</span>
        </span>
      </button>`,
    )
    .join('');
}

function renderRecentPrs() {
  const el = document.getElementById('homojiRecentList');
  if (!el) return;
  if (!recentPrs.length) {
    el.innerHTML = '<div class="muted small">Aucune PR homoji créée dans cette session.</div>';
    return;
  }

  el.innerHTML = recentPrs
    .slice(0, 5)
    .map(
      (pr) => `
      <div class="homoji-pr-row">
        <div class="homoji-pr-main">
          <span aria-hidden="true">${esc(pr.homoji_glyph || '✨')}</span>
          <a href="${esc(pr.pr_url)}" target="_blank" rel="noopener noreferrer" class="homoji-pr-link">
            ${esc(pr.owner)}/${esc(pr.repo)}#${esc(String(pr.pr_number))}
          </a>
          <span class="muted small">${esc(pr.homoji_name || pr.homoji_id)}</span>
          ${statusBadge(pr.status)}
        </div>
        <div class="homoji-pr-actions">
          <span class="muted small">${timeAgo(pr.updated_at || pr.created_at)}</span>
          <button
            type="button"
            class="btn btn-sm"
            data-refresh-pr="${esc(`${pr.owner}/${pr.repo}/${pr.pr_number}`)}"
            aria-label="Actualiser le statut de la PR #${esc(String(pr.pr_number))}"
          >
            ${icon('refresh', { size: 12 })}
          </button>
        </div>
      </div>`,
    )
    .join('');
}

function showResult({ prUrl, prNumber, owner, repo, status, reviewerWarning }) {
  const box = document.getElementById('homojiResult');
  const text = document.getElementById('homojiResultText');
  if (!box || !text) return;
  const warningHtml = reviewerWarning
    ? `<div class="muted small" style="margin-top:4px;">⚠️ ${esc(reviewerWarning)}</div>`
    : '';
  text.innerHTML = `
    <div>
      <strong>PR créée :</strong>
      <a href="${esc(prUrl)}" target="_blank" rel="noopener noreferrer">${esc(owner)}/${esc(repo)}#${esc(String(prNumber))}</a>
      ${statusBadge(status)}
    </div>
    ${warningHtml}
  `;
  box.classList.add('visible');
}

function showError(message) {
  const box = document.getElementById('homojiError');
  if (!box) return;
  if (!message) {
    box.textContent = '';
    box.style.display = 'none';
    return;
  }
  box.textContent = message;
  box.style.display = 'block';
}

async function loadCatalog() {
  const grid = document.getElementById('homojiGrid');
  const q = document.getElementById('homojiSearch')?.value.trim() || '';
  if (grid) grid.innerHTML = '<div class="empty-state" style="padding:20px;">Chargement du catalogue...</div>';
  showError('');

  try {
    const data = await api.getHomojiCatalog({ q, category: activeCategory });
    catalogItems = Array.isArray(data.items) ? data.items : [];
    if (Array.isArray(data.categories)) categories = data.categories;
    defaultTargetRepo = data.default_target_repo || '';
    const repoInput = document.getElementById('homojiTargetRepo');
    if (repoInput && !repoInput.value.trim() && defaultTargetRepo) {
      repoInput.value = defaultTargetRepo;
    }
    renderCategories();
    renderCatalog();
  } catch (err) {
    if (grid) grid.innerHTML = '<div class="empty-state" style="padding:20px;">Impossible de charger le catalogue.</div>';
    showError(err.message || 'Erreur lors du chargement du catalogue homoji.');
  }
}

async function loadRecentPrs(refresh = false) {
  try {
    const data = await api.listHomojiPrs(refresh);
    recentPrs = Array.isArray(data.prs) ? data.prs : [];
    renderRecentPrs();
  } catch (err) {
    showError(err.message || 'Erreur lors de la récupération des PRs homoji.');
  }
}

async function submitHomojiPr() {
  showError('');
  const resultBox = document.getElementById('homojiResult');
  if (resultBox) resultBox.classList.remove('visible');

  if (!selectedId) {
    showError('Sélectionnez un homoji dans le catalogue.');
    return;
  }

  const targetRepo = document.getElementById('homojiTargetRepo')?.value.trim() || '';
  const description = document.getElementById('homojiDescription')?.value.trim() || '';
  const rawReviewers = document.getElementById('homojiReviewers')?.value || '';
  const reviewers = rawReviewers
    .split(',')
    .map((r) => r.trim())
    .filter(Boolean);

  const btn = document.getElementById('submitHomojiPrBtn');
  if (btn) {
    btn.disabled = true;
    btn.textContent = 'Création de la PR...';
  }

  try {
    const created = await api.createHomojiPr({
      homoji_id: selectedId,
      target_repo: targetRepo || undefined,
      description: description || undefined,
      reviewers,
    });
    showResult({
      prUrl: created.pr_url,
      prNumber: created.pr_number,
      owner: created.owner,
      repo: created.repo,
      status: created.status,
      reviewerWarning: created.reviewer_warning,
    });
    showToast(`PR Homoji #${created.pr_number} créée`, 'success');
    const descEl = document.getElementById('homojiDescription');
    if (descEl) descEl.value = '';
    await loadRecentPrs(false);
  } catch (err) {
    showError(err.message || 'Échec de création de la PR homoji.');
    showToast(err.message || 'Échec de création de la PR homoji', 'error');
  } finally {
    if (btn) {
      btn.disabled = false;
      btn.innerHTML = `${icon('git-pull-request', { size: 14 })} Créer la PR Homoji`;
    }
  }
}

export async function openHomojiModal() {
  showError('');
  openModal('homojiModal');
  await Promise.all([loadCatalog(), loadRecentPrs(false)]);
  document.getElementById('homojiSearch')?.focus();
}

export function initHomojiModal() {
  const modal = document.getElementById('homojiModal');
  if (!modal) return;

  let searchTimer = null;
  document.getElementById('homojiSearch')?.addEventListener('input', () => {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(loadCatalog, 160);
  });

  document.getElementById('homojiCategories')?.addEventListener('click', (evt) => {
    const btn = evt.target.closest('[data-homoji-cat]');
    if (!btn) return;
    activeCategory = btn.dataset.homojiCat || 'all';
    loadCatalog();
  });

  document.getElementById('homojiGrid')?.addEventListener('click', (evt) => {
    const card = evt.target.closest('[data-homoji-id]');
    if (!card) return;
    selectedId = card.dataset.homojiId || '';
    renderCatalog();
  });

  document.getElementById('submitHomojiPrBtn')?.addEventListener('click', submitHomojiPr);
  document.getElementById('refreshHomojiPrsBtn')?.addEventListener('click', () => loadRecentPrs(true));

  document.getElementById('homojiRecentList')?.addEventListener('click', async (evt) => {
    const btn = evt.target.closest('[data-refresh-pr]');
    if (!btn) return;
    const [owner, repo, num] = btn.dataset.refreshPr.split('/');
    btn.disabled = true;
    try {
      const info = await api.getHomojiPrStatus(owner, repo, Number(num));
      recentPrs = recentPrs.map((p) =>
        p.owner === owner && p.repo === repo && String(p.pr_number) === num
          ? { ...p, status: info.status, updated_at: info.updated_at || p.updated_at }
          : p,
      );
      renderRecentPrs();
      showToast(`Statut PR #${num} : ${info.status}`, 'success');
    } catch (err) {
      showError(err.message || `Impossible d'actualiser la PR #${num}.`);
    } finally {
      btn.disabled = false;
    }
  });

  document.addEventListener('keydown', (evt) => {
    if (evt.key === 'Escape' && modal.classList.contains('open')) {
      closeModal('homojiModal');
    }
  });
}
