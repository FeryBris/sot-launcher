<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import * as api from '../api'
import { errorText, goTo, navigation } from '../store'
import { recordedRaids, type RecordedRaid } from '../raids'
import PageHelp from '../components/PageHelp.vue'
import type { EpgpExport } from '../types'

// Raids: what SoT recorded - each raid with its players, boss kills and
// whether it's on the website. Uploading is on Sync > Raids ("Sync" opens
// it; owner, 2026-12-11). Dungeon groups SoT records too aren't raids: they
// upload from Sync > Raids into the website's dungeon runs.

const all = ref<RecordedRaid[]>([])
const epgp = ref<EpgpExport | null>(null)
const loading = ref(true)
const loadError = ref('')

async function load() {
  loading.value = true
  loadError.value = ''
  api.getEpgpExport().then(
    (e) => (epgp.value = e),
    () => (epgp.value = null),
  )
  try {
    all.value = recordedRaids(await api.getCapturedRaids())
  } catch (e) {
    loadError.value = errorText(e)
  } finally {
    loading.value = false
  }
}

onMounted(load)
// Back from Sync: the upload states changed.
watch(
  () => navigation.page,
  (page) => page === 'raids' && load(),
)

const raids = computed(() => all.value.filter((r) => r.summary.kind === 'raid'))
const notUploaded = computed(
  () => all.value.filter((r) => !r.raid.alreadySynced && !r.raid.isIgnored).length,
)

function state(r: RecordedRaid): { text: string; tone: string } {
  if (r.raid.alreadySynced) return { text: 'On the website', tone: 'ok' }
  if (r.raid.isIgnored) return { text: 'Ignored', tone: '' }
  return { text: 'Not uploaded', tone: 'warn' }
}
</script>

<template>
  <div class="raids page">
    <div class="header">
      <h1>Raids</h1>
      <div class="header-actions">
        <button class="refresh-btn" :disabled="loading" @click="load">
          {{ loading ? 'Loading…' : 'Refresh' }}
        </button>
        <button class="sync-btn" @click="goTo('sync', 'raids')">
          Sync<template v-if="notUploaded"> ({{ notUploaded }})</template>
        </button>
        <PageHelp title="Raids">
          <h3>What's here</h3>
          <p>
            Raids recorded by SoT (Forever) or captured by SoTRaidLootSync from HeadCount (WotLK),
            with RCLootCouncil's awards if it was used that night. Only raids that entered an
            instance and killed a boss are listed. Dungeon groups SoT records too are not raids -
            they upload from Sync > Raids into the website's dungeon runs.
          </p>
          <h3>Uploading</h3>
          <p>
            <strong>Sync</strong> opens Sync > Raids: upload raids one by one or all at once
            (with their progress), mark extra runs as not the main raid, ignore what shouldn't go
            up, and upload SoTEPGP's ledger.
          </p>
        </PageHelp>
      </div>
    </div>

    <div v-if="epgp" class="raid-card">
      <div>
        <div class="raid-title">
          <span class="zone">EPGP</span>
          <span class="difficulty">SoTEPGP</span>
        </div>
        <div class="raid-meta">
          {{ epgp.entries }} rows · saved
          {{ epgp.exportedAt ? new Date(epgp.exportedAt * 1000).toLocaleString() : '' }}
          <template v-if="epgp.exportedBy"> by {{ epgp.exportedBy }}</template>
        </div>
      </div>
    </div>

    <p v-if="loadError" class="empty error">{{ loadError }}</p>
    <p v-else-if="!loading && !raids.length" class="empty">
      No raids recorded yet. On Forever, SoT records a raid by itself and lists it here once it's
      finished (or after /sotraid end) and you've logged out or reloaded.
    </p>

    <div v-else class="raid-list">
      <div v-for="r in raids" :key="r.raid.raidId" class="raid-card" :class="{ ignored: r.raid.isIgnored }">
        <div>
          <div class="raid-title">
            <span class="zone">{{ r.summary.zone }}</span>
            <span class="difficulty">{{ r.summary.difficulty }}</span>
            <span class="badge" :class="state(r).tone">{{ state(r).text }}</span>
          </div>
          <div class="raid-meta">{{ r.summary.start }} – {{ r.summary.end }}</div>
          <div class="raid-meta">
            {{ r.summary.playerCount }} players · {{ r.summary.bossKillCount }} boss kills ·
            {{ r.raid.lootJson ? 'loot council data included' : 'no loot council data' }}
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 16px;
}

.header-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}

h1 {
  font-size: 20px;
  margin: 0;
}

.refresh-btn {
  background: var(--bg-panel);
  border: 1px solid var(--border);
  color: var(--text);
  border-radius: var(--radius);
  padding: 7px 14px;
  font-size: 12px;
  font-weight: 600;
}

.refresh-btn:hover {
  border-color: var(--accent-dim);
}

.sync-btn {
  background: var(--accent);
  color: #062028;
  border: none;
  border-radius: var(--radius);
  padding: 7px 14px;
  font-size: 12px;
  font-weight: 700;
  white-space: nowrap;
}

.raid-card {
  margin-bottom: 16px;
}

.raid-list .raid-card {
  margin-bottom: 0;
}

.empty {
  margin: 20px 0;
  font-size: 13px;
  color: var(--text-dim);
  text-align: center;
}

.empty.error {
  color: var(--danger);
}
</style>
