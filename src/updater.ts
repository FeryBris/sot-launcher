import { reactive, shallowRef } from 'vue';
import { check as checkForUpdate, type Update } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';
import { isSelfUpdateSupported, logClientEvent, openLauncherDownloadPage } from './api';
import { store } from './store';

/**
 * SoT Companion's own self-update, shared by the sidebar (an update banner
 * only when there IS an update) and Settings → "SoT Companion" (version,
 * last check, Check for updates).
 *
 * A failed *automatic* check shows nothing anywhere but Settings: the user
 * didn't ask for it, and it fails routinely in `tauri dev` or offline. A
 * failed *install* the user clicked shows next to that button.
 */
export const updater = reactive({
  state: 'idle' as 'idle' | 'checking' | 'downloading' | 'ready',
  /** Last check's failure, plain text; '' when it worked. */
  checkError: '',
  /** Last install's failure; '' when none. */
  installError: '',
  /** When the last check finished (ms), successful or not. */
  checkedAt: 0,
  progress: 0,
  // False for a Linux install that isn't an AppImage (.deb/.rpm/pacman) —
  // downloadAndInstall() can't replace a binary under /usr/bin there, so
  // those users get a link to the download page instead of an install button.
  selfUpdateSupported: true,
});

export const availableUpdate = shallowRef<Update | null>(null);

/** Best-effort breadcrumb into debug.json — a logging hiccup must never
 *  break the update flow it's trying to observe. */
function logUpdateEvent(level: 'error' | 'info', message: string) {
  logClientEvent(level, 'launcher_update', message).catch(() => {});
}

export async function initUpdater() {
  updater.selfUpdateSupported = await isSelfUpdateSupported();
}

export async function checkUpdate() {
  if (updater.state === 'downloading' || updater.state === 'ready') return;
  updater.state = 'checking';
  try {
    const update = await checkForUpdate();
    availableUpdate.value = update?.available ? update : null;
    updater.checkError = '';
  } catch (e) {
    console.error('[updater] check failed:', e);
    logUpdateEvent('error', `check failed: ${e}`);
    updater.checkError = String(e);
  } finally {
    updater.checkedAt = Date.now();
    if (updater.state === 'checking') updater.state = 'idle';
  }
}

export async function installUpdate() {
  const update = availableUpdate.value;
  if (!update) return;
  if (!updater.selfUpdateSupported) {
    void openLauncherDownloadPage(store.apiBaseUrl);
    return;
  }
  updater.state = 'downloading';
  updater.installError = '';
  let downloaded = 0;
  let total = 0;
  try {
    await update.downloadAndInstall((event) => {
      if (event.event === 'Started') {
        total = event.data.contentLength ?? 0;
      } else if (event.event === 'Progress') {
        downloaded += event.data.chunkLength;
        updater.progress = total > 0 ? Math.round((downloaded / total) * 100) : 0;
      } else if (event.event === 'Finished') {
        updater.progress = 100;
      }
    });
    updater.state = 'ready';
    // Windows' update handoff exits this process so the installer can
    // replace its files, whether or not that installer is actually allowed
    // to run under strict AppLocker/WDAC policies — if this is the last
    // entry debug.json ever gets, that silence is itself the diagnosis.
    await logClientEvent(
      'info',
      'launcher_update',
      'install downloaded, relaunching to hand off to installer'
    ).catch(() => {});
    await relaunch();
  } catch (e) {
    console.error('[updater] install failed:', e);
    logUpdateEvent('error', `install failed: ${e}`);
    updater.state = 'idle';
    updater.installError = String(e);
  }
}
