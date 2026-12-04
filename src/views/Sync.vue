<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue';
import {
  GAME_NAMES,
  askToSignIn,
  goTo,
  sotAddonStatus,
  store,
  syncCharactersNow,
  syncRosterNow,
  withSignIn,
} from '../store';
import SyncLogsDialog from '../components/SyncLogsDialog.vue';
import PageHelp from '../components/PageHelp.vue';
import { legacyByAccount } from '../legacy';

// Everything SoT Companion reads from the guild addons' SavedVariables and
// uploads to the website: one tab per addon, each with its upload state and
// what the addon has saved (docs/FOREVER_PLAN.md, Launcher, step 2).

type SyncTab = 'characters' | 'roster';

// A tab only for an addon this PC actually has (installed, or data it has
// already saved): SoTGuildSync is the guild master's, so most members never
// see the roster tab.
const hasCharacterAddon = computed(
  () => sotAddonStatus('SoTCharacterSync') === 'installed' || store.guildSyncData.length > 0
);
const hasRosterAddon = computed(
  () => sotAddonStatus('SoTGuildSync') === 'installed' || (store.guildRoster?.members.length ?? 0) > 0
);
const visibleTabs = computed<SyncTab[]>(() => [
  ...(hasCharacterAddon.value ? (['characters'] as const) : []),
  ...(hasRosterAddon.value ? (['roster'] as const) : []),
]);

const selectedTab = ref<SyncTab>('characters');
// The selected tab, or the first one there is when it went away.
const tab = computed<SyncTab | null>(() =>
  visibleTabs.value.includes(selectedTab.value) ? selectedTab.value : (visibleTabs.value[0] ?? null)
);
const showSyncLogs = ref(false);
const gameName = computed(() => GAME_NAMES[store.settings.activeClient]);
const isForever = computed(() => store.settings.activeClient === 'forever');

// Re-render "5 min ago" labels once a minute.
const now = ref(Date.now());
let timer: ReturnType<typeof setInterval> | undefined;
onMounted(() => (timer = setInterval(() => (now.value = Date.now()), 60_000)));
onUnmounted(() => clearInterval(timer));

function ago(ms: number | null | undefined): string {
  if (!ms) return 'not yet';
  const minutes = Math.floor((now.value - ms) / 60_000);
  if (minutes < 1) return 'just now';
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  return new Date(ms).toLocaleString();
}

/** The addons save Lua time() - seconds, not milliseconds. */
function savedAgo(seconds: number | null | undefined): string {
  return seconds ? ago(seconds * 1000) : 'unknown';
}

const characters = computed(() =>
  [...store.guildSyncData].sort((a, b) => (b.level ?? 0) - (a.level ?? 0) || a.name.localeCompare(b.name))
);
const showAccounts = computed(() => new Set(store.guildSyncData.map((c) => c.account)).size > 1);
// Forever: one Legacy line per WoW account (legacy.ts), not a column.
const accountLegacies = computed(() => (isForever.value ? legacyByAccount(store.guildSyncData) : []));

const roster = computed(() => store.guildRoster);
const rosterOnline = computed(() => roster.value?.members.filter((m) => m.isOnline).length ?? 0);
</script>

<template>
  <div class="sync page">
    <div class="page-title">
      <h1>Sync</h1>
      <PageHelp title="Sync">
        <h3>What it does</h3>
        <p>
          SoT Companion reads what the SoT addons saved in your {{ gameName }} folder and uploads
          it to the guild website on its own whenever it changes, usually when you log in or out
          of a character. You don't need to do anything; <strong>Sync now</strong> uploads
          straight away.
        </p>
        <h3>Characters (SoTCharacterSync)</h3>
        <p>
          Every guild character you play on this PC: level, class, rank and gear. The table shows
          what the addon saved last; the status line shows when it last reached the website.
        </p>
        <h3>Guild roster (SoTGuildSync)</h3>
        <p>
          Only the guild master's roster is uploaded; the website accepts it from them alone, so
          most members don't have this tab. Raid roles and talent trees come from members' public
          notes ("tank", "heal", "prot", "resto", …).
        </p>
        <h3>Sync logs</h3>
        <p>Every upload attempt, including the ones that failed and why.</p>
        <p>You need to be signed in with Discord; nothing is uploaded before that.</p>
      </PageHelp>
    </div>

    <section v-if="!store.settings.discordSignedIn" class="field">
      <label>Not signed in</label>
      <p class="hint">Nothing is uploaded until you sign in with Discord.</p>
      <div class="row">
        <button
          class="btn accent"
          @click="askToSignIn('Sign in with Discord so your characters and the guild roster reach the website.')"
        >
          Sign in with Discord
        </button>
      </div>
    </section>

    <!-- Neither sync addon on this PC: nothing to show but the way to get them. -->
    <div v-if="!tab" class="empty">
      <p>
        No SoT sync addon is installed in your {{ gameName }} folder yet. SoTCharacterSync uploads
        your characters; the guild master also uses SoTGuildSync for the roster.
      </p>
      <button class="btn accent" @click="goTo('addons')">Install SoT addons</button>
    </div>

    <div v-else class="tabs" role="tablist">
      <button
        v-if="hasCharacterAddon"
        class="tab"
        :class="{ active: tab === 'characters' }"
        role="tab"
        :aria-selected="tab === 'characters'"
        @click="selectedTab = 'characters'"
      >
        Characters
        <span class="tab-addon">SoTCharacterSync</span>
      </button>
      <button
        v-if="hasRosterAddon"
        class="tab"
        :class="{ active: tab === 'roster' }"
        role="tab"
        :aria-selected="tab === 'roster'"
        @click="selectedTab = 'roster'"
      >
        Guild roster
        <span class="tab-addon">SoTGuildSync</span>
      </button>
    </div>

    <!-- Characters: SoTCharacterSync -->
    <div v-if="tab === 'characters'" class="tab-panel">
      <div class="status">
        <span v-if="store.guildSyncing" class="state busy">Uploading…</span>
        <span v-else-if="store.guildSyncError" class="state failed">Upload failed</span>
        <span v-else-if="store.guildLastSyncedAt" class="state done">Uploaded</span>
        <span v-else class="state idle">Waiting</span>
        <span class="detail">
          {{ store.guildSyncData.length }} character(s) · last upload {{ ago(store.guildLastSyncedAt) }}
        </span>
        <button
          :disabled="store.guildSyncing"
          class="btn sync-btn"
          @click="withSignIn('Sign in with Discord to upload your characters.', syncCharactersNow)"
        >
          {{ store.guildSyncError ? 'Retry' : 'Sync now' }}
        </button>
      </div>
      <p v-if="store.guildSyncError" class="hint error">{{ store.guildSyncError }}</p>

      <p v-if="!characters.length" class="empty">
        No character data yet — log in to a guild character with SoTCharacterSync enabled. Each
        character you play on this PC appears here.
      </p>
      <!-- Legacy is per WoW account: one line each, not a column per character. -->
      <div v-if="characters.length && accountLegacies.length" class="legacy-lines">
        <p v-for="legacy in accountLegacies" :key="legacy.account" class="legacy-line">
          <span v-if="accountLegacies.length > 1" class="dim">{{ legacy.label }}: </span>
          Legacy: <strong>{{ legacy.points ?? '—' }}</strong> points
          <template v-if="legacy.trackLevel !== null">
            · Track {{ legacy.trackLevel }} / {{ legacy.trackMax ?? '?' }}</template>
          <template v-if="legacy.completed !== null">
            · {{ legacy.completed }} / {{ legacy.total ?? '?' }} achievements</template>
        </p>
      </div>
      <table v-if="characters.length" class="table">
        <thead>
          <tr>
            <th>Character</th>
            <th class="num">Level</th>
            <th>Class</th>
            <th>Guild rank</th>
            <th v-if="isForever" class="num">Item level</th>
            <th v-if="isForever" class="num">Honor rank</th>
            <th v-if="isForever" class="num" title="Completed quests">Quests</th>
            <th v-if="showAccounts">Account</th>
            <th>Saved by the addon</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="c in characters" :key="`${c.account}:${c.name}`">
            <td class="name">{{ c.name }}</td>
            <td class="num">{{ c.level }}</td>
            <td>{{ c.class }}</td>
            <td>{{ c.guildRank ?? '—' }}</td>
            <td v-if="isForever" class="num">{{ c.averageItemLevel ?? '—' }}</td>
            <td v-if="isForever" class="num">
              {{ c.pvp?.rank != null ? `${c.pvp.rank} / ${c.pvp.rankMax ?? 14}` : '—' }}
            </td>
            <td v-if="isForever" class="num">{{ c.quests?.completed?.length ?? '—' }}</td>
            <td v-if="showAccounts">{{ c.account }}</td>
            <td class="dim">{{ savedAgo(c.updatedAt) }}</td>
          </tr>
        </tbody>
      </table>
    </div>

    <!-- Guild roster: SoTGuildSync -->
    <div v-else-if="tab === 'roster'" class="tab-panel">
      <div class="status">
        <span v-if="store.guildRosterSyncing" class="state busy">Uploading…</span>
        <span v-else-if="store.guildRosterSyncError" class="state failed">Upload failed</span>
        <span v-else-if="store.guildRosterLastSyncedAt" class="state done">Uploaded</span>
        <span v-else class="state idle">Waiting</span>
        <!-- No roster on this PC: only the guild master's client saves one,
             so for everyone else there's nothing to do here. -->
        <span v-if="!roster || !roster.members.length" class="detail">
          Waiting for the guild master's upload
        </span>
        <span v-else class="detail">
          {{ roster.members.length }} member(s) · last upload
          {{ ago(store.guildRosterLastSyncedAt) }}
        </span>
        <button
          :disabled="store.guildRosterSyncing"
          class="btn sync-btn"
          @click="withSignIn('Sign in with Discord to upload the guild roster.', syncRosterNow)"
        >
          {{
            !roster || !roster.members.length
              ? 'Check again'
              : store.guildRosterSyncError
                ? 'Retry'
                : 'Sync now'
          }}
        </button>
      </div>
      <p v-if="store.guildRosterSyncError" class="hint error">{{ store.guildRosterSyncError }}</p>
      <p v-else-if="store.guildRosterReadError" class="hint error">{{ store.guildRosterReadError }}</p>

      <p v-if="!roster || !roster.members.length" class="empty">
        No guild roster yet. SoTGuildSync saves the roster only on the guild master's client — log in
        as the guild master with the addon enabled.
      </p>
      <dl v-else class="facts">
        <dt>Guild</dt>
        <dd>{{ roster.guildName ?? '—' }}<span v-if="roster.realm" class="dim"> · {{ roster.realm }}</span></dd>
        <dt>Members</dt>
        <dd>{{ roster.members.length }} <span class="dim">({{ rosterOnline }} online when saved)</span></dd>
        <dt>Saved by the addon</dt>
        <dd>{{ savedAgo(roster.updatedAt) }}</dd>
      </dl>
    </div>

    <section class="field history">
      <label>History</label>
      <div class="row">
        <button class="btn" @click="showSyncLogs = true">View Sync Logs</button>
      </div>
    </section>

    <SyncLogsDialog v-if="showSyncLogs" @close="showSyncLogs = false" />
  </div>
</template>

<style scoped>

.intro {
  margin: -12px 0 18px;
  font-size: 13px;
  color: var(--text-dim);
  line-height: 1.5;
}

.tabs {
  display: flex;
  gap: 4px;
  border-bottom: 1px solid var(--border);
  margin-bottom: 14px;
}

.tab {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 2px;
  background: transparent;
  border: none;
  border-bottom: 2px solid transparent;
  color: var(--text-dim);
  padding: 8px 14px;
  font-size: 13px;
  font-weight: 600;
  margin-bottom: -1px;
}

.tab:hover {
  color: var(--text);
}

.tab.active {
  color: var(--text);
  border-bottom-color: var(--accent);
}

.tab-addon {
  font-size: 10px;
  font-weight: 500;
  color: var(--text-dim);
  letter-spacing: 0.02em;
}

.tab-panel {
  display: grid;
  gap: 10px;
  margin-bottom: 26px;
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

.empty p {
  margin: 0 0 10px;
}

.legacy-lines {
  margin-bottom: 10px;
}

.legacy-line {
  font-size: 13px;
  margin: 0 0 4px;
}

.empty {
  margin: 4px 0 0;
  font-size: 13px;
  color: var(--text-dim);
  line-height: 1.5;
}

.table {
  width: 100%;
  border-collapse: collapse;
  font-size: 13px;
}

.table th {
  text-align: left;
  font-size: 11px;
  font-weight: 600;
  color: var(--text-dim);
  text-transform: uppercase;
  letter-spacing: 0.04em;
  padding: 6px 8px;
  border-bottom: 1px solid var(--border);
}

.table td {
  padding: 7px 8px;
  border-bottom: 1px solid color-mix(in srgb, var(--border) 60%, transparent);
}

.table .num {
  text-align: right;
  font-variant-numeric: tabular-nums;
}

.table .name {
  font-weight: 600;
}

.dim {
  color: var(--text-dim);
}

.facts {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: 6px 16px;
  margin: 4px 0 0;
  font-size: 13px;
}

.facts dt {
  color: var(--text-dim);
}

.facts dd {
  margin: 0;
}
</style>
