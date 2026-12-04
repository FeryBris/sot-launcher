<script setup lang="ts">
import { computed } from 'vue';
import { PhPlay } from '@phosphor-icons/vue';
import {
  currentGamePath,
  goTo,
  pendingCount as computePendingCount,
  pendingUpdateCount as computePendingUpdateCount,
  playNow,
  store,
  syncNow,
  type AppPage,
} from '../store';

/*
 * The bar's status line is about the SoT addons (and what's being uploaded
 * right now). It used to have a "Sync" button next to Play - that installed
 * / updated the SoT addons, did nothing visible when they were already
 * current, and read like the Sync page (characters, roster). Now there's an
 * "Update addons" button only when there's something to update, and a
 * problem is one plain sentence with a link to the page that fixes it
 * (the details are there, not here).
 */
const pendingCount = computed(computePendingCount);
const pendingUpdateCount = computed(computePendingUpdateCount);

const canPlay = computed(() => !!currentGamePath() && pendingCount.value === 0 && !store.syncing);
const canUpdate = computed(() => !!currentGamePath() && !!store.manifest && !store.syncing);

async function play() {
  await playNow();
}

interface Status {
  text: string;
  tone: 'dim' | 'busy' | 'problem';
  /** Where the fix is, shown as an "Open ..." link. */
  page?: AppPage;
  pageLabel?: string;
}

const status = computed<Status>(() => {
  if (!currentGamePath()) {
    return { text: 'Choose your game folder first.', tone: 'problem', page: 'settings', pageLabel: 'Open Settings' };
  }
  if (store.syncing && store.syncProgress) {
    const p = store.syncProgress;
    return { text: `Updating SoT addons: ${p.item} (${p.current}/${p.total})`, tone: 'busy' };
  }
  if (store.syncing) return { text: 'Updating SoT addons…', tone: 'busy' };
  if (store.guildSyncing) {
    return {
      text:
        store.guildSyncData.length === 1
          ? `Uploading ${store.guildSyncData[0].name}…`
          : `Uploading ${store.guildSyncData.length} characters…`,
      tone: 'busy',
    };
  }
  if (store.guildRosterSyncing) return { text: 'Uploading the guild roster…', tone: 'busy' };
  if (store.manifestError) {
    return { text: "Couldn't reach the guild website.", tone: 'problem', page: 'addons', pageLabel: 'Open Addons' };
  }
  if (store.syncError) {
    return { text: "Some SoT addons couldn't be updated.", tone: 'problem', page: 'addons', pageLabel: 'Open Addons' };
  }
  if (pendingUpdateCount.value > 0) {
    return { text: `${pendingUpdateCount.value} SoT addon update(s) available.`, tone: 'dim' };
  }
  if (pendingCount.value > 0) return { text: 'Some SoT addons need to be turned off.', tone: 'dim' };
  return { text: 'SoT addons are up to date.', tone: 'dim' };
});
</script>

<template>
  <footer class="playbar">
    <div class="status">
      <div class="status-label" :class="status.tone">
        {{ status.text }}
        <button v-if="status.page" class="status-link" @click="goTo(status.page)">
          {{ status.pageLabel }}
        </button>
      </div>
      <div v-if="store.syncing" class="progress-track">
        <div
          class="progress-fill"
          :style="{
            width: store.syncProgress
              ? `${(store.syncProgress.current / Math.max(store.syncProgress.total, 1)) * 100}%`
              : '10%',
          }"
        />
      </div>
    </div>

    <div class="actions">
      <button v-if="pendingCount > 0" class="sync-btn" :disabled="!canUpdate" @click="syncNow">
        {{ pendingUpdateCount > 0 ? `Update addons (${pendingUpdateCount})` : 'Apply addon changes' }}
      </button>
      <button class="play-btn" :disabled="!canPlay" @click="play">
        Play
        <PhPlay :size="16" weight="duotone" />
      </button>
    </div>
  </footer>
</template>
<style scoped>
.playbar {
  position: fixed;
  left: 0;
  right: 0;
  bottom: 0;
  height: 64px;
  background: var(--bg-elevated);
  border-top: 1px solid var(--border);
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 20px;
  gap: 16px;
}

.status {
  flex: 1;
  min-width: 0;
}

.status-label {
  font-size: 12px;
  color: var(--text-dim);
}

.status-label.busy {
  color: var(--text);
}

.status-label.problem {
  color: var(--danger);
}

.status-link {
  background: none;
  border: none;
  padding: 0;
  margin-left: 6px;
  color: var(--accent-strong);
  font-size: 12px;
  text-decoration: underline;
  cursor: pointer;
}

.progress-track {
  margin-top: 6px;
  height: 4px;
  width: 240px;
  max-width: 100%;
  background: var(--bg-panel);
  border-radius: 2px;
  overflow: hidden;
}

.progress-fill {
  height: 100%;
  background: var(--accent);
  transition: width 0.2s ease;
}

.actions {
  display: flex;
  gap: 10px;
  flex-shrink: 0;
}

.sync-btn {
  background: var(--bg-panel);
  border: 1px solid var(--border);
  color: var(--text);
  border-radius: var(--radius);
  padding: 10px 16px;
  font-size: 13px;
  font-weight: 500;
}

.sync-btn:disabled {
  opacity: 0.5;
  cursor: default;
}

.play-btn {
  background: linear-gradient(135deg, var(--accent-strong), var(--accent));
  color: #062028;
  border: none;
  border-radius: var(--radius);
  padding: 10px 28px;
  font-size: 14px;
  font-weight: 700;
  letter-spacing: 0.02em;
  display: flex;
  align-items: center;
  gap: 8px;
}

.play-btn:disabled {
  opacity: 0.4;
  cursor: default;
}
</style>
