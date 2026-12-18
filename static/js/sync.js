/**
 * Frugal, Page-Visibility-aware async background synchronization loop.
 * - Uses chained setTimeout (never overlapping requests).
 * - Pauses completely when document.visibilityState !== 'visible'.
 * - Uses exponential backoff on errors (up to 120s).
 * - Relies on backend ETag conditional caching for low-cost frequent GitHub sync.
 */

const ACTIVE_INTERVAL_MS = {
  agents: 8_000,
  prs: 12_000,
  issues: 12_000,
  pipelines: 15_000,
  quota: 30_000,
};

const BG_BADGE_INTERVAL_MS = 45_000;
const MAX_BACKOFF_MS = 120_000;

export function createSyncManager({ getActiveView, loaders, onStatusChange }) {
  let activeTimer = null;
  let bgTimer = null;
  let stopped = false;
  let errorStreak = 0;

  const lastSyncAt = {
    prs: 0,
    issues: 0,
    agents: 0,
    pipelines: 0,
    quota: 0,
  };
  const inFlight = new Set();

  function isVisible() {
    return typeof document === 'undefined' || document.visibilityState === 'visible';
  }

  function isOnline() {
    return typeof navigator === 'undefined' || navigator.onLine !== false;
  }

  function clearTimers() {
    if (activeTimer) {
      clearTimeout(activeTimer);
      activeTimer = null;
    }
    if (bgTimer) {
      clearTimeout(bgTimer);
      bgTimer = null;
    }
  }

  async function runResource(name, force = false) {
    const loader = loaders[name];
    if (!loader || inFlight.has(name)) return;
    inFlight.add(name);
    onStatusChange?.({ syncing: true, lastOkAt: Math.max(...Object.values(lastSyncAt)) });
    try {
      await loader(force);
      lastSyncAt[name] = Date.now();
      errorStreak = 0;
    } catch {
      errorStreak = Math.min(errorStreak + 1, 5);
    } finally {
      inFlight.delete(name);
      onStatusChange?.({
        syncing: inFlight.size > 0,
        lastOkAt: Math.max(...Object.values(lastSyncAt)),
        errorStreak,
      });
    }
  }

  function nextActiveDelay() {
    const view = getActiveView();
    const base = ACTIVE_INTERVAL_MS[view] || 20_000;
    if (errorStreak === 0) return base;
    return Math.min(base * Math.pow(2, errorStreak), MAX_BACKOFF_MS);
  }

  function scheduleActive() {
    if (stopped || !isVisible()) return;
    if (activeTimer) clearTimeout(activeTimer);
    activeTimer = setTimeout(async () => {
      if (stopped || !isVisible()) return;
      if (isOnline()) {
        const view = getActiveView();
        if (loaders[view]) {
          await runResource(view, false);
        }
      }
      scheduleActive();
    }, nextActiveDelay());
  }

  function scheduleBackground() {
    if (stopped || !isVisible()) return;
    if (bgTimer) clearTimeout(bgTimer);
    bgTimer = setTimeout(async () => {
      if (stopped || !isVisible()) return;
      if (isOnline()) {
        const active = getActiveView();
        const now = Date.now();
        for (const key of ['prs', 'issues', 'agents']) {
          if (key !== active && now - lastSyncAt[key] >= BG_BADGE_INTERVAL_MS - 2_000) {
            await runResource(key, false);
          }
        }
      }
      scheduleBackground();
    }, BG_BADGE_INTERVAL_MS);
  }

  function handleVisibilityOrOnline() {
    if (stopped) return;
    if (!isVisible()) {
      clearTimers();
      return;
    }
    const view = getActiveView();
    const age = Date.now() - (lastSyncAt[view] || 0);
    if (isOnline() && loaders[view] && age >= 10_000) {
      runResource(view, false).finally(() => {
        scheduleActive();
        scheduleBackground();
      });
    } else {
      scheduleActive();
      scheduleBackground();
    }
  }

  return {
    start() {
      stopped = false;
      if (typeof document !== 'undefined') {
        document.addEventListener('visibilitychange', handleVisibilityOrOnline);
      }
      if (typeof window !== 'undefined') {
        window.addEventListener('online', handleVisibilityOrOnline);
      }
      scheduleActive();
      scheduleBackground();
    },
    stop() {
      stopped = true;
      clearTimers();
      if (typeof document !== 'undefined') {
        document.removeEventListener('visibilitychange', handleVisibilityOrOnline);
      }
      if (typeof window !== 'undefined') {
        window.removeEventListener('online', handleVisibilityOrOnline);
      }
    },
    markSynced(name) {
      if (name in lastSyncAt) lastSyncAt[name] = Date.now();
    },
    syncNow: runResource,
    reschedule() {
      if (isVisible() && !stopped) scheduleActive();
    },
  };
}
