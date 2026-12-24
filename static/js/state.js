import { VALID_VIEWS, parseLocation } from './router.js';

export { VALID_VIEWS };

export function resolveInitialRoute() {
  const saved = localStorage.getItem('active_view') || 'prs';
  return parseLocation(window.location.pathname, window.location.search, window.location.hash, saved);
}

export function resolveInitialView() {
  return resolveInitialRoute().view;
}

export const state = {
  view: resolveInitialView(),
  prs: [],
  issues: [],
  agents: [],
  recentAgents: [],
  agentsError: '',
  pipelines: [],
  quota: null,
  quotaOverview: null,
  harnesses: [],
  secrets: [],
  reportData: null,
  reportDate: '',
  reportLang: localStorage.getItem('report_lang') || 'fr',
  theme: localStorage.getItem('theme_pref') || 'auto',
  prTab: localStorage.getItem('pr_tab') || 'all',
  prSearch: '',
  prRepo: '',
  prSort: 'updated',
  prTags: new Set(),
  prTagMode: 'AND',
  selectedPrs: new Set(),

  issueTab: localStorage.getItem('issue_tab') || 'ready',
  issueSearch: '',
  issueRepo: '',
  issueTags: new Set(),
  issueTagMode: 'AND',

  pipelineTab: localStorage.getItem('pipeline_tab') || 'all',
  pipelineRepo: '',
  pipelineSearch: '',

  settings: {
    owner: localStorage.getItem('pr_owner') || 'JZacharie',
    mergeMethod: localStorage.getItem('pr_merge_method') || 'squash',
    agent: localStorage.getItem('amaraki_agent') || 'agent-ishikawa',
    harness: localStorage.getItem('togusa_harness') || '',
    model: localStorage.getItem('togusa_model') || '',
    token: localStorage.getItem('pr_gh_token') || '',
  },
};

export function saveSettings(next) {
  state.settings = { ...state.settings, ...next };
  localStorage.setItem('pr_owner', state.settings.owner);
  localStorage.setItem('pr_merge_method', state.settings.mergeMethod);
  localStorage.setItem('amaraki_agent', state.settings.agent);
  localStorage.setItem('togusa_harness', state.settings.harness || '');
  localStorage.setItem('togusa_model', state.settings.model || '');
  if (state.settings.token) {
    localStorage.setItem('pr_gh_token', state.settings.token);
  } else {
    localStorage.removeItem('pr_gh_token');
  }
}

export function loadFeatureHistory() {
  try {
    return JSON.parse(localStorage.getItem('amaraki_feature_history') || '[]');
  } catch {
    return [];
  }
}

export function pushFeatureHistory(entry) {
  const list = loadFeatureHistory();
  list.unshift(entry);
  localStorage.setItem('amaraki_feature_history', JSON.stringify(list.slice(0, 20)));
}
