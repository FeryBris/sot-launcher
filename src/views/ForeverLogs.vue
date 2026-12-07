<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import * as api from '../api'
import { formatDateTime } from '../format'
import { errorText } from '../store'
import PageHelp from '../components/PageHelp.vue'
import type { ForeverEncounter, ForeverFight } from '../types'

const fights = ref<ForeverFight[]>([])
const lastError = ref<string | null>(null)
const loading = ref(true)
const loadError = ref('')
/** The boss being fought right now (cleared when its fight is queued). */
const live = ref<ForeverEncounter | null>(null)
const importing = ref(false)
const importResult = ref('')

async function load() {
  loading.value = true
  loadError.value = ''
  try {
    const result = await api.getForeverFights()
    fights.value = result.fights
    lastError.value = result.lastError
  } catch (e) {
    loadError.value = errorText(e)
  } finally {
    loading.value = false
  }
}

onMounted(async () => {
  await load()
  // This view stays mounted (v-show) for the app's lifetime: no unlisten.
  await api.onForeverFightsChanged(() => {
    live.value = null
    load()
  })
  await api.onForeverPullStarted((encounter) => {
    live.value = encounter
  })
  await api.onForeverImportFinished((count) => {
    importing.value = false
    importResult.value = count > 0 ? `${count} fight(s) queued for upload.` : 'No new fights in the older logs.'
    load()
  })
})

const pendingCount = computed(() => fights.value.filter((f) => f.status === 'pending').length)

async function importPast() {
  importing.value = true
  importResult.value = ''
  try {
    await api.importForeverLogs()
  } catch (e) {
    importing.value = false
    importResult.value = errorText(e)
  }
}

async function retry() {
  await api.uploadForeverFights()
}

function duration(f: ForeverFight): string {
  const sec = Math.round((f.endedAtMs - f.startedAtMs) / 1000)
  const m = Math.floor(sec / 60)
  return m > 0 ? `${m}m ${sec % 60}s` : `${sec}s`
}

function bosses(f: ForeverFight): string {
  return f.encounters.map((e) => e.name).join(' + ')
}

const OUTCOME_TEXT = { kill: 'Kill', wipe: 'Wipe', incomplete: 'Incomplete' } as const
</script>

<template>
  <div class="logs page">
    <div class="header">
      <h1>Logs</h1>
      <div class="header-actions">
        <button
          class="refresh-btn"
          :disabled="importing"
          title="Cuts the boss fights out of your older combat log files (each file once) and uploads them"
          @click="importPast"
        >
          {{ importing ? 'Reading old logs…' : 'Upload older logs' }}
        </button>
        <button class="refresh-btn" :disabled="loading" @click="load">
          {{ loading ? 'Loading…' : 'Refresh' }}
        </button>
        <PageHelp title="Logs">
          <h3>What's here</h3>
          <p>
            Every boss pull in a raid or dungeon, read live from your combat log. The SoT addon
            turns combat logging on inside instances, so there's nothing to switch on.
          </p>
          <h3>Uploading</h3>
          <p>
            Each fight uploads by itself as soon as it ends - a kill, a wipe, or
            <strong>Incomplete</strong> when it ended without the game saying how (you left or
            disconnected). Fights wait here while you're offline or signed out and go up later.
            Everyone in the group uploads; the website keeps one copy.
          </p>
          <h3>Older logs</h3>
          <p>
            <strong>Upload older logs</strong> reads your earlier combat log files once and uploads
            the fights in them.
          </p>
        </PageHelp>
      </div>
    </div>

    <p v-if="importResult" class="hint">{{ importResult }}</p>
    <p v-if="live" class="live">
      Recording: <strong>{{ live.name }}</strong> - pull started {{ formatDateTime(new Date(live.startedAtMs)) }}
    </p>
    <p v-if="lastError && pendingCount > 0" class="hint error">
      {{ pendingCount }} fight(s) waiting: {{ lastError }}
      <button class="link-btn" @click="retry">Retry now</button>
    </p>

    <p v-if="loadError" class="empty error">{{ loadError }}</p>
    <p v-else-if="!loading && fights.length === 0" class="empty">
      No fights yet. Pull a boss in a raid or dungeon with the SoT addon enabled.
    </p>

    <div v-else class="log-list">
      <div v-for="f in fights" :key="f.key" class="log-card" :class="{ done: f.status === 'uploaded' }">
        <div class="log-main">
          <div class="log-title">
            <span class="npc-name">{{ bosses(f) }}</span>
            <span class="outcome" :class="f.outcome">{{ OUTCOME_TEXT[f.outcome] }}</span>
          </div>
          <div class="log-meta">
            {{ f.zone ?? 'Unknown zone' }} · {{ formatDateTime(new Date(f.startedAtMs)) }} · {{ duration(f) }}
          </div>
        </div>
        <span class="status">{{ f.status === 'uploaded' ? 'Uploaded' : 'Waiting to upload' }}</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
/* Padding, h1, buttons and hints: page.css. */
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

.hint {
  margin: 10px 0 16px;
  font-size: 12px;
  line-height: 1.5;
  color: var(--text-dim);
}

.hint.error {
  color: var(--danger);
}

.link-btn {
  background: none;
  border: none;
  color: var(--accent);
  font-size: 12px;
  font-weight: 600;
  padding: 0 4px;
}

.live {
  margin: 0 0 16px;
  padding: 10px 14px;
  border: 1px solid var(--accent-dim);
  border-radius: var(--radius);
  font-size: 13px;
  color: var(--text);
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

.log-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.log-card {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  background: var(--bg-panel);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 14px 16px;
}

.log-card.done {
  opacity: 0.7;
}

.log-title {
  display: flex;
  align-items: baseline;
  gap: 8px;
}

.npc-name {
  font-size: 14px;
  font-weight: 700;
  color: var(--text);
}

.outcome {
  font-size: 11px;
  font-weight: 700;
  text-transform: uppercase;
  color: var(--text-dim);
}

.outcome.kill {
  color: var(--success);
}

.outcome.wipe {
  color: var(--danger);
}

.log-meta {
  font-size: 11px;
  color: var(--text-dim);
  margin-top: 4px;
}

.status {
  font-size: 12px;
  color: var(--text-dim);
  white-space: nowrap;
}
</style>
