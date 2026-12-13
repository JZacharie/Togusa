import { closeDrawer, initDrawer } from './components/drawer.js';
import { closeAllModals, initModals } from './components/modals.js';
import { VALID_VIEWS, resolveInitialView, state } from './state.js';
import { initAgentsView, loadAgents, startAgentsPolling } from './views/agents.js';
import { initFeatureView, refreshFeatureView } from './views/feature.js';
import { initIssuesView, loadIssues } from './views/issues.js';
import { initPipelinesView, loadPipelines } from './views/pipelines.js';
import { initPrsView, loadPrs } from './views/prs.js';
import { initQuotaView, loadQuota } from './views/quota.js';
import { initReportsView, loadReports } from './views/reports.js';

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

function switchView(view, { updateHash = true, triggerLoad = true } = {}) {
  const target = VALID_VIEWS.includes(view) ? view : 'prs';
  state.view = target;
  localStorage.setItem('active_view', target);
  if (updateHash && window.location.hash !== `#${target}`) {
    history.replaceState(null, '', `#${target}`);
  }
  document.querySelectorAll('.nav-btn').forEach((btn) => {
    btn.classList.toggle('active', btn.dataset.view === target);
  });
  document.querySelectorAll('.view').forEach((sec) => {
    sec.classList.toggle('active', sec.id === `view-${target}`);
  });
  if (triggerLoad) {
    if (target === 'issues' && !state.issues.length) {
      loadIssues(false);
    } else if (target === 'agents') {
      loadAgents(false);
    } else if (target === 'pipelines' && !state.pipelines.length) {
      loadPipelines(false);
    } else if (target === 'quota' && !state.quota) {
      loadQuota(false);
    } else if (target === 'reports' && !state.reportData) {
      loadReports(state.reportDate);
    } else if (target === 'feature') {
      refreshFeatureView();
    }
  }
}

async function refreshActiveView(forceRefresh = true) {
  const btn = document.getElementById('refreshBtn');
  btn.disabled = true;
  btn.textContent = 'Chargement...';
  try {
    if (state.view === 'prs') {
      await loadPrs(forceRefresh);
    } else if (state.view === 'issues') {
      await loadIssues(forceRefresh);
    } else if (state.view === 'agents') {
      await loadAgents(forceRefresh);
    } else if (state.view === 'pipelines') {
      await loadPipelines(forceRefresh);
    } else if (state.view === 'quota') {
      await loadQuota(forceRefresh);
    } else if (state.view === 'reports') {
      await loadReports(state.reportDate);
    } else {
      await loadIssues(forceRefresh);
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

  initDrawer();
  initModals({
    onSettingsSaved: () => {
      loadPrs(true);
      loadIssues(true);
      if (state.view === 'pipelines') loadPipelines(true);
    },
  });
  initPrsView();
  initIssuesView();
  initAgentsView();
  initPipelinesView();
  initQuotaView();
  initReportsView({
    onGoToAgents: () => {
      loadAgents(false);
      switchView('agents');
    },
  });
  initFeatureView({
    onGoToIssues: () => {
      loadIssues(true);
      switchView('issues');
    },
  });

  document.querySelectorAll('.nav-btn').forEach((btn) => {
    btn.addEventListener('click', () => switchView(btn.dataset.view));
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
      closeDrawer();
      closeAllModals();
    }
  });

  window.addEventListener('hashchange', () => {
    const hash = window.location.hash.replace(/^#/, '').trim();
    if (VALID_VIEWS.includes(hash) && hash !== state.view) {
      switchView(hash, { updateHash: false });
    }
  });

  const initialView = resolveInitialView();
  switchView(initialView, { updateHash: true, triggerLoad: !['prs', 'issues', 'agents'].includes(initialView) });
  loadPrs(false);
  loadIssues(false);
  loadAgents(false);
  startAgentsPolling();

  if ('serviceWorker' in navigator) {
    navigator.serviceWorker.register('/sw.js').catch(() => {});
  }
}

bootstrap();
