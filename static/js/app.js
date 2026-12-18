import { closeDrawer, initDrawer, isDrawerOpen } from './components/drawer.js';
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
import { resolveInitialRoute, state } from './state.js';
import { createSyncManager } from './sync.js';
import { initAgentsView, loadAgents, openAgentByParams } from './views/agents.js';
import { initFeatureView, refreshFeatureView } from './views/feature.js';
import { initIssuesView, loadIssues, openIssueByParams, setIssueTab } from './views/issues.js';
import { initPipelinesView, loadPipelines, setPipelineTab } from './views/pipelines.js';
import { initPrsView, loadPrs, openPrByParams, setPrTab } from './views/prs.js';
import { initQuotaView, loadQuota } from './views/quota.js';
import { initReportsView, loadReports } from './views/reports.js';

let currentRoute = resolveInitialRoute();
let navDepth = 0;
let syncManager = null;

function applyTheme(pref) {
  state.theme = pref;
  localStorage.setItem('theme_pref', pref);
  const prefersDark = window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches;
  const isDark = pref === 'dark' || (pref === 'auto' && prefersDark);
  document.documentElement.setAttribute('data-theme', isDark ? 'dark' : 'light');
  const btn = document.getElementById('themeToggleBtn');
  if (btn) {
    btn.textContent = pref === 'dark' ? '🌙 Sombre' : pref === 'light' ? '☀️ Clair' : '🖥️ Auto';
  }
}

function cycleTheme() {
  const order = ['auto', 'dark', 'light'];
  const next = order[(order.indexOf(state.theme) + 1) % order.length];
  applyTheme(next);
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
      second: '2-digit',
    });
    textEl.textContent = `Live · ${t}`;
  }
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

  document.querySelectorAll('.nav-btn').forEach((btn) => {
    btn.classList.toggle('active', btn.dataset.view === target);
  });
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
  btn.disabled = true;
  btn.textContent = 'Chargement...';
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
    btn.disabled = false;
    btn.textContent = 'Actualiser';
  }
}

function bootstrap() {
  document.getElementById('ownerLabel').textContent = state.settings.owner;
  applyTheme(state.theme);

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

  initDrawer({
    onClose: () => dismissOverlay(),
  });
  initModals({
    onSettingsSaved: () => {
      syncManager.syncNow('prs', true);
      syncManager.syncNow('issues', true);
      if (state.view === 'pipelines') syncManager.syncNow('pipelines', true);
    },
    onOpenModal: (id) => {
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

  document.querySelectorAll('.nav-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      navigateTo({ view: btn.dataset.view, tab: null, drawer: null, modal: null });
    });
  });

  document.getElementById('themeToggleBtn').addEventListener('click', cycleTheme);
  document.getElementById('refreshBtn').addEventListener('click', () => refreshActiveView(true));

  const ecoBtn = document.getElementById('ecoMenuBtn');
  const ecoMenu = document.getElementById('ecoMenu');
  const closeEco = () => {
    ecoMenu?.classList.remove('open');
    ecoBtn?.setAttribute('aria-expanded', 'false');
    ecoMenu?.setAttribute('aria-hidden', 'true');
  };
  ecoBtn?.addEventListener('click', (evt) => {
    evt.stopPropagation();
    const isOpen = ecoMenu.classList.toggle('open');
    ecoBtn.setAttribute('aria-expanded', String(isOpen));
    ecoMenu.setAttribute('aria-hidden', String(!isOpen));
  });
  document.addEventListener('click', (evt) => {
    if (!evt.target.closest('#ecoWrap')) closeEco();
  });

  if (window.matchMedia) {
    window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => {
      if (state.theme === 'auto') applyTheme('auto');
    });
  }

  document.addEventListener('keydown', (evt) => {
    if (evt.key === 'Escape') {
      closeEco();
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
  syncManager.syncNow('prs', false);
  syncManager.syncNow('issues', false);
  syncManager.syncNow('agents', false);
  syncManager.start();

  if ('serviceWorker' in navigator) {
    navigator.serviceWorker.register('/sw.js').catch(() => {});
  }
}

bootstrap();
