import { saveSettings, state } from '../state.js';
import { showToast } from './toast.js';

export function openModal(id) {
  const el = document.getElementById(id);
  if (!el) return;
  el.classList.add('open');
  el.setAttribute('aria-hidden', 'false');
}

export function closeModal(id) {
  const el = document.getElementById(id);
  if (!el) return;
  el.classList.remove('open');
  el.setAttribute('aria-hidden', 'true');
}

export function closeAllModals() {
  document.querySelectorAll('.modal-backdrop.open').forEach((el) => {
    el.classList.remove('open');
    el.setAttribute('aria-hidden', 'true');
  });
}

export function hasOpenModal() {
  return document.querySelectorAll('.modal-backdrop.open').length > 0;
}

export function initModals({ onSettingsSaved, onOpenModal, onCloseModal }) {
  document.getElementById('connectUrlBox').textContent = `${location.origin}/atlassian-connect.json`;
  syncSettingsForm();

  const requestOpen = (id) => {
    if (onOpenModal) onOpenModal(id);
    else openModal(id);
  };
  const requestClose = (id) => {
    if (onCloseModal) onCloseModal(id);
    else closeModal(id);
  };

  document.getElementById('jiraModalBtn').addEventListener('click', () => requestOpen('jiraModal'));
  document.getElementById('settingsModalBtn').addEventListener('click', () => {
    syncSettingsForm();
    requestOpen('settingsModal');
  });

  document.querySelectorAll('[data-close-modal]').forEach((btn) => {
    btn.addEventListener('click', () => requestClose(btn.dataset.closeModal));
  });

  document.querySelectorAll('.modal-backdrop').forEach((backdrop) => {
    backdrop.addEventListener('click', (evt) => {
      if (evt.target === backdrop) requestClose(backdrop.id);
    });
  });

  document.getElementById('saveSettingsBtn').addEventListener('click', () => {
    saveSettings({
      owner: document.getElementById('cfgOwner').value.trim() || 'JZacharie',
      mergeMethod: document.getElementById('cfgMergeMethod').value,
      agent: document.getElementById('cfgAgent').value,
      harness: document.getElementById('cfgHarness')?.value || '',
      model: document.getElementById('cfgModel')?.value.trim() || '',
      token: document.getElementById('cfgToken').value.trim(),
    });
    document.getElementById('ownerLabel').textContent = state.settings.owner;
    requestClose('settingsModal');
    showToast('Réglages enregistrés', 'success');
    onSettingsSaved();
  });
}

function syncSettingsForm() {
  document.getElementById('cfgOwner').value = state.settings.owner;
  document.getElementById('cfgMergeMethod').value = state.settings.mergeMethod;
  document.getElementById('cfgAgent').value = state.settings.agent;
  if (document.getElementById('cfgHarness')) {
    document.getElementById('cfgHarness').value = state.settings.harness || '';
  }
  if (document.getElementById('cfgModel')) {
    document.getElementById('cfgModel').value = state.settings.model || '';
  }
  document.getElementById('cfgToken').value = state.settings.token;
}
