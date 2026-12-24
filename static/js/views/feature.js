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

const MAX_CLIPBOARD_IMAGE_BYTES = 10 * 1024 * 1024;
const SUPPORTED_IMAGE_MIMES = new Set([
  'image/png',
  'image/jpeg',
  'image/jpg',
  'image/gif',
  'image/webp',
]);

const BMAD_WELCOME =
  "Bonjour ! Je suis en mode Interview BMAD (Moshi).\nDécrivez votre besoin, bug ou idée en français (au clavier, à la voix ou en collant une capture d'écran). Je vais poser 1 à 2 questions ciblées pour cadrer le périmètre, puis générer l'issue GitHub en anglais prête pour la planification.";

const root = () => document.getElementById('view-feature');

const bmadState = {
  interviewId: '',
  history: [],
  attachments: [],
  reposLoaded: false,
  readyToDraft: false,
  busy: false,
};

export function initFeatureView({ onGoToIssues }) {
  root().innerHTML = `
    <div class="feature-wrap">
      <div class="feature-mode-tabs" role="tablist" aria-label="Mode de création de besoin">
        <button type="button" id="modeTabBmad" class="feature-mode-tab active" role="tab" aria-selected="true" data-feature-mode="bmad">
          ${icon('message-square', { size: 15 })} Interview BMAD (Moshi)
        </button>
        <button type="button" id="modeTabDirect" class="feature-mode-tab" role="tab" aria-selected="false" data-feature-mode="direct">
          ${icon('rocket', { size: 15 })} Direct (Amaraki PO)
        </button>
      </div>

      <div id="featurePaneBmad" class="feature-pane active">
        <div class="card card-padded">
          <div class="bmad-head">
            <div>
              <h2>${icon('sparkles', { size: 18 })} Interview BMAD</h2>
              <p class="muted small" style="margin:0;">
                Cadrage guidé en français via <strong>Moshi</strong>, puis synthèse d'une issue GitHub structurée en anglais (<code>bmad-ready</code>).
              </p>
            </div>
            <button type="button" id="bmadResetBtn" class="btn btn-sm">
              ${icon('rotate-ccw', { size: 13 })} Nouvelle interview
            </button>
          </div>

          <div id="bmadInterviewView" class="bmad-interview-view">
            <div class="bmad-toolbar">
              <select id="bmadRepo" aria-label="Dépôt cible BMAD">
                <option value="">Auto-détection du dépôt (BMAD)</option>
              </select>
              <button type="button" id="bmadDraftBtn" class="btn btn-sm btn-approve" disabled>
                ${icon('file-text', { size: 14 })} Générer l'issue EN
              </button>
            </div>

            <div id="bmadChat" class="bmad-chat" aria-live="polite"></div>
            <div id="bmadAttachments" class="bmad-attachments"></div>

            <form id="bmadForm" class="bmad-composer">
              <textarea
                id="bmadInput"
                placeholder="Décrivez votre besoin ou répondez aux questions BMAD... (Entrée pour envoyer, Maj+Entrée pour nouvelle ligne, Ctrl+V pour coller une capture)"
              ></textarea>
              <input type="file" id="bmadFileInput" multiple style="display:none;" />
              <div class="bmad-composer-actions">
                <div class="bmad-composer-left">
                  <button type="button" id="bmadVoiceBtn" class="btn btn-sm btn-voice">
                    ${icon('mic', { size: 14 })} Dicter (Moshi)
                  </button>
                  <button type="button" id="bmadAttachBtn" class="btn btn-sm">
                    ${icon('paperclip', { size: 14 })} Joindre
                  </button>
                </div>
                <div class="bmad-composer-right">
                  <button type="submit" id="bmadSendBtn" class="btn btn-primary btn-sm">
                    ${icon('send', { size: 14 })} Envoyer
                  </button>
                </div>
              </div>
            </form>
          </div>

          <div id="bmadDraftView" class="bmad-draft-view">
            <div class="meta-inline" style="justify-content:space-between;margin-bottom:12px;">
              <button type="button" id="bmadBackBtn" class="btn btn-sm">
                ${icon('arrow-left', { size: 14 })} Retour à l'interview
              </button>
              <span class="muted small">Relisez ou éditez l'issue en anglais avant publication</span>
            </div>

            <div class="form-grid">
              <div class="field">
                <label for="bmadDraftRepo">Dépôt cible</label>
                <input type="text" id="bmadDraftRepo" placeholder="JZacharie/Togusa" />
              </div>
              <div class="field">
                <label for="bmadDraftLabels">Labels (séparés par des virgules)</label>
                <input type="text" id="bmadDraftLabels" placeholder="bmad-ready, needs-planning" />
              </div>
            </div>

            <div class="field">
              <label for="bmadDraftTitle">Titre (EN)</label>
              <input type="text" id="bmadDraftTitle" placeholder="[Feature] ..." />
            </div>

            <div class="field">
              <label for="bmadDraftBody">Corps Markdown (EN) — Ctrl+V pour coller une image</label>
              <textarea id="bmadDraftBody" class="bmad-draft-body"></textarea>
              <div id="bmadDraftPasteStatus" class="bmad-paste-status"></div>
            </div>

            <div class="meta-inline" style="flex-wrap:wrap;gap:8px;">
              <button type="button" id="bmadPublishBtn" class="btn btn-primary">
                ${icon('check', { size: 14 })} Créer l'issue GitHub
              </button>
              <button type="button" id="bmadLaunchFactoryBtn" class="btn btn-approve">
                ${icon('rocket', { size: 14 })} Lancer en Software Factory
              </button>
              <span class="muted small">Publie sur GitHub, synchronise Iris ou crée un MissionContract Amaraki</span>
            </div>

            <div id="bmadCreatedBanner" class="result-banner">
              <div id="bmadCreatedText"></div>
              <button type="button" id="bmadGoIssuesBtn" class="btn btn-sm btn-approve">Voir les issues</button>
            </div>
          </div>
        </div>
      </div>

      <div id="featurePaneDirect" class="feature-pane">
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
      </div>

      <div class="card card-padded">
        <h2 style="font-size:15px;">Historique récent</h2>
        <p class="muted small" style="margin:0 0 12px;">Besoins et issues soumis depuis ce navigateur.</p>
        <div id="featureHistoryList" class="card" style="box-shadow:none;border:1px solid var(--border);"></div>
      </div>
    </div>
  `;

  root().querySelectorAll('[data-feature-mode]').forEach((btn) => {
    btn.addEventListener('click', () => setFeatureMode(btn.dataset.featureMode));
  });

  document.getElementById('submitFeatureBtn').addEventListener('click', submitFeature);
  document.getElementById('featureGoIssuesBtn').addEventListener('click', onGoToIssues);
  document.getElementById('bmadGoIssuesBtn').addEventListener('click', onGoToIssues);
  document.getElementById('bmadLaunchFactoryBtn')?.addEventListener('click', launchBmadSoftwareFactory);

  initVoiceDictation('voiceDictateBtn', 'featureDesc');
  initVoiceDictation('bmadVoiceBtn', 'bmadInput');
  initBmadHandlers();
  resetBmadSession();

  document.getElementById('featureHistoryList').addEventListener('click', (evt) => {
    const btn = evt.target.closest('[data-reuse-idx]');
    if (!btn) return;
    reuseHistory(Number(btn.dataset.reuseIdx));
  });
}

function setFeatureMode(mode) {
  const isBmad = mode !== 'direct';
  document.getElementById('modeTabBmad').classList.toggle('active', isBmad);
  document.getElementById('modeTabBmad').setAttribute('aria-selected', String(isBmad));
  document.getElementById('modeTabDirect').classList.toggle('active', !isBmad);
  document.getElementById('modeTabDirect').setAttribute('aria-selected', String(!isBmad));
  document.getElementById('featurePaneBmad').classList.toggle('active', isBmad);
  document.getElementById('featurePaneDirect').classList.toggle('active', !isBmad);
  if (isBmad) {
    loadBmadRepos();
  }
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
  loadBmadRepos();
  renderHistory();
}

async function loadBmadRepos() {
  if (bmadState.reposLoaded) return;
  const sel = document.getElementById('bmadRepo');
  if (!sel) return;

  try {
    const data = await api.bmadRepos();
    const repos = Array.isArray(data.repos) ? data.repos : [];
    if (repos.length) {
      populateBmadRepoSelect(sel, repos);
      bmadState.reposLoaded = true;
      return;
    }
  } catch {
    // Fallback to local known repositories when Moshi is temporarily unreachable
  }

  const owner = state.settings.owner || 'JZacharie';
  const fallback = DEFAULT_REPOS.map((r) => ({ full_name: `${owner}/${r}`, description: '' }));
  populateBmadRepoSelect(sel, fallback);
}

function populateBmadRepoSelect(sel, repos) {
  const current = sel.value;
  sel.innerHTML = '<option value="">Auto-détection du dépôt (BMAD)</option>';
  repos.forEach((r) => {
    const opt = document.createElement('option');
    opt.value = r.full_name;
    opt.textContent = r.description
      ? `${r.full_name} — ${r.description.slice(0, 56)}`
      : r.full_name;
    sel.appendChild(opt);
  });
  if (current) sel.value = current;
}

function resetBmadSession() {
  bmadState.interviewId = `bmad-${Date.now()}`;
  bmadState.history = [];
  bmadState.attachments = [];
  bmadState.readyToDraft = false;
  bmadState.busy = false;

  const chat = document.getElementById('bmadChat');
  const draftBtn = document.getElementById('bmadDraftBtn');
  const interviewView = document.getElementById('bmadInterviewView');
  const draftView = document.getElementById('bmadDraftView');
  const banner = document.getElementById('bmadCreatedBanner');
  if (!chat) return;

  chat.innerHTML = '';
  renderBmadAttachments();
  draftBtn.disabled = true;
  draftBtn.classList.remove('btn-bmad-ready');
  interviewView.classList.remove('hidden');
  draftView.classList.remove('active');
  banner.classList.remove('visible');
  addBmadBubble('assistant', BMAD_WELCOME);
}

function addBmadBubble(role, text, badgeText = '', badgeReady = false) {
  const chat = document.getElementById('bmadChat');
  if (!chat) return;
  const bubble = document.createElement('div');
  bubble.className = `bmad-bubble ${role === 'user' ? 'bmad-bubble-user' : 'bmad-bubble-assistant'}`;

  const body = document.createElement('div');
  body.textContent = text;
  bubble.appendChild(body);

  if (badgeText) {
    const badge = document.createElement('div');
    badge.className = `bmad-bubble-badge${badgeReady ? ' ready' : ''}`;
    badge.textContent = badgeText;
    bubble.appendChild(badge);
  }

  chat.appendChild(bubble);
  chat.scrollTop = chat.scrollHeight;
}

function renderBmadAttachments() {
  const el = document.getElementById('bmadAttachments');
  if (!el) return;
  if (!bmadState.attachments.length) {
    el.innerHTML = '';
    return;
  }
  el.innerHTML = bmadState.attachments
    .map(
      (att, idx) => `
      <span class="bmad-chip">
        ${icon('paperclip', { size: 12 })}
        <span>${esc(att.filename || att.name || `Pièce jointe #${idx + 1}`)}</span>
        <button type="button" data-remove-att="${idx}" aria-label="Retirer la pièce jointe">${icon('x', { size: 12 })}</button>
      </span>`,
    )
    .join('');
}

function initBmadHandlers() {
  const form = document.getElementById('bmadForm');
  const input = document.getElementById('bmadInput');
  const fileInput = document.getElementById('bmadFileInput');
  const draftBody = document.getElementById('bmadDraftBody');

  document.getElementById('bmadResetBtn').addEventListener('click', resetBmadSession);
  document.getElementById('bmadAttachBtn').addEventListener('click', () => fileInput.click());
  document.getElementById('bmadDraftBtn').addEventListener('click', generateBmadDraft);
  document.getElementById('bmadBackBtn').addEventListener('click', () => {
    document.getElementById('bmadDraftView').classList.remove('active');
    document.getElementById('bmadInterviewView').classList.remove('hidden');
  });
  document.getElementById('bmadPublishBtn').addEventListener('click', publishBmadIssue);

  document.getElementById('bmadAttachments').addEventListener('click', (evt) => {
    const btn = evt.target.closest('[data-remove-att]');
    if (!btn) return;
    bmadState.attachments.splice(Number(btn.dataset.removeAtt), 1);
    renderBmadAttachments();
    if (!bmadState.history.length && !bmadState.attachments.length) {
      document.getElementById('bmadDraftBtn').disabled = true;
    }
  });

  input.addEventListener('keydown', (evt) => {
    if (evt.key === 'Enter' && !evt.shiftKey) {
      evt.preventDefault();
      form.requestSubmit();
    }
  });

  form.addEventListener('submit', async (evt) => {
    evt.preventDefault();
    await sendBmadTurn();
  });

  fileInput.addEventListener('change', async () => {
    const files = Array.from(fileInput.files || []);
    fileInput.value = '';
    for (const file of files) {
      addBmadBubble('user', `📎 Envoi de ${file.name}...`);
      try {
        const data = await api.bmadUploadAttachment(file, input.value.trim());
        if (data.attachment) {
          bmadState.attachments.push(data.attachment);
          renderBmadAttachments();
          document.getElementById('bmadDraftBtn').disabled = false;
          addBmadBubble(
            'assistant',
            `Pièce jointe analysée : ${data.attachment.summary_fr || file.name}`,
          );
        }
      } catch (err) {
        addBmadBubble('assistant', `Erreur pièce jointe (${file.name}) : ${err.message}`);
      }
    }
  });

  input.addEventListener('paste', async (evt) => {
    const images = extractClipboardImages(evt.clipboardData);
    if (!images.length) return;
    evt.preventDefault();
    for (const file of images) {
      const errMsg = validateClipboardImage(file);
      if (errMsg) {
        showToast(errMsg, 'error');
        continue;
      }
      addBmadBubble('user', "🖼️ Upload de l'image collée...");
      try {
        const data = await api.bmadUploadImage(file);
        if (data.attachment) {
          bmadState.attachments.push(data.attachment);
          renderBmadAttachments();
          document.getElementById('bmadDraftBtn').disabled = false;
        }
        addBmadBubble('assistant', "Image collée enregistrée et prête pour l'issue.");
      } catch (err) {
        addBmadBubble('assistant', `Erreur upload image : ${err.message}`);
      }
    }
  });

  draftBody.addEventListener('paste', async (evt) => {
    const images = extractClipboardImages(evt.clipboardData);
    if (!images.length) return;
    evt.preventDefault();
    const statusEl = document.getElementById('bmadDraftPasteStatus');
    for (const file of images) {
      const errMsg = validateClipboardImage(file);
      if (errMsg) {
        statusEl.className = 'bmad-paste-status error';
        statusEl.textContent = errMsg;
        continue;
      }
      statusEl.className = 'bmad-paste-status';
      statusEl.textContent = "Upload de l'image collée...";
      try {
        const data = await api.bmadUploadImage(file);
        insertAtCursor(draftBody, `${data.markdown}\n`);
        statusEl.className = 'bmad-paste-status success';
        statusEl.textContent = 'Image collée et lien Markdown inséré.';
      } catch (err) {
        statusEl.className = 'bmad-paste-status error';
        statusEl.textContent = `Erreur upload image : ${err.message}`;
      }
    }
  });
}

async function sendBmadTurn() {
  if (bmadState.busy) return;
  const input = document.getElementById('bmadInput');
  const sendBtn = document.getElementById('bmadSendBtn');
  const draftBtn = document.getElementById('bmadDraftBtn');
  const repoSel = document.getElementById('bmadRepo');
  const msg = input.value.trim();
  if (!msg) return;

  input.value = '';
  addBmadBubble('user', msg);
  bmadState.history.push({ role: 'user', content: msg });
  bmadState.busy = true;
  sendBtn.disabled = true;
  sendBtn.textContent = 'Analyse...';
  draftBtn.disabled = false;

  try {
    const data = await api.bmadInterview({
      history: bmadState.history,
      attachments: bmadState.attachments,
      selected_repo: repoSel.value,
    });
    const reply = data.reply_fr || 'Réponse reçue.';
    bmadState.history.push({ role: 'assistant', content: reply });

    if (!repoSel.value && data.suggested_repo) {
      const match = Array.from(repoSel.options).find((o) => o.value === data.suggested_repo);
      if (match) repoSel.value = data.suggested_repo;
    }

    bmadState.readyToDraft = Boolean(data.ready_to_draft);
    const badge = bmadState.readyToDraft
      ? `Prêt à générer l'issue (${data.suggested_repo || repoSel.value || 'auto'})`
      : data.suggested_repo
        ? `Repo suggéré : ${data.suggested_repo}`
        : '';
    addBmadBubble('assistant', reply, badge, bmadState.readyToDraft);
    draftBtn.classList.toggle('btn-bmad-ready', bmadState.readyToDraft);
  } catch (err) {
    bmadState.history.pop();
    addBmadBubble('assistant', `Erreur interview BMAD : ${err.message}`);
    showToast(err.message, 'error');
  } finally {
    bmadState.busy = false;
    sendBtn.disabled = false;
    sendBtn.innerHTML = `${icon('send', { size: 14 })} Envoyer`;
    input.focus();
  }
}

async function generateBmadDraft() {
  if (!bmadState.history.length && !bmadState.attachments.length) return;
  const draftBtn = document.getElementById('bmadDraftBtn');
  const repoSel = document.getElementById('bmadRepo');
  draftBtn.disabled = true;
  draftBtn.textContent = 'Synthèse EN...';

  try {
    const historyForSynth = bmadState.history.length
      ? bmadState.history
      : [{ role: 'user', content: 'Créer une issue à partir des pièces jointes.' }];
    const data = await api.bmadDraft({
      history: historyForSynth,
      attachments: bmadState.attachments,
      selected_repo: repoSel.value,
    });
    const draft = data.draft || {};
    document.getElementById('bmadDraftRepo').value = draft.repo || repoSel.value || 'JZacharie/jo3';
    document.getElementById('bmadDraftTitle').value = draft.title || '';
    document.getElementById('bmadDraftLabels').value = Array.isArray(draft.labels)
      ? draft.labels.join(', ')
      : 'bmad-ready, needs-planning';
    document.getElementById('bmadDraftBody').value = draft.body || '';
    document.getElementById('bmadDraftPasteStatus').textContent = '';
    document.getElementById('bmadCreatedBanner').classList.remove('visible');
    document.getElementById('bmadPublishBtn').disabled = false;

    document.getElementById('bmadInterviewView').classList.add('hidden');
    document.getElementById('bmadDraftView').classList.add('active');
  } catch (err) {
    addBmadBubble('assistant', `Erreur génération du brouillon : ${err.message}`);
    showToast(err.message, 'error');
  } finally {
    draftBtn.disabled = false;
    draftBtn.innerHTML = `${icon('file-text', { size: 14 })} Générer l'issue EN`;
  }
}

async function publishBmadIssue() {
  const repo = document.getElementById('bmadDraftRepo').value.trim();
  const title = document.getElementById('bmadDraftTitle').value.trim();
  const body = document.getElementById('bmadDraftBody').value.trim();
  const labels = document
    .getElementById('bmadDraftLabels')
    .value.split(',')
    .map((s) => s.trim())
    .filter(Boolean);

  if (!repo || !title || !body) {
    showToast('Dépôt, titre et corps Markdown sont obligatoires.', 'error');
    return;
  }

  const btn = document.getElementById('bmadPublishBtn');
  btn.disabled = true;
  btn.textContent = 'Création sur GitHub...';

  try {
    const isMobile = /iphone|ipad|android|mobile/i.test(navigator.userAgent);
    const data = await api.bmadCreate({
      repo,
      title,
      body,
      labels,
      source: isMobile ? 'togusa-mobile' : 'togusa-desktop',
    });
    const issue = data.issue || {};
    const issueRef = issue.number ? `${issue.repo || repo}#${issue.number}` : repo;
    const irisNote = data.iris_synced
      ? ' · Synchronisée Iris'
      : data.iris_error
        ? ` · Iris non synchronisée (${esc(data.iris_error)})`
        : '';

    document.getElementById('bmadCreatedText').innerHTML = issue.html_url
      ? `<strong>Issue créée :</strong> <a href="${esc(issue.html_url)}" target="_blank" rel="noopener">${esc(issueRef)}</a>${irisNote}`
      : `<strong>Issue créée :</strong> ${esc(issueRef)}${irisNote}`;
    document.getElementById('bmadCreatedBanner').classList.add('visible');

    pushFeatureHistory({
      description: `[BMAD] ${title}`,
      targetRepo: (issue.repo || repo).replace(/^[^/]+\//, ''),
      priority: 'BMAD',
      autoPlan: false,
      jobId: issue.number ? `#${issue.number}` : 'BMAD',
      agent: 'moshi-bmad',
      createdAt: new Date().toISOString(),
    });
    renderHistory();
    showToast(`Issue BMAD créée (${issueRef})`, 'success');
  } catch (err) {
    showToast(err.message, 'error');
    btn.disabled = false;
  } finally {
    btn.innerHTML = `${icon('check', { size: 14 })} Créer l'issue GitHub`;
  }
}

async function launchBmadSoftwareFactory() {
  const repo = document.getElementById('bmadDraftRepo')?.value.trim() || '';
  const title = document.getElementById('bmadDraftTitle')?.value.trim() || '';
  const body = document.getElementById('bmadDraftBody')?.value.trim() || '';
  if (!body) {
    showToast('La spécification BMAD doit contenir au moins un critère d’acceptation.', 'error');
    return;
  }

  const interviewId = bmadState.interviewId || `bmad-${Date.now()}`;
  const btn = document.getElementById('bmadLaunchFactoryBtn');
  if (!btn) return;
  const origHtml = btn.innerHTML;
  btn.disabled = true;
  btn.textContent = 'Création du MissionContract...';

  try {
    const res = await api.launchBmadContract(interviewId, {
      repo: repo || undefined,
      title: title || undefined,
      spec_markdown: body,
      competency: 'software-engineer',
      skills: ['mcp-git@1.2.0'],
      sensitivity: 'standard',
      budget_cap_eur: 0.5,
    });
    const missionId = res.mission_id || res.contract?.mission_id || '—';
    const banner = document.getElementById('bmadCreatedBanner');
    const bannerText = document.getElementById('bmadCreatedText');
    if (banner && bannerText) {
      bannerText.innerHTML = `<strong>MissionContract créé :</strong> <code>${esc(missionId)}</code> (Amaraki)`;
      banner.classList.add('visible');
    }
    showToast(`Mission lancée dans Amaraki (${missionId})`, 'success');
  } catch (err) {
    showToast(err.message || 'Échec du lancement Software Factory', 'error');
  } finally {
    btn.disabled = false;
    btn.innerHTML = origHtml;
  }
}

function extractClipboardImages(clipboardData) {
  if (!clipboardData) return [];
  const images = [];
  if (clipboardData.items && clipboardData.items.length) {
    for (const item of Array.from(clipboardData.items)) {
      if (item.kind === 'file' && item.type && item.type.startsWith('image/')) {
        const f = item.getAsFile();
        if (f) images.push(f);
      }
    }
  }
  if (!images.length && clipboardData.files && clipboardData.files.length) {
    for (const f of Array.from(clipboardData.files)) {
      if (f.type && f.type.startsWith('image/')) images.push(f);
    }
  }
  return images;
}

function validateClipboardImage(file) {
  const mime = (file.type || '').toLowerCase();
  if (!SUPPORTED_IMAGE_MIMES.has(mime)) {
    return `Format d'image non supporté (${mime || 'inconnu'}). Formats acceptés : PNG, JPEG, GIF, WebP.`;
  }
  if (file.size > MAX_CLIPBOARD_IMAGE_BYTES) {
    const sizeMiB = (file.size / (1024 * 1024)).toFixed(1);
    return `Image trop volumineuse (${sizeMiB} Mio, max 10 Mio).`;
  }
  return '';
}

function insertAtCursor(textarea, text) {
  const start = typeof textarea.selectionStart === 'number' ? textarea.selectionStart : textarea.value.length;
  const end = typeof textarea.selectionEnd === 'number' ? textarea.selectionEnd : textarea.value.length;
  const before = textarea.value.slice(0, start);
  const after = textarea.value.slice(end);
  const prefix = before.length > 0 && !before.endsWith('\n') ? '\n' : '';
  const inserted = prefix + text;
  textarea.value = before + inserted + after;
  const pos = start + inserted.length;
  textarea.selectionStart = pos;
  textarea.selectionEnd = pos;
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
  setFeatureMode('direct');
  document.getElementById('featureDesc').value = item.description || '';
  document.getElementById('featureRepo').value = item.targetRepo || '';
  document.getElementById('featurePriority').value = item.priority === 'BMAD' ? 'Auto' : (item.priority || 'Auto');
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

function initVoiceDictation(btnId, textareaId) {
  const btn = document.getElementById(btnId);
  const textarea = document.getElementById(textareaId);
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
            textarea.focus();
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
      showToast('Accès au microphone refusé', 'error');
    }
  });
}
