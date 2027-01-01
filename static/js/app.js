import { api } from './api.js';
import { closeDrawer, initDrawer, isDrawerOpen } from './components/drawer.js';
import { initHomojiModal } from './components/homoji_modal.js';
import { closeAllModals, hasOpenModal, initModals, openModal } from './components/modals.js';
import {
  VALID_VIEWS,
  buildUrl,
  modalIdFromKey,
  modalKeyFromId,
  parseLocation,
  routeTitle,
  sameRoute,
} from './router.js';
import { initOpenObserveRum, trackRumAction, trackRumView } from './rum.js';
import { resolveInitialRoute, state } from './state.js';
import { createSyncManager } from './sync.js';
import { initAgentsView, loadAgents, openAgentByParams } from './views/agents.js';
import { initFeatureView, refreshFeatureView } from './views/feature.js';
import { initIssuesView, loadIssues, openIssueByParams, setIssueTab, updateIssueCreationVisibility } from './views/issues.js';
import { initPipelinesView, loadPipelines, setPipelineTab } from './views/pipelines.js';
import { initPrsView, loadPrs, openPrByParams, setPrTab } from './views/prs.js';
import { initQuotaView, loadQuota } from './views/quota.js';
import { initReportsView, loadReports } from './views/reports.js';

let currentRoute = resolveInitialRoute();
let navDepth = 0;
let syncManager = null;

const MORE_SHEET_VIEWS = new Set(['agents', 'quota', 'feature']);

function applyTheme(pref) {
  state.theme = pref;
  localStorage.setItem('theme_pref', pref);
  const prefersDark = window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches;
  const isDark = pref === 'dark' || (pref === 'auto' && prefersDark);
  document.documentElement.setAttribute('data-theme', isDark ? 'dark' : 'light');

  const meta = document.querySelector('meta[name="theme-color"]');
  if (meta) {
    meta.setAttribute('content', isDark ? '#080d17' : '#f4f7fb');
  }

  document.querySelectorAll('[data-theme-opt]').forEach((btn) => {
    const active = btn.dataset.themeOpt === pref;
    btn.classList.toggle('active', active);
    btn.setAttribute('aria-pressed', String(active));
  });
}

function updateSyncBadge({ syncing, lastOkAt, errorStreak = 0 }) {
  const el = document.getElementById('syncStatus');
  if (!el) return;
  const textEl = el.querySelector('.sync-text');
  el.classList.toggle('is-syncing', Boolean(syncing));
  el.classList.toggle('is-error', errorStreak > 0 && !syncing);
  if (syncing) {
    textEl.textContent = 'Sync...';
  } else if (errorStreak > 0) {
    textEl.textContent = 'Hors ligne';
  } else if (lastOkAt > 0) {
    const t = new Date(lastOkAt).toLocaleTimeString('fr-FR', {
      hour: '2-digit',
      minute: '2-digit',
    });
    textEl.textContent = `Live · ${t}`;
  }
}

function updateRumBadge(status) {
  const el = document.getElementById('rumStatusBadge');
  if (!el) return;
  el.className = 'lozenge';
  if (status?.active) {
    el.classList.add('lozenge-ok');
    el.textContent = 'Actif';
  } else if (status?.enabled) {
    el.classList.add('lozenge-warn');
    el.textContent = 'Hors ligne';
  } else {
    el.classList.add('lozenge-neutral');
    el.textContent = 'Inactif';
  }
}

function syncMirroredBadges() {
  document.querySelectorAll('[data-badge-mirror]').forEach((el) => {
    const src = document.getElementById(el.dataset.badgeMirror);
    if (!src) return;
    const val = (src.textContent || '0').trim();
    el.textContent = val;
    el.dataset.empty = val === '0' || val === '' ? '1' : '0';
  });
  const srcDot = document.getElementById('navAgentDot');
  const mobileDot = document.getElementById('mobileMoreAgentDot');
  if (srcDot && mobileDot) {
    mobileDot.style.display = srcDot.style.display;
  }
}

function observeBadgeMirrors() {
  const targets = ['navPrCount', 'navIssueCount', 'navAgentCount', 'navPipelineCount', 'navAgentDot']
    .map((id) => document.getElementById(id))
    .filter(Boolean);
  const observer = new MutationObserver(syncMirroredBadges);
  targets.forEach((node) => {
    observer.observe(node, { childList: true, characterData: true, subtree: true, attributes: true });
  });
  syncMirroredBadges();
}

function drawerKey(drawer) {
  if (!drawer) return '';
  if (drawer.type === 'pr') return `pr:${drawer.owner}/${drawer.repo}#${drawer.number}`;
  if (drawer.type === 'issue') return `issue:${drawer.owner}/${drawer.repo}#${drawer.number}`;
  if (drawer.type === 'agent') return `agent:${drawer.jobId}`;
  return '';
}

let activeDrawerKey = '';

function applyRoute(route) {
  const target = VALID_VIEWS.includes(route?.view) ? route.view : 'prs';
  const normalized = {
    view: target,
    tab: route?.tab || null,
    drawer: route?.drawer || null,
    modal: route?.modal || null,
  };
  currentRoute = normalized;
  state.view = target;
  localStorage.setItem('active_view', target);
  document.title = routeTitle(normalized);
  trackRumView(target);

  document.querySelectorAll('.nav-btn, .mobile-nav-btn[data-view], .mobile-sheet-item[data-view]').forEach((btn) => {
    btn.classList.toggle('active', btn.dataset.view === target);
  });
  const moreBtn = document.getElementById('mobileMoreBtn');
  if (moreBtn) {
    moreBtn.classList.toggle('active', MORE_SHEET_VIEWS.has(target));
  }

  document.querySelectorAll('.view').forEach((sec) => {
    sec.classList.toggle('active', sec.id === `view-${target}`);
  });

  if (target === 'prs' && normalized.tab) setPrTab(normalized.tab);
  if (target === 'issues' && normalized.tab) setIssueTab(normalized.tab);
  if (target === 'pipelines' && normalized.tab) setPipelineTab(normalized.tab);

  if (target === 'issues' && !state.issues.length) {
    syncManager?.syncNow('issues', false);
  } else if (target === 'agents') {
    syncManager?.syncNow('agents', false);
  } else if (target === 'pipelines' && !state.pipelines.length) {
    syncManager?.syncNow('pipelines', false);
  } else if (target === 'quota' && !state.quota) {
    syncManager?.syncNow('quota', false);
  } else if (target === 'reports' && !state.reportData) {
    loadReports(state.reportDate);
  } else if (target === 'feature') {
    refreshFeatureView();
  }

  const nextDrawerKey = drawerKey(normalized.drawer);
  if (normalized.drawer) {
    if (nextDrawerKey !== activeDrawerKey || !isDrawerOpen()) {
      activeDrawerKey = nextDrawerKey;
      const d = normalized.drawer;
      if (d.type === 'pr') openPrByParams(d.owner, d.repo, d.number);
      else if (d.type === 'issue') openIssueByParams(d.owner, d.repo, d.number);
      else if (d.type === 'agent') openAgentByParams(d.jobId, d.jobId);
    }
  } else if (isDrawerOpen()) {
    activeDrawerKey = '';
    closeDrawer();
  } else {
    activeDrawerKey = '';
  }

  closeAllModals();
  if (normalized.modal) {
    const modalId = modalIdFromKey(normalized.modal);
    if (modalId) openModal(modalId);
  }

  syncManager?.reschedule();
}

function navigateTo(nextPartial, { replace = false } = {}) {
  const nextRoute = {
    view: nextPartial.view ?? currentRoute.view,
    tab: nextPartial.tab !== undefined ? nextPartial.tab : null,
    drawer: nextPartial.drawer !== undefined ? nextPartial.drawer : null,
    modal: nextPartial.modal !== undefined ? nextPartial.modal : null,
  };

  if (!replace && sameRoute(currentRoute, nextRoute)) {
    applyRoute(nextRoute);
    return;
  }

  const url = buildUrl(nextRoute);
  if (replace) {
    history.replaceState({ route: nextRoute, appNav: true, depth: navDepth }, '', url);
  } else {
    navDepth += 1;
    history.pushState({ route: nextRoute, appNav: true, depth: navDepth }, '', url);
  }
  applyRoute(nextRoute);
}

function dismissOverlay() {
  if ((currentRoute.drawer || currentRoute.modal) && navDepth > 0 && history.state?.appNav) {
    history.back();
    return;
  }
  if (currentRoute.drawer || currentRoute.modal) {
    navigateTo({ view: currentRoute.view, tab: currentRoute.tab, drawer: null, modal: null });
    return;
  }
  if (isDrawerOpen()) closeDrawer();
  if (hasOpenModal()) closeAllModals();
}

async function refreshActiveView(forceRefresh = true) {
  const btn = document.getElementById('refreshBtn');
  const label = btn?.querySelector('.btn-label');
  if (btn) {
    btn.disabled = true;
    btn.classList.add('is-loading');
  }
  if (label) label.textContent = 'Sync...';
  trackRumAction('refresh_view', { view: state.view });
  try {
    if (state.view === 'prs') {
      await syncManager.syncNow('prs', forceRefresh);
    } else if (state.view === 'issues') {
      await syncManager.syncNow('issues', forceRefresh);
    } else if (state.view === 'agents') {
      await syncManager.syncNow('agents', forceRefresh);
    } else if (state.view === 'pipelines') {
      await syncManager.syncNow('pipelines', forceRefresh);
    } else if (state.view === 'quota') {
      await syncManager.syncNow('quota', forceRefresh);
    } else if (state.view === 'reports') {
      await loadReports(state.reportDate);
    } else {
      await syncManager.syncNow('issues', forceRefresh);
      refreshFeatureView();
    }
  } finally {
    if (btn) {
      btn.disabled = false;
      btn.classList.remove('is-loading');
    }
    if (label) label.textContent = 'Actualiser';
  }
}

function bootstrap() {
  document.getElementById('ownerLabel').textContent = state.settings.owner;
  applyTheme(state.theme);
  observeBadgeMirrors();

  initOpenObserveRum({
    owner: state.settings.owner,
    onStatus: updateRumBadge,
  });

  syncManager = createSyncManager({
    getActiveView: () => state.view,
    loaders: {
      prs: (force) => loadPrs(force, { silent: !force }),
      issues: (force) => loadIssues(force, { silent: !force }),
      agents: (force) => loadAgents(force),
      pipelines: (force) => loadPipelines(force),
      quota: (force) => loadQuota(force),
    },
    onStatusChange: updateSyncBadge,
  });

  const configBtn = document.getElementById('configMenuBtn');
  const configMenu = document.getElementById('configMenu');
  const configBackdrop = document.getElementById('configBackdrop');
  const closeConfigMenu = () => {
    configMenu?.classList.remove('open');
    configBackdrop?.classList.remove('open');
    configBtn?.setAttribute('aria-expanded', 'false');
    configMenu?.setAttribute('aria-hidden', 'true');
    configBackdrop?.setAttribute('aria-hidden', 'true');
  };
  const toggleConfigMenu = (evt) => {
    evt?.stopPropagation();
    closeMoreSheet();
    const isOpen = configMenu.classList.toggle('open');
    configBackdrop?.classList.toggle('open', isOpen);
    configBtn?.setAttribute('aria-expanded', String(isOpen));
    configMenu?.setAttribute('aria-hidden', String(!isOpen));
    configBackdrop?.setAttribute('aria-hidden', String(!isOpen));
  };

  const moreBtn = document.getElementById('mobileMoreBtn');
  const moreSheet = document.getElementById('mobileMoreSheet');
  const moreBackdrop = document.getElementById('mobileMoreBackdrop');
  const closeMoreSheet = () => {
    moreSheet?.classList.remove('open');
    moreBackdrop?.classList.remove('open');
    moreBtn?.setAttribute('aria-expanded', 'false');
    moreSheet?.setAttribute('aria-hidden', 'true');
    moreBackdrop?.setAttribute('aria-hidden', 'true');
  };
  const toggleMoreSheet = (evt) => {
    evt?.stopPropagation();
    closeConfigMenu();
    const isOpen = moreSheet.classList.toggle('open');
    moreBackdrop?.classList.toggle('open', isOpen);
    moreBtn?.setAttribute('aria-expanded', String(isOpen));
    moreSheet?.setAttribute('aria-hidden', String(!isOpen));
    moreBackdrop?.setAttribute('aria-hidden', String(!isOpen));
  };

  initDrawer({
    onClose: () => dismissOverlay(),
  });
  initHomojiModal();
  initModals({
    onSettingsSaved: () => {
      syncManager.syncNow('prs', true);
      syncManager.syncNow('issues', true);
      if (state.view === 'pipelines') syncManager.syncNow('pipelines', true);
    },
    onOpenModal: (id) => {
      closeConfigMenu();
      closeMoreSheet();
      const key = modalKeyFromId(id);
      if (key) {
        navigateTo({
          view: currentRoute.view,
          tab: currentRoute.tab,
          drawer: currentRoute.drawer,
          modal: key,
        });
      } else {
        openModal(id);
      }
    },
    onCloseModal: () => dismissOverlay(),
  });

  initPrsView({
    onOpenPr: (owner, repo, number) =>
      navigateTo({
        view: 'prs',
        tab: state.prTab,
        drawer: { type: 'pr', owner, repo, number },
        modal: null,
      }),
    onTabChange: (tab) =>
      navigateTo({ view: 'prs', tab, drawer: null, modal: null }),
  });
  initIssuesView({
    onOpenIssue: (owner, repo, number) =>
      navigateTo({
        view: 'issues',
        tab: state.issueTab,
        drawer: { type: 'issue', owner, repo, number },
        modal: null,
      }),
    onTabChange: (tab) =>
      navigateTo({ view: 'issues', tab, drawer: null, modal: null }),
  });
  initAgentsView({
    onOpenAgent: (jobId) =>
      navigateTo({
        view: 'agents',
        tab: null,
        drawer: { type: 'agent', jobId },
        modal: null,
      }),
  });
  initPipelinesView({
    onTabChange: (tab) =>
      navigateTo({ view: 'pipelines', tab, drawer: null, modal: null }),
  });
  initQuotaView();
  initReportsView({
    onGoToAgents: () => {
      navigateTo({ view: 'agents', tab: null, drawer: null, modal: null });
    },
  });
  initFeatureView({
    onGoToIssues: () => {
      syncManager.syncNow('issues', true);
      navigateTo({ view: 'issues', tab: state.issueTab, drawer: null, modal: null });
    },
  });

  document.getElementById('brandHomeLink')?.addEventListener('click', (evt) => {
    evt.preventDefault();
    closeConfigMenu();
    closeMoreSheet();
    navigateTo({ view: 'prs', tab: null, drawer: null, modal: null });
  });

  document.querySelectorAll('.nav-btn, .mobile-nav-btn[data-view], .mobile-sheet-item[data-view]').forEach((btn) => {
    btn.addEventListener('click', () => {
      closeConfigMenu();
      closeMoreSheet();
      navigateTo({ view: btn.dataset.view, tab: null, drawer: null, modal: null });
    });
  });

  document.querySelectorAll('[data-theme-opt]').forEach((btn) => {
    btn.addEventListener('click', () => {
      applyTheme(btn.dataset.themeOpt);
      trackRumAction('change_theme', { theme: btn.dataset.themeOpt });
    });
  });

  document.getElementById('refreshBtn')?.addEventListener('click', () => refreshActiveView(true));
  configBtn?.addEventListener('click', toggleConfigMenu);
  document.getElementById('configMenuCloseBtn')?.addEventListener('click', closeConfigMenu);
  configBackdrop?.addEventListener('click', closeConfigMenu);

  moreBtn?.addEventListener('click', toggleMoreSheet);
  moreBackdrop?.addEventListener('click', closeMoreSheet);

  document.addEventListener('click', (evt) => {
    if (!evt.target.closest('#configWrap')) closeConfigMenu();
  });

  if (window.matchMedia) {
    window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => {
      if (state.theme === 'auto') applyTheme('auto');
    });
  }

  document.addEventListener('keydown', (evt) => {
    if (evt.key === 'Escape') {
      closeConfigMenu();
      closeMoreSheet();
      if (isDrawerOpen() || hasOpenModal()) {
        dismissOverlay();
      }
    }
  });

  window.addEventListener('popstate', (evt) => {
    const route =
      evt.state?.route ||
      parseLocation(window.location.pathname, window.location.search, window.location.hash, state.view);
    navDepth = evt.state?.depth ?? 0;
    applyRoute(route);
  });

  const initial = resolveInitialRoute();
  navigateTo(initial, { replace: true });
  syncAuthStatus();
  syncManager.syncNow('prs', false);
  syncManager.syncNow('issues', false);
  syncManager.syncNow('agents', false);
  syncManager.start();

  if ('serviceWorker' in navigator) {
    navigator.serviceWorker.register('/sw.js').catch(() => {});
  }
}

bootstrap();

async function syncAuthStatus() {
  try {
    const auth = await api.getAuthStatus();
    state.auth = auth;
    updateIssueCreationVisibility();
    renderAuthControls(auth);
  } catch (_) {
    // Keep UI functional if auth status endpoint is unavailable.
  }
}

function renderAuthControls(auth) {
  const container = document.querySelector('.topbar-right');
  if (!container) return;
  let slot = document.getElementById('authControlsSlot');
  if (!auth?.oauthEnabled) {
    if (slot) slot.remove();
    return;
  }
  if (!slot) {
    slot = document.createElement('div');
    slot.id = 'authControlsSlot';
    slot.style.display = 'inline-flex';
    slot.style.alignItems = 'center';
    slot.style.gap = '6px';
    container.insertBefore(slot, container.firstChild);
  }
  if (auth.authenticated && auth.user) {
    slot.innerHTML = '';
    const badge = document.createElement('span');
    badge.className = 'label-chip';
    badge.textContent = auth.user.login;
    badge.title = auth.user.email || auth.user.name || auth.user.login;
    const logoutBtn = document.createElement('button');
    logoutBtn.type = 'button';
    logoutBtn.className = 'btn';
    logoutBtn.textContent = 'Déconnexion';
    logoutBtn.addEventListener('click', async () => {
      try {
        await api.logout();
        window.location.reload();
      } catch (_) {}
    });
    slot.append(badge, logoutBtn);
  } else {
    slot.innerHTML = '';
    const loginLink = document.createElement('a');
    loginLink.href = '/api/auth/github/login';
    loginLink.className = 'btn btn-primary';
    loginLink.textContent = 'Connexion GitHub';
    slot.append(loginLink);
  }
}
