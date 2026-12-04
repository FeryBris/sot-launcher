<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue';
import { GAME_NAMES, signInWithDiscord, store, syncCharactersNow, syncRosterNow } from '../store';
import SyncLogsDialog from '../components/SyncLogsDialog.vue';

// Everything SoT Companion reads from the guild addons' SavedVariables and
// uploads to the website, with its state. Step 2 of the companion rework
// turns this into one tab per addon (docs/FOREVER_PLAN.md, Launcher).

const showSyncLogs = ref(false);
const gameName = computed(() => GAME_NAMES[store.settings.activeClient]);

// Re-render "5 min ago" labels once a minute.
const now = ref(Date.now());
let timer: ReturnType<typeof setInterval> | undefined;
onMounted(() => (timer = setInterval(() => (now.value = Date.now()), 60_000)));
onUnmounted(() => clearInterval(timer));

function ago(ms: number | null): string {
  if (!ms) return 'not yet';
  const minutes = Math.floor((now.value - ms) / 60_000);
  if (minutes < 1) return 'just now';
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  return new Date(ms).toLocaleString();
}

const rosterMembers = computed(() => store.guildRoster?.members.length ?? 0);
</script>

<template>
  <div class="sync page">
    <h1>Sync</h1>
    <p class="intro">
      SoT Companion reads the guild addons' saved data from your {{ gameName }} folder and uploads it
      to the guild website automatically whenever it changes — usually when you log in or out.
    </p>

    <section v-if="!store.settings.discordSignedIn" class="field">
      <label>Not signed in</label>
      <p class="hint">Nothing is uploaded until you sign in with Discord.</p>
      <div class="row">
        <button class="btn accent" @click="signInWithDiscord">Sign in with Discord</button>
      </div>
    </section>

    <section class="field">
      <label>Characters — SoTCharacterSync</label>
      <div class="status">
        <span v-if="store.guildSyncing" class="state busy">Uploading…</span>
        <span v-else-if="store.guildSyncError" class="state failed">Upload failed</span>
        <span v-else-if="store.guildLastSyncedAt" class="state done">Uploaded</span>
        <span v-else class="state idle">Waiting</span>
        <span class="detail">
          {{ store.guildSyncData.length }} character(s) found · last upload
          {{ ago(store.guildLastSyncedAt) }}
        </span>
        <button
          v-if="store.settings.discordSignedIn && !store.guildSyncing && (store.guildSyncError || !store.guildLastSyncedAt)"
          class="btn sync-btn"
          @click="syncCharactersNow"
        >
          {{ store.guildSyncError ? 'Retry' : 'Sync now' }}
        </button>
      </div>
      <p v-if="store.guildSyncError" class="hint error">{{ store.guildSyncError }}</p>
      <p v-else-if="!store.guildSyncData.length" class="hint">
        No character data yet — log in to a guild character with SoTCharacterSync enabled.
      </p>
    </section>

    <section class="field">
      <label>Guild roster — SoTGuildSync</label>
      <div class="status">
        <span v-if="store.guildRosterSyncing" class="state busy">Uploading…</span>
        <span v-else-if="store.guildRosterSyncError" class="state failed">Upload failed</span>
        <span v-else-if="store.guildRosterLastSyncedAt" class="state done">Uploaded</span>
        <span v-else class="state idle">Waiting</span>
        <span class="detail">
          {{ rosterMembers }} member(s) found · last upload {{ ago(store.guildRosterLastSyncedAt) }}
        </span>
        <button
          v-if="store.settings.discordSignedIn && !store.guildRosterSyncing && (store.guildRosterSyncError || !store.guildRosterLastSyncedAt)"
          class="btn sync-btn"
          @click="syncRosterNow"
        >
          {{ store.guildRosterSyncError ? 'Retry' : 'Sync now' }}
        </button>
      </div>
      <p v-if="store.guildRosterSyncError" class="hint error">{{ store.guildRosterSyncError }}</p>
      <p v-else-if="store.guildRosterReadError" class="hint error">{{ store.guildRosterReadError }}</p>
      <p class="hint">
        Only the guild master's roster is uploaded — the website accepts it from them alone.
      </p>
    </section>

    <section class="field">
      <label>History</label>
      <div class="row">
        <button class="btn" @click="showSyncLogs = true">View Sync Logs</button>
      </div>
      <p class="hint">Every upload attempt, including the ones that failed and why.</p>
    </section>

    <SyncLogsDialog v-if="showSyncLogs" @close="showSyncLogs = false" />
  </div>
</template>

<style scoped>
.intro {
  margin: -12px 0 22px;
  font-size: 13px;
  color: var(--text-dim);
  line-height: 1.5;
}

.status {
  display: flex;
  align-items: center;
  gap: 10px;
  background: var(--bg-panel);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 10px 12px;
}

.state {
  font-size: 11px;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  padding: 2px 8px;
  border-radius: 999px;
  border: 1px solid currentColor;
  flex-shrink: 0;
}

.state.done {
  color: var(--success);
}

.state.failed {
  color: var(--danger);
}

.state.busy {
  color: var(--accent-strong);
}

.state.idle {
  color: var(--text-dim);
}

.detail {
  font-size: 13px;
  color: var(--text);
}

/* Pushed to the right end of the status row. */
.sync-btn {
  margin-left: auto;
  padding: 6px 12px;
}
</style>
