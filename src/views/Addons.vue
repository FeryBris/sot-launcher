<script setup lang="ts">
import { computed } from 'vue'
import {
  GAME_NAMES,
  confirmDeleteForever,
  confirmRestoreEviction,
  currentGamePath,
  deleteAddonForeverNow,
  pendingUpdateCount,
  refreshManifest,
  restoreAddonNow,
  store,
  syncNow,
} from '../store'
import AddonRow from '../components/AddonRow.vue'
import LoadingSpinner from '../components/LoadingSpinner.vue'
import FetchedAgo from '../components/FetchedAgo.vue'
import PageHelp from '../components/PageHelp.vue'

// SoT Companion installs and updates only the guild's own SoT addons (the
// website's list, filtered to SoT* by fetch_manifest). Everything else is the
// player's, managed with CurseForge - docs/FOREVER_PLAN.md, Launcher, step 3.

const gameName = computed(() => GAME_NAMES[store.settings.activeClient])
const byName = (a: { name: string }, b: { name: string }) => a.name.localeCompare(b.name)

const addons = computed(() => store.manifest?.addons ?? [])
// The website's three categories (types.rs AddonEntry.category). Recommended
// is on by default but can be unticked (is_addon_wanted); it used to fall
// under Optional here, which read as "off unless you want it".
const required = computed(() => addons.value.filter((a) => a.category === 'mandatory').sort(byName))
const recommended = computed(() =>
  addons.value.filter((a) => a.category === 'recommended').sort(byName)
)
const optional = computed(() =>
  addons.value.filter((a) => a.category !== 'mandatory' && a.category !== 'recommended').sort(byName)
)

const pending = computed(pendingUpdateCount)
const canInstall = computed(() => !!currentGamePath() && !!store.manifest && !store.syncing)

/** Trashed addons stay recoverable, including ones an older version managed. */
const trashedAddons = computed(() =>
  Object.values(store.installed?.addons ?? {})
    .filter((a) => a.deleted)
    .sort(byName),
)

async function onRestore(name: string) {
  try {
    await restoreAddonNow(name)
  } catch (e) {
    // Blocked because something else now occupies this addon's folder -
    // the thrown message already names it; show it as-is and let the user
    // decide whether evicting the occupant is worth it.
    if (await confirmRestoreEviction(String(e))) {
      await restoreAddonNow(name, true)
    }
  }
}

async function onDeleteForever(name: string) {
  if (await confirmDeleteForever(name)) {
    deleteAddonForeverNow(name)
  }
}
</script>

<template>
  <div class="addons page">
    <div class="page-title">
      <h1>SoT Addons</h1>
      <PageHelp title="SoT Addons">
        <h3>What's here</h3>
        <p>
          The guild's own addons for {{ gameName }}. They read your characters, the guild roster
          and raid loot for the website. SoT Companion installs and updates only these; manage
          every other addon with CurseForge.
        </p>
        <h3>Required, Recommended, Optional</h3>
        <ul>
          <li><strong>Required</strong> are always installed.</li>
          <li><strong>Recommended</strong> are on by default; untick one to leave it out.</li>
          <li><strong>Optional</strong> are off by default; tick one to install it.</li>
        </ul>
        <p>
          An addon you untick isn't deleted: it moves to <code>Interface/.DisabledAddons</code>
          and comes back when you tick it again.
        </p>
        <h3>Updates</h3>
        <p>
          The list comes from the guild website and is checked again whenever you open this page
          (at most every few minutes). When something is new, press
          <strong>Install / update</strong>, or <strong>Update addons</strong> in the bar at the
          bottom. Play also installs them first.
        </p>
        <h3>Trash</h3>
        <p>
          Addons deleted by an earlier version of the app. Restore one, or delete it for good to
          free the space.
        </p>
      </PageHelp>
    </div>

    <div v-if="store.loadingManifest" class="empty">
      <LoadingSpinner label="Loading the guild's addon list…" />
    </div>
    <div v-else-if="store.manifestError" class="status">
      <span class="state failed">Couldn't load</span>
      <span class="detail">{{ store.manifestError }}</span>
      <button class="btn action" @click="refreshManifest">Retry</button>
    </div>
    <p v-else-if="!store.manifest" class="empty">The guild's addon list isn't loaded yet.</p>
    <p v-else-if="!addons.length" class="empty">
      The guild hasn't published any SoT addons for {{ gameName }} yet.
    </p>

    <template v-else>
      <div class="status">
        <span v-if="store.syncing" class="state busy">Installing…</span>
        <span v-else-if="pending > 0" class="state pending">{{ pending }} to install</span>
        <span v-else class="state done">Up to date</span>
        <span class="detail">
          {{ addons.length }} SoT addon(s)
          <template v-if="!currentGamePath()"> · choose the {{ gameName }} folder in Settings first</template>
        </span>
        <!-- Same "Updated … · Refresh" as My Loot; was a "Check again" button. -->
        <FetchedAgo
          class="fetched"
          :at="store.manifestFetchedAt"
          :loading="store.loadingManifest"
          @refresh="refreshManifest"
        />
        <button v-if="pending > 0" class="btn accent" :disabled="!canInstall" @click="syncNow">
          {{ store.syncing ? 'Installing…' : `Install / update (${pending})` }}
        </button>
      </div>
      <p v-if="store.syncError" class="hint error">{{ store.syncError }}</p>
      <p v-if="store.installedError" class="hint error" :title="store.installedError">
        Couldn't re-check what's installed — showing the last known state.
      </p>

      <section v-if="required.length" class="group">
        <h2>Required ({{ required.length }})</h2>
        <div class="list">
          <AddonRow v-for="a in required" :key="a.name" :addon="a" />
        </div>
      </section>

      <section v-if="recommended.length" class="group">
        <h2>Recommended ({{ recommended.length }})</h2>
        <div class="list">
          <AddonRow v-for="a in recommended" :key="a.name" :addon="a" />
        </div>
      </section>

      <section v-if="optional.length" class="group">
        <h2>Optional ({{ optional.length }})</h2>
        <div class="list">
          <AddonRow v-for="a in optional" :key="a.name" :addon="a" />
        </div>
      </section>
    </template>

    <section v-if="trashedAddons.length" class="group">
      <h2>Trash ({{ trashedAddons.length }})</h2>
      <div class="list">
        <div v-for="t in trashedAddons" :key="t.files[0]" class="trash-row">
          <div class="trash-main">
            <div class="name">
              {{ t.name }}<span class="version">v{{ t.version }}</span>
            </div>
            <div class="folder">{{ t.files[0] }}</div>
          </div>
          <div class="trash-actions">
            <button class="btn small" @click="onRestore(t.name)">Restore</button>
            <button class="delete-btn" title="Delete forever" @click="onDeleteForever(t.name)">✕</button>
          </div>
        </div>
      </div>
    </section>
  </div>
</template>

<style scoped>
.intro {
  margin: -12px 0 18px;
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
  margin-bottom: 10px;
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

.state.pending,
.state.busy {
  color: var(--accent-strong);
}

.state.failed {
  color: var(--danger);
}

.detail {
  font-size: 13px;
  margin-right: auto;
}

.status .btn {
  padding: 6px 12px;
}

.empty {
  color: var(--text-dim);
  font-size: 13px;
}

.group {
  margin: 18px 0 0;
}

.group h2 {
  font-size: 12px;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--text-dim);
  margin: 0 0 8px;
}

.group .hint {
  margin: -4px 0 8px;
}

.list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.trash-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  background: var(--bg-panel);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 10px 14px;
  opacity: 0.7;
}

.trash-main {
  min-width: 0;
}

.trash-main .name {
  font-size: 13px;
  font-weight: 500;
}

.trash-main .version {
  font-size: 11px;
  color: var(--text-dim);
  font-weight: 400;
  margin-left: 6px;
}

.trash-main .folder {
  font-size: 10px;
  color: var(--text-dim);
  margin-top: 4px;
  font-family: monospace;
}

.trash-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
}

.btn.small {
  padding: 5px 10px;
  font-size: 11px;
}

.delete-btn {
  background: transparent;
  border: 1px solid var(--border);
  color: var(--text-dim);
  border-radius: var(--radius);
  width: 22px;
  height: 22px;
  font-size: 11px;
  line-height: 1;
  padding: 0;
}

.delete-btn:hover {
  border-color: var(--danger);
  color: var(--danger);
}
</style>
