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
  launchIssue(owner, repo, number, { agent, title }) {
    return request(
      `/api/issues/${encodeURIComponent(owner)}/${encodeURIComponent(repo)}/${number}/launch`,
      { method: 'POST', body: JSON.stringify({ agent, title }) },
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
};
