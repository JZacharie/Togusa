export const VALID_VIEWS = ['prs', 'issues', 'agents', 'pipelines', 'quota', 'reports', 'feature'];

const VIEW_LABELS = {
  prs: 'Pull Requests',
  issues: 'Issues',
  agents: 'Agents',
  pipelines: 'Pipelines CI',
  quota: 'Quota',
  reports: 'Rapports',
  feature: 'Nouveau besoin',
};

const MODAL_MAP = {
  jira: 'jiraModal',
  settings: 'settingsModal',
};

const MODAL_KEY_BY_ID = {
  jiraModal: 'jira',
  settingsModal: 'settings',
};

export function modalKeyFromId(id) {
  return MODAL_KEY_BY_ID[id] || null;
}

export function modalIdFromKey(key) {
  return MODAL_MAP[key] || null;
}

/**
 * Parse a browser location (pathname, search, hash) into a normalized route object.
 * Pure function so it can be unit-tested in Node without a DOM.
 */
export function parseLocation(pathname = '/', search = '', hash = '', fallbackView = 'prs') {
  const cleanPath = String(pathname || '/').replace(/\/+$/, '') || '/';
  const segments = cleanPath.split('/').filter(Boolean).map((s) => decodeURIComponent(s));
  const qs = new URLSearchParams(search || '');
  const hashView = String(hash || '').replace(/^#/, '').trim();

  let view = VALID_VIEWS.includes(fallbackView) ? fallbackView : 'prs';
  let drawer = null;

  if (segments.length > 0 && VALID_VIEWS.includes(segments[0])) {
    view = segments[0];
    if (view === 'prs' && segments.length >= 4) {
      const num = Number(segments[3]);
      if (Number.isInteger(num) && num > 0) {
        drawer = { type: 'pr', owner: segments[1], repo: segments[2], number: num };
      }
    } else if (view === 'issues' && segments.length >= 4) {
      const num = Number(segments[3]);
      if (Number.isInteger(num) && num > 0) {
        drawer = { type: 'issue', owner: segments[1], repo: segments[2], number: num };
      }
    } else if (view === 'agents' && segments.length >= 2) {
      drawer = { type: 'agent', jobId: segments[1] };
    }
  } else if (VALID_VIEWS.includes(hashView)) {
    view = hashView;
  }

  const tab = qs.get('tab') || null;
  const modalKey = qs.get('modal');
  const modal = modalKey && MODAL_MAP[modalKey] ? modalKey : null;

  return { view, tab, drawer, modal };
}

/**
 * Serialize a route object into a canonical URL path + query string.
 */
export function buildUrl(route) {
  const view = VALID_VIEWS.includes(route?.view) ? route.view : 'prs';
  let path = `/${view}`;

  if (route?.drawer) {
    const d = route.drawer;
    if (d.type === 'pr' && d.owner && d.repo && d.number) {
      path = `/prs/${encodeURIComponent(d.owner)}/${encodeURIComponent(d.repo)}/${Number(d.number)}`;
    } else if (d.type === 'issue' && d.owner && d.repo && d.number) {
      path = `/issues/${encodeURIComponent(d.owner)}/${encodeURIComponent(d.repo)}/${Number(d.number)}`;
    } else if (d.type === 'agent' && d.jobId) {
      path = `/agents/${encodeURIComponent(d.jobId)}`;
    }
  }

  const qs = new URLSearchParams();
  if (route?.tab) qs.set('tab', route.tab);
  if (route?.modal && MODAL_MAP[route.modal]) qs.set('modal', route.modal);

  const query = qs.toString();
  return query ? `${path}?${query}` : path;
}

export function routeTitle(route) {
  const base = 'Togusa — Section 9';
  if (route?.drawer) {
    const d = route.drawer;
    if (d.type === 'pr') return `PR #${d.number} · ${d.repo} — ${base}`;
    if (d.type === 'issue') return `Issue #${d.number} · ${d.repo} — ${base}`;
    if (d.type === 'agent') return `Agent ${d.jobId} — ${base}`;
  }
  const label = VIEW_LABELS[route?.view] || 'Pull Requests';
  return `${label} — ${base}`;
}

export function sameRoute(a, b) {
  return buildUrl(a) === buildUrl(b);
}
