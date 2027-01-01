import { state } from './state.js';

function headers() {
  const h = { 'Content-Type': 'application/json' };
  if (state.settings.token) {
    h['x-github-token'] = state.settings.token;
  }
  return h;
}

async function request(url, options = {}) {
  const resp = await fetch(url, {
    ...options,
    headers: { ...headers(), ...(options.headers || {}) },
  });
  const data = await resp.json().catch(() => ({}));
  if (!resp.ok) {
    throw new Error(data.error || `Erreur API (${resp.status})`);
  }
  return data;
}

export const api = {
  listPrs(owner, refresh = false) {
    const qs = new URLSearchParams({ owner });
    if (refresh) qs.set('refresh', '1');
    return request(`/api/prs?${qs}`);
  },
  getPr(owner, repo, number) {
    return request(`/api/prs/${encodeURIComponent(owner)}/${encodeURIComponent(repo)}/${number}`);
  },
    prAction(owner, repo, number, action, body = {}) {
    return request(
      `/api/prs/${encodeURIComponent(owner)}/${encodeURIComponent(repo)}/${number}/${action}`,
      { method: 'POST', body: JSON.stringify(body) },
    );
  },
  launchPr(owner, repo, number, { agent, title } = {}) {
    return request(
      `/api/prs/${encodeURIComponent(owner)}/${encodeURIComponent(repo)}/${number}/launch`,
      { method: 'POST', body: JSON.stringify({ agent, title }) },
    );
  },
  listIssues(owner, refresh = false) {
    const qs = new URLSearchParams({ owner });
    if (refresh) qs.set('refresh', '1');
    return request(`/api/issues?${qs}`);
  },
  getIssue(owner, repo, number) {
    return request(`/api/issues/${encodeURIComponent(owner)}/${encodeURIComponent(repo)}/${number}`);
  },
  createIssue({ title, body, labels, repo }) {
    return request('/api/issues', {
      method: 'POST',
      body: JSON.stringify({ title, body, labels, repo }),
    });
  },
  getAuthStatus() {
    return request('/api/auth/status');
  },
  logout() {
    return request('/api/auth/logout', { method: 'POST', body: '{}' });
  },
  launchIssue(owner, repo, number, { agent, title, harness, model }) {
    return request(
      `/api/issues/${encodeURIComponent(owner)}/${encodeURIComponent(repo)}/${number}/launch`,
      { method: 'POST', body: JSON.stringify({ agent, title, harness, model }) },
    );
  },
  triggerPlan() {
    return request('/api/amaraki/plan', { method: 'POST', body: '{}' });
  },
  triggerDeliveryLoop() {
    return request('/api/amaraki/delivery-loop', { method: 'POST', body: '{}' });
  },
  triggerReport() {
    return request('/api/amaraki/report', { method: 'POST', body: '{}' });
  },
  triggerNewsReplan() {
    return request('/api/amaraki/news-replan', { method: 'POST', body: '{}' });
  },
  validateTests(repo = '', branch = 'dev') {
    return request('/api/amaraki/validate-tests', {
      method: 'POST',
      body: JSON.stringify({ repo, branch }),
    });
  },
  promoteDevToProd(repo, source_env = 'dev', target_env = 'prod') {
    return request('/api/amaraki/promote', {
      method: 'POST',
      body: JSON.stringify({ repo, source_env, target_env }),
    });
  },
  getDailyReport(date = '') {
    const qs = date ? `?date=${encodeURIComponent(date)}` : '';
    return request(`/api/reports/daily${qs}`);
  },
  createFeature(payload) {
    return request('/api/amaraki/feature', {
      method: 'POST',
      body: JSON.stringify(payload),
    });
  },
  listRunningAgents() {
    return request('/api/agents/running');
  },
  listRecentAgents(limit = 20) {
    return request(`/api/agents/recent?limit=${encodeURIComponent(limit)}`);
  },
  stopAgent(jobId, reason) {
    return request(`/api/agents/${encodeURIComponent(jobId)}/stop`, {
      method: 'POST',
      body: JSON.stringify({ reason }),
    });
  },
  agentLogs(jobId, tail = 250) {
    return request(`/api/agents/${encodeURIComponent(jobId)}/logs?tail=${encodeURIComponent(tail)}`);
  },
  listPipelines(owner, refresh = false) {
    const qs = new URLSearchParams({ owner });
    if (refresh) qs.set('refresh', '1');
    return request(`/api/pipelines?${qs}`);
  },
  getQuota(refresh = false) {
    const qs = refresh ? '?refresh=1' : '';
    return request(`/api/quota/antigravity${qs}`);
  },
  getQuotaOverview(refresh = false) {
    const qs = refresh ? '?refresh=1' : '';
    return request(`/api/quota/overview${qs}`);
  },
  listHarnesses() {
    return request('/api/harnesses');
  },
  upsertHarness(payload) {
    return request('/api/harnesses', {
      method: 'POST',
      body: JSON.stringify(payload),
    });
  },
  listSecrets() {
    return request('/api/secrets');
  },
  updateSecret(envVar, value) {
    return request(`/api/secrets/${encodeURIComponent(envVar)}`, {
      method: 'PUT',
      body: JSON.stringify({ value }),
    });
  },
  launchAgent(payload) {
    return request('/api/agents/launch', {
      method: 'POST',
      body: JSON.stringify(payload),
    });
  },
  getHomojiCatalog({ q = '', category = '' } = {}) {
    const qs = new URLSearchParams();
    if (q) qs.set('q', q);
    if (category && category !== 'all') qs.set('category', category);
    const suffix = qs.toString() ? `?${qs}` : '';
    return request(`/api/homoji/catalog${suffix}`);
  },
  createHomojiPr(payload) {
    return request('/api/homoji/prs', {
      method: 'POST',
      body: JSON.stringify(payload),
    });
  },
  listHomojiPrs(refresh = false) {
    const qs = refresh ? '?refresh=1' : '';
    return request(`/api/homoji/prs${qs}`);
  },
  getHomojiPrStatus(owner, repo, number) {
    return request(
      `/api/homoji/prs/${encodeURIComponent(owner)}/${encodeURIComponent(repo)}/${number}`,
    );
  },
  listHomojiAudit() {
    return request('/api/homoji/audit');
  },
  async transcribeAudio(blob, language = 'fr') {
    const resp = await fetch(`/api/moshi/stt?language=${encodeURIComponent(language)}`, {
      method: 'POST',
      headers: { 'Content-Type': blob.type || 'audio/webm' },
      body: blob,
    });
    const data = await resp.json().catch(() => ({}));
    if (!resp.ok) {
      throw new Error(data.error || `Erreur Moshi STT (${resp.status})`);
    }
    return data;
  },
  bmadRepos(refresh = false) {
    const qs = refresh ? '?refresh=1' : '';
    return request(`/api/moshi/bmad/repos${qs}`);
  },
  bmadInterview(payload) {
    return request('/api/moshi/bmad/interview', {
      method: 'POST',
      body: JSON.stringify(payload),
    });
  },
  bmadDraft(payload) {
    return request('/api/moshi/bmad/draft', {
      method: 'POST',
      body: JSON.stringify(payload),
    });
  },
  bmadCreate(payload) {
    return request('/api/moshi/bmad/create', {
      method: 'POST',
      body: JSON.stringify(payload),
    });
  },
  async bmadUploadAttachment(file, hint = '') {
    const form = new FormData();
    form.append('file', file);
    if (hint) form.append('hint', hint);
    const resp = await fetch('/api/moshi/bmad/attachments', {
      method: 'POST',
      body: form,
    });
    const data = await resp.json().catch(() => ({}));
    if (!resp.ok || !data.ok) {
      throw new Error(data.error || `Erreur upload pièce jointe (${resp.status})`);
    }
    return data;
  },
  async bmadUploadImage(file) {
    const ext = ((file.type && file.type.split('/')[1]) || 'png').replace('jpeg', 'jpg');
    const fname = file.name && file.name !== 'image.png' ? file.name : `pasted-${Date.now()}.${ext}`;
    const form = new FormData();
    form.append('file', file, fname);
    const resp = await fetch('/api/moshi/bmad/images', {
      method: 'POST',
      body: form,
    });
    const data = await resp.json().catch(() => ({}));
    if (!resp.ok || !data.ok) {
      throw new Error(data.error || `Erreur upload image (${resp.status})`);
    }
    return data;
  },
  launchBmadContract(interviewId, payload) {
    return request(`/api/bmad/${encodeURIComponent(interviewId)}/launch`, {
      method: 'POST',
      body: JSON.stringify(payload),
    });
  },
  getPrUatStatus(owner, repo, number) {
    return request(
      `/api/prs/${encodeURIComponent(owner)}/${encodeURIComponent(repo)}/${number}/uat`,
    );
  },
  approvePrUat(owner, repo, number, { approved_by, ux_notes }) {
    return request(
      `/api/prs/${encodeURIComponent(owner)}/${encodeURIComponent(repo)}/${number}/uat-approve`,
      {
        method: 'POST',
        body: JSON.stringify({ approved_by, ux_notes }),
      },
    );
  },
  getLdScores({ agent = '', mission_id = '', hours = 168 } = {}) {
    const qs = new URLSearchParams();
    if (agent) qs.set('agent', agent);
    if (mission_id) qs.set('mission_id', mission_id);
    if (hours) qs.set('hours', String(hours));
    const suffix = qs.toString() ? `?${qs}` : '';
    return request(`/api/reports/ld-scores${suffix}`);
  },
};
