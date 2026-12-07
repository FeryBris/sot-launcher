<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import * as api from '../api'
import { dayKey, formatDateTime, formatDayHeading, formatTime } from '../format'
import { confirmCleanUpFights, errorText, setAutoUpload, store, withSignIn } from '../store'
import PageHelp from '../components/PageHelp.vue'
import type { ForeverEncounter, ForeverFight } from '../types'

const fights = ref<ForeverFight[]>([])
const lastError = ref<string | null>(null)
const loading = ref(true)
const loadError = ref('')
/** The boss being fought right now (cleared when its fight is stored). */
const live = ref<ForeverEncounter | null>(null)
const fetching = ref(false)
const fetchResult = ref('')
const working = ref(false)
/** Keys of the checked fights. */
const checked = ref<Set<string>>(new Set())

async function load() {
  loading.value = true
  loadError.value = ''
  try {
    const result = await api.getForeverFights()
    fights.value = result.fights
    lastError.value = result.lastError
    // Drop checks of fights that left the waiting list.
    const waitingKeys = new Set(waiting.value.map((f) => f.key))
    checked.value = new Set([...checked.value].filter((k) => waitingKeys.has(k)))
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
    fetching.value = false
    fetchResult.value = count > 0 ? `${count} fight(s) found - pick which to upload.` : 'No new fights in the older logs.'
    load()
  })
})

/** Not uploaded yet: fetched (waiting for the player) or queued. */
const waiting = computed(() => fights.value.filter((f) => f.status === 'fetched' || f.status === 'pending'))
const uploaded = computed(() => fights.value.filter((f) => f.status === 'uploaded'))
const ignored = computed(() => fights.value.filter((f) => f.status === 'ignored'))
const pendingCount = computed(() => fights.value.filter((f) => f.status === 'pending').length)

const allChecked = computed(() => waiting.value.length > 0 && checked.value.size === waiting.value.length)
const someChecked = computed(() => checked.value.size > 0 && !allChecked.value)

function toggleAll(on: boolean) {
  checked.value = on ? new Set(waiting.value.map((f) => f.key)) : new Set()
}

function toggle(key: string, on: boolean) {
  const next = new Set(checked.value)
  if (on) next.add(key)
  else next.delete(key)
  checked.value = next
}

async function fetchOlder() {
  fetching.value = true
  fetchResult.value = ''
  try {
    await api.importForeverLogs()
  } catch (e) {
    fetching.value = false
    fetchResult.value = errorText(e)
  }
}

async function run(action: () => Promise<void>) {
  working.value = true
  try {
    await action()
    checked.value = new Set()
    await load()
  } catch (e) {
    fetchResult.value = errorText(e)
  } finally {
    working.value = false
  }
}

function uploadChecked() {
  const keys = [...checked.value]
  withSignIn('Sign in with Discord to upload fights.', () => run(() => api.uploadForeverFights(keys)))
}

function uploadAll() {
  withSignIn('Sign in with Discord to upload fights.', () => run(() => api.uploadForeverFights()))
}

function ignoreChecked() {
  const keys = [...checked.value]
  run(() => api.setForeverFightsIgnored(keys, true))
}

async function cleanUp() {
  const count = waiting.value.length + ignored.value.length
  if (!(await confirmCleanUpFights(count))) return
  fetchResult.value = ''
  await run(() => api.cleanUpForeverFights())
}

function unignore(key: string) {
  run(() => api.setForeverFightsIgnored([key], false))
}

/** One instance on one day: its pulls in time order. */
interface InstanceColumn {
  zone: string
  fights: ForeverFight[]
}
interface DayGroup {
  key: string
  heading: string
  columns: InstanceColumn[]
}

/**
 * Date blocks (newest day first), each with a column per instance in the
 * order they were entered that day (owner, 2026-12-08). Every fight is in
 * it - not uploaded, uploaded and ignored - marked by its status.
 */
const days = computed<DayGroup[]>(() => {
  const byDay = new Map<string, ForeverFight[]>()
  for (const f of fights.value) {
    const key = dayKey(new Date(f.startedAtMs))
    if (!byDay.has(key)) byDay.set(key, [])
    byDay.get(key)!.push(f)
  }
  return [...byDay.entries()]
    .sort(([a], [b]) => b.localeCompare(a))
    .map(([key, dayFights]) => {
      dayFights.sort((a, b) => a.startedAtMs - b.startedAtMs)
      const columns = new Map<string, ForeverFight[]>()
      for (const f of dayFights) {
        const zone = f.zone ?? 'Unknown zone'
        if (!columns.has(zone)) columns.set(zone, [])
        columns.get(zone)!.push(f)
      }
      return {
        key,
        heading: formatDayHeading(new Date(dayFights[0].startedAtMs)),
        columns: [...columns.entries()].map(([zone, list]) => ({ zone, fights: list })),
      }
    })
})

const isWaiting = (f: ForeverFight) => f.status === 'fetched' || f.status === 'pending'

/** A column's own checkbox: its fights not uploaded yet. */
function columnWaiting(column: InstanceColumn): ForeverFight[] {
  return column.fights.filter(isWaiting)
}

function columnState(column: InstanceColumn): 'all' | 'some' | 'none' {
  const keys = columnWaiting(column).map((f) => f.key)
  const n = keys.filter((k) => checked.value.has(k)).length
  return n === 0 ? 'none' : n === keys.length ? 'all' : 'some'
}

function toggleColumn(column: InstanceColumn, on: boolean) {
  const next = new Set(checked.value)
  for (const f of columnWaiting(column)) {
    if (on) next.add(f.key)
    else next.delete(f.key)
  }
  checked.value = next
}

function columnSummary(column: InstanceColumn): string {
  const kills = column.fights.filter((f) => f.outcome === 'kill').length
  const wipes = column.fights.filter((f) => f.outcome === 'wipe').length
  const first = formatTime(new Date(column.fights[0].startedAtMs))
  const last = formatTime(new Date(column.fights[column.fights.length - 1].endedAtMs))
  return `${first}–${last} · ${kills} kill${kills === 1 ? '' : 's'}${wipes ? ` · ${wipes} wipe${wipes === 1 ? '' : 's'}` : ''}`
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
const STATUS_TEXT = {
  fetched: 'Not uploaded',
  pending: 'Uploading',
  ignored: 'Ignored',
  uploaded: 'Uploaded',
} as const

/** A queued fight whose last upload failed isn't "Uploading". */
function statusText(f: ForeverFight): string {
  return f.status === 'pending' && lastError.value ? 'Upload failed, retrying' : STATUS_TEXT[f.status]
}
</script>

<template>
  <div class="logs page">
    <div class="header">
      <h1>Logs</h1>
      <div class="header-actions">
        <button
          class="refresh-btn"
          :disabled="fetching"
          title="Reads the boss fights out of your older combat log files (each file once); you pick which to upload"
          @click="fetchOlder"
        >
          {{ fetching ? 'Reading old logs…' : 'Fetch older logs' }}
        </button>
        <button
          class="refresh-btn"
          :disabled="working || fetching || (waiting.length === 0 && ignored.length === 0 && !lastError)"
          title="Deletes the fights not uploaded and forgets which older logs were fetched (uploaded fights stay)"
          @click="cleanUp"
        >
          Clean up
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
          <p>
            Pulls are grouped by day, newest first, with a column for each raid or dungeon you
            were in that day. A column's checkbox picks all its pulls not uploaded yet; uploaded
            and ignored pulls stay in their column, greyed out.
          </p>
          <h3>Uploading</h3>
          <p>
            With <strong>Upload live fights automatically</strong> on, each fight uploads as soon as
            it ends - a kill, a wipe, or <strong>Incomplete</strong> when it ended without the game
            saying how (you left or disconnected) - and the website shows the pull while it's going.
            Off, fights wait in the list and nothing is sent until you upload them. Everyone in the
            group uploads; the website keeps one copy.
          </p>
          <h3>Older logs</h3>
          <p>
            <strong>Fetch older logs</strong> reads your earlier combat log files once. Tick the
            fights to upload, or <strong>Ignore</strong> the ones you don't want on the website.
            <strong>Clean up</strong> deletes every fight not uploaded and lets you fetch the older
            logs again. Uploaded fights are remembered and never fetched twice.
          </p>
        </PageHelp>
      </div>
    </div>

    <label class="checkbox-row">
      <input
        type="checkbox"
        :checked="!store.settings.autoUploadFightsOff"
        @change="setAutoUpload('fights', ($event.target as HTMLInputElement).checked)"
      />
      Upload live fights automatically
    </label>

    <p v-if="fetchResult" class="hint">{{ fetchResult }}</p>
    <p v-if="live" class="live">
      Recording: <strong>{{ live.name }}</strong> - pull started {{ formatDateTime(new Date(live.startedAtMs)) }}
    </p>
    <p v-if="lastError && pendingCount > 0" class="hint error">
      {{ pendingCount }} fight(s) couldn't upload: {{ lastError }}
    </p>

    <p v-if="loadError" class="empty error">{{ loadError }}</p>
    <p v-else-if="!loading && fights.length === 0" class="empty">
      No fights yet. Pull a boss in a raid or dungeon with the SoT addon enabled.
    </p>

    <template v-else>
      <div class="toolbar">
        <label class="check-all">
          <input
            type="checkbox"
            :checked="allChecked"
            :indeterminate="someChecked"
            :disabled="waiting.length === 0"
            @change="toggleAll(($event.target as HTMLInputElement).checked)"
          />
          {{
            checked.size > 0
              ? `${checked.size} checked`
              : `Not uploaded: ${waiting.length} · Uploaded: ${uploaded.length}${ignored.length ? ` · Ignored: ${ignored.length}` : ''}`
          }}
        </label>
        <div class="toolbar-actions">
          <button class="ghost-btn" :disabled="working || checked.size === 0" @click="ignoreChecked">Ignore</button>
          <button class="ghost-btn" :disabled="working || checked.size === 0" @click="uploadChecked">
            Upload checked{{ checked.size ? ` (${checked.size})` : '' }}
          </button>
          <button class="sync-btn" :disabled="working || waiting.length === 0" @click="uploadAll">Upload all</button>
        </div>
      </div>

      <section v-for="day in days" :key="day.key" class="day">
        <h2 class="day-heading">{{ day.heading }}</h2>
        <div class="instances">
          <div v-for="column in day.columns" :key="column.zone" class="instance">
            <label class="instance-head" :class="{ selectable: columnWaiting(column).length > 0 }">
              <input
                v-if="columnWaiting(column).length > 0"
                type="checkbox"
                :checked="columnState(column) === 'all'"
                :indeterminate="columnState(column) === 'some'"
                @change="toggleColumn(column, ($event.target as HTMLInputElement).checked)"
              />
              <span class="instance-text">
                <span class="instance-name">{{ column.zone }}</span>
                <span class="instance-meta">{{ columnSummary(column) }}</span>
              </span>
            </label>
            <ul class="pulls">
              <li v-for="f in column.fights" :key="f.key">
                <label class="pull" :class="[f.status, { selectable: isWaiting(f) }]">
                  <input
                    v-if="isWaiting(f)"
                    type="checkbox"
                    :checked="checked.has(f.key)"
                    @change="toggle(f.key, ($event.target as HTMLInputElement).checked)"
                  />
                  <span v-else class="check-space" />
                  <span class="pull-main">
                    <span class="pull-title">
                      <span class="npc-name">{{ bosses(f) }}</span>
                      <span class="outcome" :class="f.outcome">{{ OUTCOME_TEXT[f.outcome] }}</span>
                    </span>
                    <span class="pull-meta">
                      {{ formatTime(new Date(f.startedAtMs)) }} · {{ duration(f) }}
                      <template v-if="!isWaiting(f) || f.status === 'pending'"> · {{ statusText(f) }}</template>
                    </span>
                  </span>
                  <button
                    v-if="f.status === 'ignored'"
                    class="link-btn"
                    :disabled="working"
                    @click.prevent="unignore(f.key)"
                  >
                    Unignore
                  </button>
                </label>
              </li>
            </ul>
          </div>
        </div>
      </section>
    </template>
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

.checkbox-row,
.check-all {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 13px;
  color: var(--text);
}

.checkbox-row {
  margin: 0 0 16px;
}

.toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin: 0 0 10px;
  padding: 0 16px;
}

.toolbar-actions {
  display: flex;
  gap: 8px;
}

.ghost-btn {
  background: transparent;
  color: var(--text-dim);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 7px 14px;
  font-size: 12px;
  font-weight: 600;
  white-space: nowrap;
}

.ghost-btn:hover:not(:disabled) {
  border-color: var(--accent-dim);
  color: var(--text);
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

.ghost-btn:disabled,
.sync-btn:disabled {
  opacity: 0.5;
  cursor: default;
}


input[type='checkbox'] {
  width: 15px;
  height: 15px;
  accent-color: var(--accent);
  flex-shrink: 0;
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

.day {
  margin-bottom: 22px;
}

.day-heading {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 12px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: var(--text-dim);
  margin: 0 0 10px;
}

.day-heading::after {
  content: '';
  flex: 1;
  height: 1px;
  background: var(--border);
}

/* One column per instance, wrapping when the window is narrow. */
.instances {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
  gap: 10px;
  align-items: start;
}

.instance {
  background: var(--bg-panel);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  overflow: hidden;
}

.instance-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 10px 12px;
  border-bottom: 1px solid var(--border);
}

.instance-text {
  display: flex;
  flex-direction: column;
  min-width: 0;
}

.instance-name {
  font-size: 13px;
  font-weight: 700;
  color: var(--text);
}

.instance-meta {
  font-size: 11px;
  color: var(--text-dim);
  margin-top: 2px;
}

.pulls {
  list-style: none;
  margin: 0;
  padding: 4px 0;
}

.pull {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 12px;
}

.selectable {
  cursor: pointer;
}

.pull.selectable:hover,
.instance-head.selectable:hover {
  background: rgba(255, 255, 255, 0.03);
}

.pull.uploaded,
.pull.ignored {
  opacity: 0.55;
}

.check-space {
  width: 15px;
  flex-shrink: 0;
}

.pull-main {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
}

.pull-title {
  display: flex;
  align-items: baseline;
  gap: 6px;
}

.npc-name {
  font-size: 13px;
  font-weight: 600;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.outcome {
  font-size: 10px;
  font-weight: 700;
  text-transform: uppercase;
  color: var(--text-dim);
  flex-shrink: 0;
}

.outcome.kill {
  color: var(--success);
}

.outcome.wipe {
  color: var(--danger);
}

.pull-meta {
  font-size: 11px;
  color: var(--text-dim);
  margin-top: 2px;
}

.link-btn {
  background: none;
  border: none;
  padding: 0;
  font-size: 11px;
  color: var(--accent);
  cursor: pointer;
  white-space: nowrap;
}

.link-btn:disabled {
  opacity: 0.5;
  cursor: default;
}
</style>
