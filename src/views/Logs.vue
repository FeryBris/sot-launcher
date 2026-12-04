<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import * as api from '../api'
import { formatDateTime } from '../format'
import { errorText, withSignIn } from '../store'
import PageHelp from '../components/PageHelp.vue'
import type { SyncableCombatLogSession } from '../types'

interface SessionRow {
  session: SyncableCombatLogSession
  syncing: boolean
  syncError: string
  synced: boolean
  ignoring: boolean
  ignored: boolean
  /** Separate from syncError, so a failed Ignore doesn't turn the Upload
   *  button into "Retry". */
  ignoreError: string
}

const rows = ref<SessionRow[]>([])
const loading = ref(true)
const loadError = ref('')
const reprocessing = ref(false)
const reprocessError = ref('')
/** What the last "Reprocess whole log" found - shown next to the button. */
const reprocessResult = ref('')

function toRow(session: SyncableCombatLogSession): SessionRow {
  return {
    session,
    syncing: false,
    syncError: '',
    synced: session.alreadySynced,
    ignoring: false,
    ignored: session.isIgnored,
    ignoreError: '',
  }
}

async function load() {
  loading.value = true
  loadError.value = ''
  try {
    const sessions = await api.getCapturedCombatSessions()
    // Newest first - matches Raids' convention of most-recent-activity-first.
    rows.value = sessions.map(toRow).sort((a, b) => b.session.endTimeMs - a.session.endTimeMs)
  } catch (e) {
    loadError.value = errorText(e)
  } finally {
    loading.value = false
  }
}

onMounted(async () => {
  await load()
  // Fire-and-forget, same convention as App.vue's own listeners - this
  // view stays mounted (v-show, not v-if) for the app's whole lifetime,
  // so there's no unmount to unlisten on.
  await api.onCombatLogSessionCompleted((session) => {
    // A freshly captured session is never already-synced/ignored - the
    // watcher only just finalized it, so there's been no chance to do either.
    rows.value.unshift(toRow({ ...session, alreadySynced: false, isIgnored: false }))
  })
})

const hasRows = computed(() => rows.value.length > 0)
const activeRows = computed(() => rows.value.filter((r) => !r.ignored))
const ignoredRows = computed(() => rows.value.filter((r) => r.ignored))

/** Discards the saved checkpoint and reprocesses the whole current combat
 *  log as historical backlog - see api.reprocessCombatLog's doc comment
 *  for why this needs a manual trigger (a checkpoint saved by an older
 *  launcher build otherwise silently blocks it forever). */
async function reprocess() {
  reprocessing.value = true
  reprocessError.value = ''
  reprocessResult.value = ''
  const before = rows.value.length
  try {
    await api.reprocessCombatLog()
    // Reprocessing runs on a background thread and takes a moment for a
    // large log - give it a beat before refreshing so the first load
    // isn't just an empty in-progress state.
    await new Promise((resolve) => setTimeout(resolve, 1500))
    await load()
    const found = rows.value.length - before
    reprocessResult.value =
      found > 0
        ? `Done: ${found} new session(s) found.`
        : 'Done: no new sessions in the current log. A big log may still be reading - press Refresh in a moment.'
  } catch (e) {
    reprocessError.value = errorText(e)
  } finally {
    reprocessing.value = false
  }
}

function formatDuration(sec: number): string {
  const m = Math.floor(sec / 60)
  const s = Math.round(sec % 60)
  return m > 0 ? `${m}m ${s}s` : `${s}s`
}

/** startTimeMs/endTimeMs are real epoch milliseconds - the log itself has
 *  no year, so the Rust side guesses it from today's date (see
 *  combat_log_parser.rs's guess_year), accurate as long as this log isn't
 *  over a year old. */
function formatWhen(ms: number): string {
  return formatDateTime(new Date(ms))
}

async function syncRow(row: SessionRow) {
  row.syncing = true
  row.syncError = ''
  try {
    await api.syncCombatSessionToWeb(row.session.sessionId)
    row.synced = true
  } catch (e) {
    row.syncError = errorText(e)
  } finally {
    row.syncing = false
  }
}

async function toggleIgnore(row: SessionRow) {
  row.ignoring = true
  row.ignoreError = ''
  try {
    await api.setCombatSessionIgnored(row.session.sessionId, !row.ignored)
    row.ignored = !row.ignored
  } catch (e) {
    row.ignoreError = errorText(e)
  } finally {
    row.ignoring = false
  }
}
</script>

<template>
  <div class="logs page">
    <div class="header">
      <h1>Logs</h1>
      <div class="header-actions">
        <button
          class="refresh-btn"
          :disabled="reprocessing"
          title="Discards the saved read position and reprocesses the whole current combat log from the start - use this if sessions you know are in the file aren't showing up"
          @click="reprocess"
        >
          {{ reprocessing ? 'Reprocessing…' : 'Reprocess whole log' }}
        </button>
        <button class="refresh-btn" :disabled="loading" @click="load">
          {{ loading ? 'Loading…' : 'Refresh' }}
        </button>
        <PageHelp title="Logs">
          <h3>What's here</h3>
          <p>
            Each play session from your combat log shows up here once you stop playing for a few
            minutes. Turn combat logging on in game with <code>/combatlog</code>.
          </p>
          <h3>Uploading</h3>
          <p>
            Press <strong>Upload log</strong> to put a session on the guild website, where its
            bosses, pulls and players are worked out. <strong>Ignore</strong> hides a session you
            don't want uploaded; it moves to the Ignored list and can be brought back.
          </p>
          <h3>Missing sessions?</h3>
          <p>
            <strong>Reprocess whole log</strong> reads the current combat log again from the start.
            Use it when a session you know is in the file doesn't show up.
          </p>
        </PageHelp>
      </div>
    </div>
    <p v-if="reprocessError" class="hint error">{{ reprocessError }}</p>
    <p v-else-if="reprocessResult" class="hint">{{ reprocessResult }}</p>

    <p v-if="loadError" class="empty error">{{ loadError }}</p>
    <p v-else-if="!loading && !hasRows" class="empty">
      No sessions captured yet. Make sure combat logging is enabled in-game, then run a dungeon or
      raid pull.
    </p>

    <template v-else>
      <div class="log-list">
        <div
          v-for="row in activeRows"
          :key="row.session.sessionId"
          class="log-card"
          :class="{ synced: row.synced }"
        >
          <div class="log-main">
            <div class="log-title">
              <span class="npc-name">{{ formatWhen(row.session.startTimeMs) }}</span>
            </div>
            <div class="log-meta">
              {{ formatDuration((row.session.endTimeMs - row.session.startTimeMs) / 1000) }} ·
              {{ row.session.lineCount.toLocaleString() }} lines
            </div>
            <p v-if="row.syncError" class="log-error">{{ row.syncError }}</p>
            <p v-if="row.ignoreError" class="log-error">{{ row.ignoreError }}</p>
          </div>

          <div class="log-actions">
            <button
              class="sync-btn"
              :disabled="row.synced || row.syncing"
              @click="withSignIn('Sign in with Discord to upload logs.', () => syncRow(row))"
            >
              {{ row.synced ? 'Uploaded' : row.syncing ? 'Uploading…' : row.syncError ? 'Retry' : 'Upload log' }}
            </button>
            <button class="ignore-btn" :disabled="row.ignoring" @click="toggleIgnore(row)">
              {{ row.ignoring ? 'Working…' : 'Ignore' }}
            </button>
          </div>
        </div>
        <p v-if="activeRows.length === 0" class="empty">All captured sessions are ignored.</p>
      </div>

      <template v-if="ignoredRows.length">
        <h2 class="section-heading">Ignored ({{ ignoredRows.length }})</h2>
        <div class="log-list">
          <div
            v-for="row in ignoredRows"
            :key="row.session.sessionId"
            class="log-card ignored"
          >
            <div class="log-main">
              <div class="log-title">
                <span class="npc-name">{{ formatWhen(row.session.startTimeMs) }}</span>
              </div>
              <div class="log-meta">
                {{ formatDuration((row.session.endTimeMs - row.session.startTimeMs) / 1000) }} ·
                {{ row.session.lineCount.toLocaleString() }} lines
              </div>
              <p v-if="row.ignoreError" class="log-error">{{ row.ignoreError }}</p>
            </div>

            <div class="log-actions">
              <button class="ignore-btn" :disabled="row.ignoring" @click="toggleIgnore(row)">
                {{ row.ignoring ? 'Working…' : 'Unignore' }}
              </button>
            </div>
          </div>
        </div>
      </template>
    </template>
  </div>
</template>

<style scoped>
/* Padding, h1, buttons and hints: page.css. */
.intro {
  margin: 10px 0 16px;
  font-size: 13px;
  line-height: 1.5;
  color: var(--text-dim);
}

.intro code {
  background: var(--bg-panel);
  padding: 1px 5px;
  border-radius: 4px;
}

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

.log-card.synced {
  opacity: 0.6;
}

.log-card.ignored {
  opacity: 0.5;
}

.section-heading {
  font-size: 12px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: var(--text-dim);
  margin: 20px 0 10px;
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

.log-meta {
  font-size: 11px;
  color: var(--text-dim);
  margin-top: 4px;
}

.log-error {
  margin: 6px 0 0;
  font-size: 11px;
  font-weight: 600;
  color: var(--danger);
}

.log-actions {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 8px;
  flex-shrink: 0;
}

.sync-btn {
  background: var(--accent);
  color: #062028;
  border: none;
  border-radius: var(--radius);
  padding: 8px 16px;
  font-size: 12px;
  font-weight: 700;
  white-space: nowrap;
}

.sync-btn:disabled {
  opacity: 0.6;
  cursor: default;
}

.ignore-btn {
  background: transparent;
  color: var(--text-dim);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 8px 16px;
  font-size: 12px;
  font-weight: 600;
  white-space: nowrap;
}

.ignore-btn:hover:not(:disabled) {
  border-color: var(--accent-dim);
  color: var(--text);
}

.ignore-btn:disabled {
  opacity: 0.6;
  cursor: default;
}
</style>
