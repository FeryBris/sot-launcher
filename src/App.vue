<script setup lang="ts">
import { onMounted, onUnmounted, ref, toRef, watch } from 'vue';
import { getVersion } from '@tauri-apps/api/app';
import HomeView from './views/Home.vue';
import AddonsView from './views/Addons.vue';
import LogsView from './views/Logs.vue';
import ForeverLogsView from './views/ForeverLogs.vue';
import RaidsView from './views/Raids.vue';
import LootView from './views/Loot.vue';
import SettingsView from './views/Settings.vue';
import SyncView from './views/Sync.vue';
import BackupsView from './views/Backups.vue';
import PlayBar from './components/PlayBar.vue';
import ConfirmDialog from './components/ConfirmDialog.vue';
import SignInDialog from './components/SignInDialog.vue';
import GamePicker from './components/GamePicker.vue';
import logo from './assets/logo.png';
import {
  ENABLED_GAMES,
  GAME_NAMES,
  init as initStore,
  navigation,
  type AppPage,
  playFromTray,
  playNow,
  refreshStaleSiteData,
  signInWithDiscord,
  store,
  supports,
  switchClient,
} from './store';
import { onTrayPlay, onTrayUpdateClicked, setTrayUpdateAvailable } from './api';
import { availableUpdate, checkUpdate, initUpdater, installUpdate, updater } from './updater';

type Tab = AppPage;

// The current page lives in the store, so any page can send the user to
// another one (empty states: "Choose folder" -> Settings, ...).
const tab = toRef(navigation, 'page');
const appVersion = ref('');

// Without this, a launcher left open across a release only learns about it
// on next restart — most players just leave it running in the tray. 30min
// catches a new release within a session without hammering the update server.
const UPDATE_CHECK_INTERVAL_MS = 30 * 60 * 1000;
let updateCheckTimer: ReturnType<typeof setInterval> | undefined;

/**
 * Errors are shown on the page where they're fixed, next to their button -
 * never as loose text in the sidebar. The sidebar only marks which page has
 * one (a red dot on its nav item).
 */
function hasProblem(t: Tab): boolean {
  switch (t) {
    case 'addons':
      return !!(store.manifestError || store.syncError);
    case 'sync':
      return !!(store.guildSyncError || store.guildRosterSyncError || store.guildRosterReadError);
    case 'backups':
      return !!store.wtfSyncError;
    case 'settings':
      return !!store.discordError;
    default:
      return false;
  }
}

// Mirrors update-availability onto the native tray menu's "Update" item -
// the tray itself has no idea whether an update exists, it just relays
// whatever this side decides.
watch(
  availableUpdate,
  (val) => {
    void setTrayUpdateAvailable(val !== null);
  },
  { immediate: true }
);

const GAMES = ENABLED_GAMES;

/** Which tabs exist for the active game (CLIENT_FEATURES in store.ts);
 *  Raids additionally needs officer rank. */
function tabVisible(t: Tab): boolean {
  switch (t) {
    case 'addons':
      return supports('addons');
    case 'sync':
      return supports('characterSync');
    case 'backups':
      return supports('wtfSync');
    case 'logs':
      return supports('combatLogs');
    case 'raids':
      return store.settings.isOfficer && supports('raids');
    case 'loot':
      return supports('loot');
    default:
      return true;
  }
}

// A tab can disappear mid-session (sign-out drops officer rank, switching
// game drops unsupported tabs) - fall back to Home instead of leaving the
// content area blank.
watch(
  () => [store.settings.isOfficer, store.settings.activeClient],
  () => {
    if (!tabVisible(tab.value)) {
      tab.value = 'home';
    }
  }
);

// Website data on the page being opened is fetched again once it's a few
// minutes old (store.ts, refreshStaleSiteData) - and the same when the
// window comes back from the tray or gets focus, for the page on screen.
watch(tab, (page) => refreshStaleSiteData(page));

function onWindowBack() {
  if (document.visibilityState === 'visible') refreshStaleSiteData(tab.value);
}

// Each game has its own look (style.css: [data-client=...]).
watch(
  () => store.settings.activeClient,
  (client) => {
    document.documentElement.dataset.client = client;
  },
  { immediate: true }
);

onMounted(async () => {
  appVersion.value = await getVersion();
  await initStore();
  await initUpdater();
  void checkUpdate();

  await onTrayUpdateClicked(() => {
    if (availableUpdate.value) {
      void installUpdate();
    }
  });
  await onTrayPlay(({ client, launch }) => {
    void playFromTray(client, launch);
  });

  // Not before the first-open picker: which game to launch isn't known yet.
  if (store.settings.autoLaunch && store.settings.clientChosen) {
    playNow();
  }

  // checkUpdate itself skips while a download is in flight or waiting to relaunch.
  updateCheckTimer = setInterval(() => void checkUpdate(), UPDATE_CHECK_INTERVAL_MS);

  window.addEventListener('focus', onWindowBack);
  document.addEventListener('visibilitychange', onWindowBack);
});

onUnmounted(() => {
  clearInterval(updateCheckTimer);
  window.removeEventListener('focus', onWindowBack);
  document.removeEventListener('visibilitychange', onWindowBack);
});
</script>

<template>
  <div class="shell">
    <aside class="sidebar">
      <div class="brand">
        <div class="brand-row">
          <img class="brand-mark" :src="logo" alt="" />
          <span class="brand-name">SoT Companion</span>
        </div>
        <div class="version">v{{ appVersion }}</div>
      </div>

      <div v-if="GAMES.length > 1" class="game-switch" role="tablist" aria-label="Game">
        <button
          v-for="game in GAMES"
          :key="game"
          class="game-switch-item"
          :class="{ active: store.settings.activeClient === game }"
          role="tab"
          :aria-selected="store.settings.activeClient === game"
          :disabled="store.syncing"
          @click="switchClient(game)"
        >
          {{ GAME_NAMES[game] }}
        </button>
      </div>

      <nav class="nav">
        <button class="nav-item" :class="{ active: tab === 'home' }" @click="tab = 'home'">
          Home
        </button>
        <button
          v-if="tabVisible('sync')"
          class="nav-item"
          :class="{ active: tab === 'sync' }"
          @click="tab = 'sync'"
        >
          Sync
          <span v-if="hasProblem('sync')" class="nav-dot" aria-label="needs attention" />
        </button>
        <button
          v-if="tabVisible('logs')"
          class="nav-item"
          :class="{ active: tab === 'logs' }"
          @click="tab = 'logs'"
        >
          Logs
        </button>
        <button
          v-if="tabVisible('raids')"
          class="nav-item"
          :class="{ active: tab === 'raids' }"
          @click="tab = 'raids'"
        >
          Raids
        </button>
        <button
          v-if="tabVisible('loot')"
          class="nav-item"
          :class="{ active: tab === 'loot' }"
          @click="tab = 'loot'"
        >
          Loot
        </button>
        <button
          v-if="tabVisible('addons')"
          class="nav-item"
          :class="{ active: tab === 'addons' }"
          @click="tab = 'addons'"
        >
          Addons
          <span v-if="hasProblem('addons')" class="nav-dot" aria-label="needs attention" />
        </button>
        <button
          v-if="tabVisible('backups')"
          class="nav-item"
          :class="{ active: tab === 'backups' }"
          @click="tab = 'backups'"
        >
          Backups
          <span v-if="hasProblem('backups')" class="nav-dot" aria-label="needs attention" />
        </button>
        <button class="nav-item" :class="{ active: tab === 'settings' }" @click="tab = 'settings'">
          Settings
          <span v-if="hasProblem('settings')" class="nav-dot" aria-label="needs attention" />
        </button>
      </nav>

      <div class="sidebar-footer">
        <!-- Only when there IS an update; a failed check shows in Settings, not here. -->
        <div v-if="availableUpdate" class="update-banner">
          <div class="update-text">Update {{ availableUpdate.version }} available</div>
          <button
            class="update-btn"
            :disabled="updater.state === 'downloading'"
            @click="installUpdate"
          >
            <template v-if="!updater.selfUpdateSupported">Download update</template>
            <template v-else>{{
              updater.state === 'downloading' ? `Updating ${updater.progress}%` : 'Update & Restart'
            }}</template>
          </button>
          <div v-if="!updater.selfUpdateSupported" class="update-notice">
            This install can't auto-update — opens sot.sk/sot-launcher to download it manually.
          </div>
          <!-- The user clicked this button, so its failure belongs right here. -->
          <div v-if="updater.installError" class="update-install-error" :title="updater.installError">
            Update failed — try again
          </div>
        </div>
        <div v-if="store.settings.discordSignedIn" class="discord-status">
          <img
            v-if="store.settings.discordAvatar"
            class="discord-avatar"
            :src="store.settings.discordAvatar"
            alt=""
          />
          <span class="discord-name">{{ store.settings.discordUsername }}</span>
        </div>
        <template v-else>
          <button class="discord-signin-btn" @click="signInWithDiscord">Sign in</button>
          <!-- Next to the button that failed; the full reason is in Settings. -->
          <div v-if="store.discordError" class="discord-error" :title="store.discordError">
            Sign-in failed — try again
          </div>
        </template>
      </div>
    </aside>

    <main class="content">
      <HomeView v-show="tab === 'home'" />
      <AddonsView v-if="tabVisible('addons')" v-show="tab === 'addons'" />
      <ForeverLogsView v-if="tabVisible('logs') && store.settings.activeClient === 'forever'" v-show="tab === 'logs'" />
      <LogsView v-else-if="tabVisible('logs')" v-show="tab === 'logs'" />
      <RaidsView v-if="tabVisible('raids')" v-show="tab === 'raids'" />
      <LootView v-if="tabVisible('loot')" v-show="tab === 'loot'" />
      <SyncView v-if="tabVisible('sync')" v-show="tab === 'sync'" />
      <BackupsView v-if="tabVisible('backups')" v-show="tab === 'backups'" />
      <SettingsView v-show="tab === 'settings'" />
    </main>
  </div>
  <PlayBar />
  <GamePicker v-if="store.loaded && !store.settings.clientChosen && GAMES.length > 1" />
  <ConfirmDialog />
  <SignInDialog />
</template>

<style scoped>
.shell {
  position: fixed;
  inset: 0;
  bottom: 64px;
  display: flex;
}

.sidebar {
  width: 200px;
  flex-shrink: 0;
  background: var(--bg-elevated);
  border-right: 1px solid var(--border);
  display: flex;
  flex-direction: column;
}

.brand {
  padding: 20px 16px;
  border-bottom: 1px solid var(--border);
}

.brand-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.brand-mark {
  width: 30px;
  height: 30px;
  border-radius: 6px;
  object-fit: cover;
  flex-shrink: 0;
}

.brand-name {
  font-weight: 600;
  font-size: 13px;
  letter-spacing: 0.02em;
}

/* WotLK | Forever - everything below follows the selected game. */
.game-switch {
  display: flex;
  margin: 12px 8px 0;
  padding: 3px;
  gap: 3px;
  background: var(--bg-panel);
  border: 1px solid var(--border);
  border-radius: var(--radius);
}

.game-switch-item {
  flex: 1;
  background: transparent;
  border: none;
  color: var(--text-dim);
  padding: 6px 8px;
  border-radius: calc(var(--radius) - 2px);
  font-size: 12px;
  font-weight: 600;
  letter-spacing: 0.02em;
  transition:
    background 0.12s,
    color 0.12s;
}

.game-switch-item:hover:not(:disabled) {
  color: var(--text);
}

.game-switch-item.active {
  background: var(--bg-elevated);
  color: var(--highlight);
  box-shadow: inset 0 0 0 1px var(--border);
}

.game-switch-item:disabled {
  cursor: default;
}

.nav {
  display: flex;
  flex-direction: column;
  padding: 12px 8px;
  gap: 2px;
}

.nav-item {
  text-align: left;
  background: transparent;
  border: none;
  color: var(--text-dim);
  padding: 9px 12px;
  border-radius: var(--radius);
  font-size: 13px;
  font-weight: 500;
  transition:
    background 0.12s,
    color 0.12s;
}

.nav-item:hover {
  background: var(--bg-panel);
  color: var(--text);
}

.nav-item.active {
  background: var(--bg-panel);
  color: var(--accent-strong);
}

.nav-item {
  display: flex;
  align-items: center;
  gap: 8px;
}

/* hasProblem(): this page has an error to look at. */
.nav-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--danger);
  margin-left: auto;
  flex-shrink: 0;
}

.sidebar-footer {
  margin-top: auto;
  padding: 12px;
  border-top: 1px solid var(--border);
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.update-banner {
  background: var(--bg-panel);
  border: 1px solid var(--accent-dim);
  border-radius: var(--radius);
  padding: 8px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.update-text {
  font-size: 11px;
  color: var(--accent-strong);
}

.update-btn {
  background: var(--accent);
  color: #062028;
  border: none;
  border-radius: 6px;
  padding: 6px 8px;
  font-size: 11px;
  font-weight: 600;
}

.update-btn:disabled {
  opacity: 0.7;
  cursor: default;
}

.update-install-error {
  font-size: 11px;
  font-weight: 600;
  color: var(--danger);
}

.update-notice {
  font-size: 11px;
  color: var(--text-dim);
}

.discord-error {
  background: var(--bg-panel);
  border: 1px solid var(--danger);
  border-radius: var(--radius);
  padding: 8px;
  font-size: 11px;
  font-weight: 600;
  color: var(--danger);
  text-align: center;
}

.discord-status {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
}

.discord-avatar {
  width: 22px;
  height: 22px;
  border-radius: 50%;
  flex-shrink: 0;
}

.discord-name {
  font-size: 11px;
  color: var(--accent-strong);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.discord-signin-btn {
  background: var(--accent);
  color: #062028;
  border: none;
  border-radius: 6px;
  padding: 6px 8px;
  font-size: 11px;
  font-weight: 600;
}

.version {
  font-size: 11px;
  color: var(--text-dim);
  margin-top: 4px;
}

.content {
  flex: 1;
  overflow-y: auto;
  min-width: 0;
}
</style>
