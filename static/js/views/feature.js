import { api } from '../api.js';
import { showToast } from '../components/toast.js';
import { icon } from '../icons.js';
import { loadFeatureHistory, pushFeatureHistory, state } from '../state.js';
import { esc, timeAgo } from '../utils.js';

const DEFAULT_REPOS = [
  'Amaraki', 'Pylos', 'Mnemosyne', 'Kusanagi', 'Iris', 'Moshi',
  'jo3', 'helmscharts', 'leclerc-mcp', 'alexa-mcp', 'M-pacer',
  'Thoth', 'Chronos', 'Togusa',
];

const root = () => document.getElementById('view-feature');

export function initFeatureView({ onGoToIssues }) {
  root().innerHTML = `
    <div class="feature-wrap">
      <div class="card card-padded">
        <h2>${icon('plus-circle', { size: 18 })} Nouveau besoin produit</h2>
        <p class="muted small" style="margin:0 0 16px;">
          Décrivez la fonctionnalité souhaitée. L'agent Product Owner (<strong>Amaraki</strong>) découpe le besoin en issues GitHub structurées et planifiées.
        </p>

        <div class="field">
          <div class="meta-inline" style="justify-content:space-between;margin-bottom:4px;">
            <label for="featureDesc" style="margin:0;">Description</label>
            <button type="button" id="voiceDictateBtn" class="btn btn-sm btn-voice">${icon('mic', { size: 14 })} Dicter (Moshi)</button>
          </div>
          <textarea id="featureDesc" placeholder="Ex : Ajouter un export PDF des rapports hebdomadaires dans Kusanagi avec notification Slack #ai..."></textarea>
        </div>

        <div class="form-grid">
          <div class="field">
            <label for="featureRepo">Dépôt cible (optionnel)</label>
            <input type="text" id="featureRepo" list="featureRepoSuggestions" placeholder="Auto-détection cross-projets" />
            <datalist id="featureRepoSuggestions"></datalist>
          </div>
          <div class="field">
            <label for="featurePriority">Priorité</label>
            <select id="featurePriority">
              <option value="Auto">Automatique (PO)</option>
              <option value="P0">P0 — Critique</option>
              <option value="P1">P1 — Haute</option>
              <option value="P2">P2 — Moyenne</option>
              <option value="P3">P3 — Basse</option>
            </select>
          </div>
        </div>

        <label class="checkbox-line">
          <input type="checkbox" id="featureAutoPlan" checked />
          <span>Estimer et planifier automatiquement (temps, tokens, quota OpenObserve)</span>
        </label>

        <div class="meta-inline">
          <button type="button" id="submitFeatureBtn" class="btn btn-primary">${icon('rocket', { size: 14 })} Créer &amp; Planifier (Amaraki PO)</button>
          <span class="muted small">Agent : <code>agent-product-owner</code></span>
        </div>

        <div id="featureResult" class="result-banner">
          <div id="featureResultText"></div>
          <button type="button" id="featureGoIssuesBtn" class="btn btn-sm btn-approve">Voir les issues</button>
        </div>
      </div>

      <div class="card card-padded">
        <h2 style="font-size:15px;">Historique récent</h2>
        <p class="muted small" style="margin:0 0 12px;">Besoins soumis depuis ce navigateur.</p>
        <div id="featureHistoryList" class="card" style="box-shadow:none;border:1px solid var(--border);"></div>
      </div>
    </div>
  `;

  document.getElementById('submitFeatureBtn').addEventListener('click', submitFeature);
  document.getElementById('featureGoIssuesBtn').addEventListener('click', onGoToIssues);
  initVoiceDictation();
  document.getElementById('featureHistoryList').addEventListener('click', (evt) => {
    const btn = evt.target.closest('[data-reuse-idx]');
    if (!btn) return;
    reuseHistory(Number(btn.dataset.reuseIdx));
  });
}

export function refreshFeatureView() {
  const dl = document.getElementById('featureRepoSuggestions');
  const repos = [
    ...new Set([
      ...state.prs.map((p) => p.repo),
      ...state.issues.map((i) => i.repo),
      ...DEFAULT_REPOS,
    ]),
  ].sort((a, b) => a.localeCompare(b));
  dl.innerHTML = repos.map((r) => `<option value="${esc(r)}"></option>`).join('');
  renderHistory();
}

function renderHistory() {
  const list = loadFeatureHistory();
  const el = document.getElementById('featureHistoryList');
  if (!list.length) {
    el.innerHTML = '<div class="empty-state" style="padding:20px;">Aucun besoin soumis pour le moment.</div>';
    return;
  }

  el.innerHTML = list
    .map(
      (item, idx) => `
      <div class="row row-simple">
        <div>
          <div class="row-title-line">
            <span class="repo-tag">${esc(item.targetRepo || 'CROSS-PROJET')}</span>
            <span class="lozenge lozenge-neutral">${esc(item.priority || 'Auto')}</span>
            ${item.jobId ? `<span class="item-num">${esc(item.jobId)}</span>` : ''}
          </div>
          <div style="font-size:13px;margin:4px 0;">${esc(item.description)}</div>
          <div class="row-meta"><span>Soumis ${timeAgo(item.createdAt)}</span></div>
        </div>
        <div class="row-actions">
          <button type="button" class="btn btn-sm" data-reuse-idx="${idx}">Réutiliser</button>
        </div>
      </div>`,
    )
    .join('');
}

function reuseHistory(idx) {
  const item = loadFeatureHistory()[idx];
  if (!item) return;
  document.getElementById('featureDesc').value = item.description || '';
  document.getElementById('featureRepo').value = item.targetRepo || '';
  document.getElementById('featurePriority').value = item.priority || 'Auto';
  document.getElementById('featureAutoPlan').checked = item.autoPlan !== false;
  document.getElementById('featureDesc').focus();
}

async function submitFeature() {
  const descEl = document.getElementById('featureDesc');
  const description = descEl.value.trim();
  if (!description) {
    showToast("Décrivez d'abord la fonctionnalité souhaitée.", 'error');
    descEl.focus();
    return;
  }

  const targetRepo = document.getElementById('featureRepo').value.trim();
  const priority = document.getElementById('featurePriority').value;
  const autoPlan = document.getElementById('featureAutoPlan').checked;
  const btn = document.getElementById('submitFeatureBtn');
  btn.disabled = true;
  btn.textContent = 'Envoi à Amaraki...';

  try {
    const data = await api.createFeature({ description, targetRepo, priority, autoPlan });
    pushFeatureHistory({
      description,
      targetRepo,
      priority,
      autoPlan,
      jobId: data.job_id || '',
      agent: data.agent_selected || 'agent-product-owner',
      createdAt: new Date().toISOString(),
    });
    renderHistory();

    document.getElementById('featureResultText').innerHTML =
      `<strong>Mission lancée</strong> (<code>${esc(data.agent_selected || 'agent-product-owner')}</code>, job <code>${esc(data.job_id || '—')}</code>).`;
    document.getElementById('featureResult').classList.add('visible');
    descEl.value = '';
    showToast(`Besoin transmis (${data.job_id || 'ok'})`, 'success');
  } catch (err) {
    showToast(err.message, 'error');
  } finally {
    btn.disabled = false;
    btn.innerHTML = `${icon('rocket', { size: 14 })} Créer &amp; Planifier (Amaraki PO)`;
  }
}

function initVoiceDictation() {
  const btn = document.getElementById('voiceDictateBtn');
  const textarea = document.getElementById('featureDesc');
  if (!btn || !textarea) return;

  if (!navigator.mediaDevices?.getUserMedia || typeof MediaRecorder === 'undefined') {
    btn.style.display = 'none';
    return;
  }

  let recorder = null;
  let stream = null;
  let chunks = [];

  btn.addEventListener('click', async () => {
    if (recorder && recorder.state === 'recording') {
      recorder.stop();
      return;
    }
    try {
      stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      chunks = [];
      recorder = new MediaRecorder(stream);
      recorder.ondataavailable = (e) => {
        if (e.data.size > 0) chunks.push(e.data);
      };
      recorder.onstop = async () => {
        btn.classList.remove('recording');
        btn.disabled = true;
        btn.textContent = 'Transcription...';
        stream.getTracks().forEach((t) => t.stop());
        try {
          const blob = new Blob(chunks, { type: recorder.mimeType || 'audio/webm' });
          const res = await api.transcribeAudio(blob, 'fr');
          if (res.text) {
            textarea.value = textarea.value ? `${textarea.value.trim()} ${res.text}` : res.text;
            showToast('Dictée transcrite', 'success');
          } else {
            showToast('Aucun texte détecté', 'error');
          }
        } catch (err) {
          showToast(err.message, 'error');
        } finally {
          btn.disabled = false;
          btn.innerHTML = `${icon('mic', { size: 14 })} Dicter (Moshi)`;
        }
      };
      recorder.start();
      btn.classList.add('recording');
      btn.innerHTML = `${icon('square', { size: 12 })} Arrêter`;
    } catch {
      showToast("Accès au microphone refusé", 'error');
    }
  });
}
