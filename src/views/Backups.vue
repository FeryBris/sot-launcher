<script setup lang="ts">
import { ref } from 'vue';
import { PhCloud } from '@phosphor-icons/vue';
import { saveWtfSyncAutoPull, saveWtfSyncAutoPush, signInWithDiscord, store } from '../store';
import WtfSyncDialog from '../components/WtfSyncDialog.vue';

// Moved out of Settings (companion rework step 1). The backup itself is
// reworked in step 5: versioned backups and no automatic restore
// (docs/FOREVER_PLAN.md, "WTF backup rework").

const showWtfSync = ref(false);

async function onWtfAutoPullChange(e: Event) {
  await saveWtfSyncAutoPull((e.target as HTMLInputElement).checked);
}

async function onWtfAutoPushChange(e: Event) {
  await saveWtfSyncAutoPush((e.target as HTMLInputElement).checked);
}
</script>

<template>
  <div class="backups page">
    <h1>Backups</h1>

    <section class="field">
      <label>Settings Backup</label>
      <p class="hint">
        Backs up your account/character settings and every addon's saved data (keybinds, macros,
        chat and UI layout, ElvUI/WeakAuras/DBM profiles, ...) to the cloud — a WoW install can have
        several accounts, each backed up independently.
      </p>

      <div v-if="!store.settings.discordSignedIn" class="row">
        <button class="btn accent" @click="signInWithDiscord">Sign in with Discord to use backups</button>
      </div>

      <template v-else>
        <div class="row">
          <button class="btn" @click="showWtfSync = true">
            <PhCloud :size="15" weight="bold" />
            Manage Backups
          </button>
        </div>
        <!-- An automatic backup / restore can fail with the dialog closed:
             the sidebar's red dot leads here, so the reason is here too. -->
        <p v-if="store.wtfSyncError" class="hint error">
          Last backup or restore failed: {{ store.wtfSyncError }}
        </p>

        <label class="checkbox-row">
          <input
            type="checkbox"
            :checked="store.settings.wtfSyncAutoPull"
            @change="onWtfAutoPullChange"
          />
          Automatically restore the latest backup when SoT Companion opens
        </label>
        <label class="checkbox-row">
          <input
            type="checkbox"
            :checked="store.settings.wtfSyncAutoPush"
            @change="onWtfAutoPushChange"
          />
          Automatically back up my changes after the game closes
        </label>
        <p class="hint">
          Applies to every account already set up on this device. Both still ask for confirmation if
          the other side changed since this device's last sync for that account — nothing is ever
          overwritten silently. World of Warcraft must be closed to back up or restore.
        </p>
      </template>
    </section>

    <WtfSyncDialog v-if="showWtfSync" @close="showWtfSync = false" />
  </div>
</template>
