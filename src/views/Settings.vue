<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import {
  GAME_NAMES,
  confirmGameFolder,
  store,
  saveAutoLaunch,
  saveCloseToTray,
  saveHideOnLaunch,
  saveGamePath,
  saveLaunchCommand,
  signInWithDiscord,
  signOutDiscord,
  ENABLED_GAMES,
  isRosterUploader,
  setAutoUpload,
  supports,
} from '../store';
import { isWindows } from '../platform';
import * as api from '../api';
import type { LutrisGame } from '../types';
import { getVersion } from '@tauri-apps/api/app';
import PageHelp from '../components/PageHelp.vue';
import { availableUpdate, checkUpdate, installUpdate, updater } from '../updater';

const appVersion = ref('');
void getVersion().then((v) => (appVersion.value = v));

/** Time of the last update check ("14:05") - a clock time doesn't go stale
 *  while the page stays open, unlike "5 min ago". */
const checkedAt = computed(() =>
  updater.checkedAt
    ? new Date(updater.checkedAt).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
    : ''
);

const launchCmdDraft = ref(store.settings.launchCommand ?? '');
const launchCmdSaved = ref(false);

const platformTab = ref<'windows' | 'linux'>(isWindows() ? 'windows' : 'linux');

/** The folder path for whichever tab is currently selected — not
 *  necessarily the OS actually running this build, since both tabs stay
 *  browsable/editable for reference either way. */
const currentTabGamePath = computed(() =>
  platformTab.value === 'windows' ? store.settings.gamePathWindows : store.settings.gamePathLinux
);

const lutrisGames = ref<LutrisGame[]>([]);
const lutrisLoading = ref(false);
const lutrisError = ref('');

watch(
  () => store.settings.launchCommand,
  (v) => {
    launchCmdDraft.value = v ?? '';
  }
);

const gameName = computed(() => GAME_NAMES[store.settings.activeClient]);

async function browseGameFolder() {
  let path = await api.pickGameFolder();
  if (!path) return;
  // Only checkable for this OS's own folder - a Linux path picked on
  // Windows (or the reverse) can't be inspected from here.
  const isThisOs = platformTab.value === (isWindows() ? 'windows' : 'linux');
  if (isThisOs) {
    const detected = await api.detectGameClient(path);
    if (detected?.client !== store.settings.activeClient &&
        !(await confirmGameFolder(path, detected?.client ?? null))) {
      return;
    }
    // Save the folder that holds Wow.exe (e.g. _forever_ when its parent
    // was picked) - addons install into that folder's Interface/AddOns.
    if (detected) path = detected.folder;
  }
  await saveGamePath(path, platformTab.value);
}

async function saveLaunchCmd() {
  await saveLaunchCommand(launchCmdDraft.value.trim());
  launchCmdSaved.value = true;
  setTimeout(() => (launchCmdSaved.value = false), 1500);
}

async function detectLutrisGames() {
  lutrisLoading.value = true;
  lutrisError.value = '';
  lutrisGames.value = [];
  try {
    lutrisGames.value = await api.listLutrisGames();
    if (lutrisGames.value.length === 0) {
      lutrisError.value = 'Lutris is installed, but its library is empty.';
    }
  } catch (e) {
    lutrisError.value = String(e);
  } finally {
    lutrisLoading.value = false;
  }
}

function pickLutrisGame(game: LutrisGame) {
  launchCmdDraft.value = game.launchCommand;
  lutrisGames.value = [];
}

async function onHideOnLaunchChange(e: Event) {
  await saveHideOnLaunch((e.target as HTMLInputElement).checked);
}

async function onCloseToTrayChange(e: Event) {
  await saveCloseToTray((e.target as HTMLInputElement).checked);
}

async function onNotificationsChange(e: Event) {
  store.settings = await api.setNotificationsOff(!(e.target as HTMLInputElement).checked);
}

async function onAutoLaunchChange(e: Event) {
  await saveAutoLaunch((e.target as HTMLInputElement).checked);
}
</script>

<template>
  <div class="settings page">
    <div class="page-title">
      <h1>Settings</h1>
      <PageHelp title="Settings">
        <h3>Game folder</h3>
        <p>
          The {{ gameName }} folder that contains <code>Wow.exe</code>; SoT addons install into its
          <code>Interface/AddOns</code>.<template v-if="ENABLED_GAMES.length > 1"> Each game has
          its own folder: switch games at the top of the sidebar.</template>
        </p>
        <ul>
          <li>
            Forever on Windows: the <code>_forever_</code> folder inside your Battle.net install,
            usually <code>C:\Program Files (x86)\World of Warcraft\_forever_</code>.
          </li>
          <li v-if="ENABLED_GAMES.includes('wotlk')">
            WotLK on Windows: usually <code>C:\Program Files (x86)\World of Warcraft</code>.
          </li>
          <li>
            Linux: the folder inside your Wine prefix or Lutris install, e.g.
            <code>~/Games/world-of-warcraft/drive_c/Program Files (x86)/World of Warcraft</code>.
          </li>
        </ul>
        <h3>Custom launch command (Linux)</h3>
        <p>
          Leave it empty to start <code>Wow.exe</code> directly through Wine, or through Steam when
          the folder is inside a Steam/Proton prefix (<code>steamapps/compatdata/…</code>). With
          Lutris, <strong>Detect Lutris games</strong> picks yours. Bottles, CrossOver and other
          Wine prefixes need the command typed in; <code>{game_path}</code> is replaced with the
          folder above.
        </p>
        <h3>Discord account</h3>
        <p>
          Links your Discord identity, so your characters, logs and backups go to your account on
          the guild website.
        </p>
        <h3>SoT Companion</h3>
        <p>Checks for its own updates every 30 minutes while it runs.</p>
      </PageHelp>
    </div>

    <section class="field">
      <label>{{ gameName }} game folder</label>

      <div class="platform-tabs">
        <button
          class="platform-tab"
          :class="{ active: platformTab === 'windows' }"
          @click="platformTab = 'windows'"
        >
          Windows
        </button>
        <button
          class="platform-tab"
          :class="{ active: platformTab === 'linux' }"
          @click="platformTab = 'linux'"
        >
          Linux
        </button>
      </div>

      <div class="platform-panel">
        <div class="row">
          <input class="path" type="text" readonly :value="currentTabGamePath ?? 'Not set'" />
          <button class="btn" @click="browseGameFolder">Browse...</button>
        </div>

        <template v-if="platformTab === 'linux'">
          <div class="panel-divider"></div>
          <label class="panel-sublabel">Custom Launch Command (optional)</label>
          <div class="row">
            <input
              class="path"
              type="text"
              v-model="launchCmdDraft"
              placeholder="e.g. lutris lutris:rungame/world-of-warcraft"
            />
            <button class="btn" @click="saveLaunchCmd">
              {{ launchCmdSaved ? 'Saved' : 'Save' }}
            </button>
          </div>

          <div class="row lutris-row">
            <button class="btn" :disabled="lutrisLoading" @click="detectLutrisGames">
              {{ lutrisLoading ? 'Looking for Lutris…' : 'Detect Lutris games' }}
            </button>
          </div>
          <p v-if="lutrisError" class="hint error">{{ lutrisError }}</p>
          <ul v-if="lutrisGames.length" class="lutris-list">
            <li v-for="game in lutrisGames" :key="game.id">
              <button class="lutris-game" @click="pickLutrisGame(game)">
                {{ game.name }}
                <span class="lutris-runner">{{ game.runner }}</span>
              </button>
            </li>
          </ul>
        </template>
      </div>
    </section>

    <section class="field">
      <label>Behavior</label>
      <label class="checkbox-row">
        <input
          type="checkbox"
          :checked="store.settings.hideOnLaunch"
          @change="onHideOnLaunchChange"
        />
        Hide SoT Companion in the system tray once the game starts
      </label>
      <label class="checkbox-row">
        <input
          type="checkbox"
          :checked="store.settings.closeToTray"
          @change="onCloseToTrayChange"
        />
        Hide to the system tray when closing the SoT Companion window
      </label>
      <label class="checkbox-row">
        <input type="checkbox" :checked="store.settings.autoLaunch" @change="onAutoLaunchChange" />
        Automatically sync and start the game when SoT Companion opens
      </label>
      <label class="checkbox-row">
        <input
          type="checkbox"
          :checked="!store.settings.notificationsOff"
          @change="onNotificationsChange"
        />
        Desktop notifications: a raid I signed up for starts in 30 minutes, loot for my
        characters, EP changes
      </label>
    </section>

    <!-- Every automatic upload in one place (also on each Sync tab). -->
    <section v-if="supports('characterSync')" class="field">
      <label>Automatic uploads</label>
      <label class="checkbox-row">
        <input
          type="checkbox"
          :checked="!store.settings.autoUploadCharactersOff"
          @change="setAutoUpload('characters', ($event.target as HTMLInputElement).checked)"
        />
        Upload my characters when SoTCharacterSync saves them
      </label>
      <label v-if="isRosterUploader()" class="checkbox-row">
        <input
          type="checkbox"
          :checked="!store.settings.autoUploadRosterOff"
          @change="setAutoUpload('roster', ($event.target as HTMLInputElement).checked)"
        />
        Upload the guild roster when SoTGuildSync saves it
      </label>
    </section>

    <section class="field">
      <label>Discord Account</label>
      <div v-if="store.settings.discordSignedIn" class="row discord-row">
        <img
          v-if="store.settings.discordAvatar"
          class="avatar"
          :src="store.settings.discordAvatar"
          alt=""
        />
        <span class="discord-name">Connected as {{ store.settings.discordUsername }}</span>
        <button class="btn" @click="signOutDiscord">Disconnect</button>
      </div>
      <div v-else class="row">
        <button class="btn accent" @click="signInWithDiscord">Sign in with Discord</button>
      </div>
      <p v-if="store.discordError" class="hint error">{{ store.discordError }}</p>
    </section>

    <section class="field">
      <label>SoT Companion</label>
      <div class="row">
        <span class="version-line">
          Version {{ appVersion }}
          <template v-if="updater.state === 'checking'"> · checking for updates…</template>
          <template v-else-if="availableUpdate"> · update {{ availableUpdate.version }} available</template>
          <template v-else-if="updater.checkError"> · couldn't check for updates</template>
          <template v-else-if="updater.checkedAt"> · up to date (checked at {{ checkedAt }})</template>
        </span>
        <button
          v-if="availableUpdate"
          class="btn accent"
          :disabled="updater.state === 'downloading'"
          @click="installUpdate"
        >
          {{ updater.state === 'downloading' ? `Updating ${updater.progress}%` : 'Update & Restart' }}
        </button>
        <button v-else class="btn" :disabled="updater.state === 'checking'" @click="checkUpdate">
          Check for updates
        </button>
      </div>
      <p v-if="updater.checkError" class="hint error">{{ updater.checkError }}</p>
      <p v-if="updater.installError" class="hint error">{{ updater.installError }}</p>
    </section>
  </div>
</template>

<style scoped>
/* Layout, fields, buttons, hints and checkboxes: page.css. */
.version-line {
  flex: 1;
  font-size: 13px;
  color: var(--text-dim);
}

.path {
  flex: 1;
  background: var(--bg-panel);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 9px 12px;
  color: var(--text);
  font-size: 13px;
  min-width: 0;
}

.path[readonly] {
  color: var(--text-dim);
}

.platform-tabs {
  display: flex;
  gap: 2px;
  margin-top: 10px;
}

.platform-tab {
  background: var(--bg-panel);
  border: 1px solid var(--border);
  border-bottom: none;
  color: var(--text-dim);
  border-radius: 6px 6px 0 0;
  padding: 6px 14px;
  font-size: 12px;
  font-weight: 500;
  position: relative;
  top: 1px;
}

.platform-tab:hover {
  color: var(--text);
}

.platform-tab.active {
  background: color-mix(in srgb, var(--accent) 14%, var(--bg-panel));
  border-color: var(--accent-dim);
  color: var(--accent-strong);
}

/* Sits flush under the tabs, sharing a subtle accent tint with whichever
 * tab is active so the two visually read as one connected piece. */
.platform-panel {
  background: color-mix(in srgb, var(--accent) 6%, transparent);
  border: 1px solid var(--accent-dim);
  border-radius: 0 8px 8px 8px;
  padding: 14px;
}

.platform-panel .row:first-child {
  margin-top: 0;
}

.panel-divider {
  border-top: 1px solid var(--accent-dim);
  margin: 14px 0;
}

.panel-sublabel {
  display: block;
  font-size: 11px;
  font-weight: 600;
  color: var(--text-dim);
  text-transform: uppercase;
  letter-spacing: 0.04em;
  margin-bottom: 8px;
}

.lutris-row {
  margin-top: 10px;
}

.lutris-list {
  list-style: none;
  margin: 8px 0 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
  max-height: 200px;
  overflow-y: auto;
}

.lutris-game {
  width: 100%;
  text-align: left;
  background: var(--bg-panel);
  border: 1px solid var(--border);
  color: var(--text);
  border-radius: var(--radius);
  padding: 8px 12px;
  font-size: 13px;
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.lutris-game:hover {
  border-color: var(--accent-dim);
}

.lutris-runner {
  font-size: 11px;
  color: var(--text-dim);
  text-transform: uppercase;
  letter-spacing: 0.04em;
}

.discord-row {
  align-items: center;
}

.avatar {
  width: 28px;
  height: 28px;
  border-radius: 50%;
  flex-shrink: 0;
}

.discord-name {
  flex: 1;
  font-size: 13px;
  color: var(--text);
}
</style>
