const O2_RUM_ESM_URL = 'https://cdn.jsdelivr.net/npm/@openobserve/browser-rum@0.4.3/+esm';

let rumClient = null;
let rumStatus = { enabled: false, active: false, site: 'o2-openobserve.p.zacharie.org' };

export function getRumStatus() {
  return { ...rumStatus };
}

export async function initOpenObserveRum({ owner = 'JZacharie', onStatus } = {}) {
  try {
    const resp = await fetch('/api/config/rum', { cache: 'no-store' });
    if (!resp.ok) {
      onStatus?.(getRumStatus());
      return false;
    }
    const cfg = await resp.json();
    rumStatus = {
      enabled: Boolean(cfg.enabled),
      active: false,
      site: cfg.site || 'o2-openobserve.p.zacharie.org',
      service: cfg.service || 'togusa',
    };
    if (!cfg.enabled || !cfg.clientToken || !cfg.site) {
      onStatus?.(getRumStatus());
      return false;
    }

    const mod = await import(O2_RUM_ESM_URL);
    const sdk = mod.openobserveRum || mod.default?.openobserveRum || window.openobserveRum;
    if (!sdk || typeof sdk.init !== 'function') {
      onStatus?.(getRumStatus());
      return false;
    }

    sdk.init({
      clientToken: cfg.clientToken,
      applicationId: cfg.applicationId || 'togusa-web',
      site: cfg.site,
      organizationIdentifier: cfg.organizationIdentifier || 'default',
      service: cfg.service || 'togusa',
      env: cfg.env || 'production',
      version: cfg.version || '2.0.0',
      apiVersion: cfg.apiVersion || 'v1',
      insecureHTTP: Boolean(cfg.insecureHTTP),
      trackResources: true,
      trackLongTasks: true,
      trackUserInteractions: true,
      defaultPrivacyLevel: 'mask-user-input',
    });

    if (typeof sdk.setUser === 'function') {
      sdk.setUser({ id: owner || 'JZacharie', name: owner || 'JZacharie' });
    }
    if (typeof sdk.startSessionReplayRecording === 'function') {
      sdk.startSessionReplayRecording();
    }

    rumClient = sdk;
    rumStatus.active = true;
    onStatus?.(getRumStatus());
    return true;
  } catch (err) {
    console.warn('[Togusa RUM] OpenObserve RUM unavailable:', err?.message || err);
    onStatus?.(getRumStatus());
    return false;
  }
}

export function trackRumView(viewName) {
  if (!rumClient || typeof rumClient.startView !== 'function') return;
  try {
    rumClient.startView({ name: `togusa:${viewName}` });
  } catch {
    // Ignore RUM tracking errors
  }
}

export function trackRumAction(name, context = {}) {
  if (!rumClient || typeof rumClient.addAction !== 'function') return;
  try {
    rumClient.addAction(name, context);
  } catch {
    // Ignore RUM tracking errors
  }
}
