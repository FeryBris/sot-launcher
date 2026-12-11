<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import * as api from '../../api'
import { errorText, withSignIn } from '../../store'
import { recordedRaids, type RaidSummary } from '../../raids'
import type { EpgpExport, SyncableRaid } from '../../types'

// Sync > Raids: uploads what SoT recorded - each raid (with RCLootCouncil's
// awards when there are any), the dungeon groups it recorded too (the
// website files those as dungeon runs) and SoTEPGP's ledger. The Raids page
// only shows them (owner, 2026-12-11).

interface Row {
  raid: SyncableRaid
  summary: RaidSummary
  isMain: boolean
  syncing: boolean
  synced: boolean
  syncError: string
  ignoring: boolean
  ignored: boolean
}

const rows = ref<Row[]>([])
const loading = ref(true)
const loadError = ref('')

const epgp = ref<EpgpExport | null>(null)
const epgpSyncing = ref(false)
const epgpError = ref('')
const epgpResult = ref('')

/** "Upload all": how far it got. */
const batch = ref<{ done: number; total: number; current: string } | null>(null)

const raids = computed(() => rows.value.filter((r) => r.summary.kind === 'raid'))
const dungeons = computed(() => rows.value.filter((r) => r.summary.kind === 'dungeon'))
const waiting = computed(() => rows.value.filter((r) => !r.synced && !r.ignored))
const failed = computed(() => rows.value.filter((r) => r.syncError))

async function load() {
  loading.value = true
  loadError.value = ''
  api.getEpgpExport().then(
    (e) => (epgp.value = e),
    (e) => (epgpError.value = errorText(e)),
  )
  try {
    rows.value = recordedRaids(await api.getCapturedRaids()).map(({ raid, summary }) => ({
      raid,
      summary,
      // A dungeon group is never the guild's main raid.
      isMain: summary.kind === 'raid',
      syncing: false,
      synced: raid.alreadySynced,
      syncError: '',
      ignoring: false,
      ignored: raid.isIgnored,
    }))
  } catch (e) {
    loadError.value = errorText(e)
  } finally {
    loading.value = false
  }
}

onMounted(load)
defineExpose({ load })

async function uploadRow(row: Row) {
  row.syncing = true
  row.syncError = ''
  try {
    await api.syncRaidToWeb(row.raid.raidId, row.isMain)
    row.synced = true
  } catch (e) {
    row.syncError = errorText(e)
  } finally {
    row.syncing = false
  }
}

/** Every one not uploaded yet, one after another. */
async function uploadAll() {
  const todo = [...waiting.value]
  batch.value = { done: 0, total: todo.length, current: '' }
  for (const row of todo) {
    batch.value.current = row.summary.zone
    await uploadRow(row)
    batch.value.done++
  }
  batch.value = null
}

async function toggleIgnore(row: Row) {
  row.ignoring = true
  try {
    await api.setRaidIgnored(row.raid.raidId, !row.ignored)
    row.ignored = !row.ignored
  } catch (e) {
    row.syncError = errorText(e)
  } finally {
    row.ignoring = false
  }
}

async function uploadEpgp() {
  epgpSyncing.value = true
  epgpError.value = ''
  epgpResult.value = ''
  try {
    const result = await api.syncEpgpToWeb()
    epgpResult.value = result.created
      ? `${result.created} new of ${result.received} rows uploaded.`
      : 'The website already had every row.'
  } catch (e) {
    epgpError.value = errorText(e)
  } finally {
    epgpSyncing.value = false
  }
}

function state(row: Row): { text: string; tone: string } {
  if (row.syncing) return { text: 'Uploading…', tone: 'busy' }
  if (row.syncError) return { text: 'Failed', tone: 'error' }
  if (row.synced) return { text: 'Uploaded', tone: 'ok' }
  if (row.ignored) return { text: 'Ignored', tone: '' }
  return { text: 'Not uploaded', tone: 'warn' }
}
</script>

<template>
  <div class="tab-panel">
    <div class="status">
      <span v-if="batch" class="state busy">Uploading</span>
      <span v-else-if="failed.length" class="state failed">Upload failed</span>
      <span v-else-if="waiting.length" class="state idle">Waiting</span>
      <span v-else class="state done">Up to date</span>
      <span class="detail">
        <template v-if="batch">
          {{ batch.done + 1 }} of {{ batch.total }} · {{ batch.current }}
        </template>
        <template v-else-if="loading">Reading what SoT saved…</template>
        <template v-else>
          {{ raids.length }} raid(s), {{ dungeons.length }} dungeon(s) ·
          {{ waiting.length }} not uploaded
        </template>
      </span>
      <button
        class="btn accent sync-btn"
        :disabled="!!batch || !waiting.length"
        @click="withSignIn('Sign in with Discord to upload raids.', uploadAll)"
      >
        {{ failed.length ? 'Retry' : 'Upload all' }}{{ waiting.length ? ` (${waiting.length})` : '' }}
      </button>
      <button class="btn" :disabled="loading || !!batch" @click="load">Refresh</button>
    </div>
    <div v-if="batch" class="progress">
      <span :style="{ width: `${(batch.done / Math.max(1, batch.total)) * 100}%` }" />
    </div>
    <p v-if="loadError" class="hint error">{{ loadError }}</p>

    <!-- SoTEPGP: one upload sends the whole ledger, the site keeps new rows. -->
    <div v-if="epgp || epgpError" class="raid-card">
      <div>
        <div class="raid-title">
          <span class="zone">EPGP</span>
          <span class="difficulty">SoTEPGP</span>
        </div>
        <div v-if="epgp" class="raid-meta">
          {{ epgp.entries }} rows · saved
          {{ epgp.exportedAt ? new Date(epgp.exportedAt * 1000).toLocaleString() : '' }}
          <template v-if="epgp.exportedBy"> by {{ epgp.exportedBy }}</template>
        </div>
        <div v-if="epgpResult" class="raid-meta">{{ epgpResult }}</div>
        <p v-if="epgpError" class="raid-error">{{ epgpError }}</p>
      </div>
      <div class="raid-actions">
        <button
          class="btn accent"
          :disabled="!epgp || epgpSyncing"
          @click="withSignIn('Sign in with Discord to upload EPGP.', uploadEpgp)"
        >
          {{ epgpSyncing ? 'Uploading…' : epgpError ? 'Retry' : 'Upload EPGP' }}
        </button>
      </div>
    </div>

    <p v-if="!loading && !rows.length && !loadError" class="empty">
      Nothing recorded yet. SoT records a raid by itself and it shows here once it's finished
      (or after /sotraid end) and you've logged out or reloaded.
    </p>

    <template v-for="group in [
      { title: 'Raids', list: raids },
      { title: 'Dungeons', list: dungeons },
    ]" :key="group.title">
      <h3 v-if="group.list.length" class="section-title">{{ group.title }}</h3>
      <div v-if="group.list.length" class="raid-list">
        <div v-for="row in group.list" :key="row.raid.raidId" class="raid-card" :class="{ ignored: row.ignored }">
          <div>
            <div class="raid-title">
              <span class="zone">{{ row.summary.zone }}</span>
              <span class="difficulty">{{ row.summary.difficulty }}</span>
              <span class="badge" :class="state(row).tone">{{ state(row).text }}</span>
            </div>
            <div class="raid-meta">{{ row.summary.start }} – {{ row.summary.end }}</div>
            <div class="raid-meta">
              {{ row.summary.playerCount }} players · {{ row.summary.bossKillCount }} boss kills ·
              {{ row.raid.lootJson ? 'loot council data included' : 'no loot council data' }}
            </div>
            <p v-if="row.syncError" class="raid-error">{{ row.syncError }}</p>
          </div>
          <div class="raid-actions">
            <template v-if="!row.ignored && !row.synced">
              <label v-if="row.summary.kind === 'raid'" class="main-toggle">
                <input v-model="row.isMain" type="checkbox" :disabled="row.syncing" />
                Main raid
              </label>
              <button
                class="btn accent"
                :disabled="row.syncing || !!batch"
                @click="withSignIn('Sign in with Discord to upload raids.', () => uploadRow(row))"
              >
                {{ row.syncing ? 'Uploading…' : row.syncError ? 'Retry' : 'Upload' }}
              </button>
            </template>
            <button
              v-if="!row.synced"
              class="btn"
              :disabled="row.ignoring || row.syncing || !!batch"
              @click="toggleIgnore(row)"
            >
              {{ row.ignoring ? 'Working…' : row.ignored ? 'Unignore' : 'Ignore' }}
            </button>
          </div>
        </div>
      </div>
    </template>
  </div>
</template>
