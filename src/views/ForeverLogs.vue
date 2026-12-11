<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import * as api from '../api'
import { formatDayHeading, formatTime } from '../format'
import { confirmCleanUpFights, errorText, setAutoUpload, store, withSignIn } from '../store'
import PageHelp from '../components/PageHelp.vue'
import type { ForeverEncounter, ForeverFight } from '../types'

// Logs (owner, 2026-12-08): a compact card per run - one trip through a
// dungeon or raid - with its kills / wipes and one upload status; a click
// shows its pulls. The run going on now is on top, open, with every boss
// known for that instance marked killed / wipe / in progress / not yet.

const fights = ref<ForeverFight[]>([])
const lastError = ref<string | null>(null)
const loading = ref(true)
const loadError = ref('')
/** The boss being fought right now (cleared when its fight is stored). */
const live = ref<ForeverEncounter | null>(null)
const fetching = ref(false)
const fetchResult = ref('')
const working = ref(false)
const expanded = ref<Set<string>>(new Set())
/** When the player left an instance (by instance id): its run is over.
 *  Kept across restarts (localStorage), so an ended run stays ended. */
const LEFT_KEY = 'foreverLeftAt'
const leftAt = ref<Map<number | null, number>>(
  new Map(
    (JSON.parse(localStorage.getItem(LEFT_KEY) ?? '[]') as [number | null, number][]).filter(
      ([, at]) => Date.now() - at < 24 * 60 * 60 * 1000,
    ),
  ),
)
function markLeft(instanceId: number | null, at: number) {
  leftAt.value = new Map(leftAt.value).set(instanceId, at)
  localStorage.setItem(LEFT_KEY, JSON.stringify([...leftAt.value]))
}

/** "End run": the run going on now is over (left the instance, logged off
 *  inside, done for the night) - here and on the website. A new pull opens
 *  it again. */
async function endRun(run: Run) {
  markLeft(run.instanceId, Math.max(Date.now(), run.endMs))
  if (live.value?.instanceId === run.instanceId) live.value = null
  try {
    await api.endForeverRun(run.instanceId, run.instanceUid, run.zone)
  } catch (e) {
    lastError.value = errorText(e)
  }
}
/** Ticks, so a run stops being "now" without a reload. */
const now = ref(Date.now())
let ticker: ReturnType<typeof setInterval> | undefined

/** Pulls further apart than this start a new run (as the website's dungeon runs). */
const RUN_GAP_MS = 60 * 60 * 1000
/** The newest run counts as going on until this long after its last pull. */
const ONGOING_MS = 30 * 60 * 1000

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
  ticker = setInterval(() => (now.value = Date.now()), 30_000)
  await load()
  // This view stays mounted (v-show) for the app's lifetime: no unlisten.
  await api.onForeverFightsChanged(() => {
    live.value = null
    load()
  })
  await api.onForeverPullStarted((encounter) => {
    live.value = encounter
  })
  await api.onForeverInstanceLeft((e) => {
    markLeft(e.instanceId, e.leftAtMs)
    if (live.value?.instanceId === e.instanceId) live.value = null
  })
  await api.onForeverImportFinished((count) => {
    fetching.value = false
    fetchResult.value =
      count === 0
        ? 'No new fights in the older logs.'
        : store.settings.autoUploadFightsOff
          ? `${count} fight(s) found - upload or ignore them below.`
          : `${count} fight(s) found - uploading.`
    load()
  })
})

onUnmounted(() => clearInterval(ticker))

const isWaiting = (f: ForeverFight) => f.status === 'fetched'
const waitingCount = computed(() => fights.value.filter(isWaiting).length)
const ignored = computed(() => fights.value.filter((f) => f.status === 'ignored'))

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
    await load()
  } catch (e) {
    fetchResult.value = errorText(e)
  } finally {
    working.value = false
  }
}

function upload(keys?: string[]) {
  withSignIn('Sign in with Discord to upload fights.', () => run(() => api.uploadForeverFights(keys)))
}

function ignore(keys: string[], on: boolean) {
  run(() => api.setForeverFightsIgnored(keys, on))
}

async function cleanUp() {
  const count = waitingCount.value + ignored.value.length
  if (!(await confirmCleanUpFights(count))) return
  fetchResult.value = ''
  await run(() => api.cleanUpForeverFights())
}

interface Run {
  key: string
  zone: string
  instanceId: number | null
  instanceUid: number | null
  fights: ForeverFight[]
  startMs: number
  endMs: number
}

const instanceOf = (f: ForeverFight) => f.encounters[0]?.instanceId ?? null
const copyOf = (f: ForeverFight) => f.encounters.find((e) => e.instanceUid)?.instanceUid ?? null

/** Runs, newest first: the same instance, pulls under RUN_GAP_MS apart, in
 *  the same copy of it when known (a new group is a new run - Lower and
 *  Upper Blackrock Spire with two groups were one). */
const runs = computed<Run[]>(() => {
  const sorted = [...fights.value].sort((a, b) => a.startedAtMs - b.startedAtMs)
  const open = new Map<string, Run>()
  const all: Run[] = []
  for (const f of sorted) {
    const zone = f.zone ?? 'Unknown zone'
    const current = open.get(zone)
    const copy = copyOf(f)
    const sameCopy = !current?.instanceUid || !copy || current.instanceUid === copy
    if (current && sameCopy && f.startedAtMs - current.endMs < RUN_GAP_MS) {
      current.fights.push(f)
      current.endMs = Math.max(current.endMs, f.endedAtMs)
      current.instanceUid ??= copy
      continue
    }
    const fresh: Run = {
      key: f.key,
      zone,
      instanceId: instanceOf(f),
      instanceUid: copy,
      fights: [f],
      startMs: f.startedAtMs,
      endMs: f.endedAtMs,
    }
    open.set(zone, fresh)
    all.push(fresh)
  }
  return all.sort((a, b) => b.startMs - a.startMs)
})

/**
 * The run going on now: the one the live pull belongs to, or the newest
 * one if its last pull ended under ONGOING_MS ago and the player hasn't
 * left its instance since (forever-instance-left). A live pull in an
 * instance with no fight yet gets an empty run of its own.
 */
const ongoing = computed<Run | null>(() => {
  const l = live.value
  if (l) {
    const same = runs.value.find(
      (r) =>
        r.instanceId === l.instanceId &&
        (!r.instanceUid || !l.instanceUid || r.instanceUid === l.instanceUid) &&
        now.value - r.endMs < RUN_GAP_MS,
    )
    if (same) return same
    const named = fights.value.find((f) => instanceOf(f) === l.instanceId)?.zone
    return {
      key: 'live',
      zone: named ?? 'Current instance',
      instanceId: l.instanceId,
      instanceUid: l.instanceUid ?? null,
      fights: [],
      startMs: l.startedAtMs,
      endMs: l.startedAtMs,
    }
  }
  const newest = runs.value[0]
  // Left its instance since its last pull: over (back in, a new pull opens it again).
  const left = newest ? leftAt.value.get(newest.instanceId) : undefined
  if (!newest || (left !== undefined && left >= newest.endMs)) return null
  return now.value - newest.endMs < ONGOING_MS ? newest : null
})

const pastRuns = computed(() => runs.value.filter((r) => r.key !== ongoing.value?.key))

interface BossRow {
  name: string
  state: 'killed' | 'wipe' | 'live' | 'not-yet'
  wipes: number
}

/**
 * Every boss seen in this instance in any run (in the order they're
 * usually fought), with this run's state for each.
 */
function bossRows(run: Run): BossRow[] {
  const order = new Map<string, number[]>()
  for (const r of runs.value.filter((x) => x.instanceId === run.instanceId)) {
    const names = r.fights.flatMap((f) => f.encounters.map((e) => e.name))
    ;[...new Set(names)].forEach((name, i) => {
      if (!order.has(name)) order.set(name, [])
      order.get(name)!.push(i / Math.max(1, names.length))
    })
  }
  if (live.value && !order.has(live.value.name)) order.set(live.value.name, [1])
  const avg = (xs: number[]) => xs.reduce((a, b) => a + b, 0) / xs.length
  const names = [...order.entries()].sort((a, b) => avg(a[1]) - avg(b[1])).map(([n]) => n)

  return names.map((name) => {
    const encounters = run.fights.flatMap((f) => f.encounters).filter((e) => e.name === name)
    const wipes = encounters.filter((e) => e.success === false).length
    const killed = encounters.some((e) => e.success === true)
    const isLive = live.value?.name === name && run === ongoing.value
    return { name, wipes, state: isLive ? 'live' : killed ? 'killed' : wipes ? 'wipe' : 'not-yet' }
  })
}

const BOSS_STATE_TEXT = { killed: 'Killed', wipe: 'Wipe', live: 'In progress', 'not-yet': 'Not yet' } as const

function bossStateText(row: BossRow): string {
  if (row.state === 'killed' && row.wipes) return `Killed (${row.wipes} wipe${row.wipes === 1 ? '' : 's'})`
  if (row.state === 'wipe' && row.wipes > 1) return `${row.wipes} wipes`
  return BOSS_STATE_TEXT[row.state]
}

/** One upload status for the whole run. */
function uploadState(run: Run): { text: string; tone: 'ok' | 'busy' | 'warn' | 'error' | 'dim' } {
  const n = (status: ForeverFight['status']) => run.fights.filter((f) => f.status === status).length
  const pending = n('pending')
  const fetched = n('fetched')
  if (pending) {
    return lastError.value
      ? { text: `Upload failed, retrying (${pending})`, tone: 'error' }
      : { text: `Uploading ${pending}…`, tone: 'busy' }
  }
  if (fetched) return { text: `${fetched} not uploaded`, tone: 'warn' }
  if (run.fights.length && n('ignored') === run.fights.length) return { text: 'Ignored', tone: 'dim' }
  if (!run.fights.length) return { text: 'Recording', tone: 'busy' }
  return { text: 'Uploaded', tone: 'ok' }
}

function summary(run: Run): string {
  const kills = run.fights.filter((f) => f.outcome === 'kill').length
  const wipes = run.fights.filter((f) => f.outcome === 'wipe').length
  const span =
    run.fights.length > 0
      ? `${formatTime(new Date(run.startMs))}–${formatTime(new Date(run.endMs))}`
      : formatTime(new Date(run.startMs))
  return `${span} · ${kills} kill${kills === 1 ? '' : 's'}${wipes ? ` · ${wipes} wipe${wipes === 1 ? '' : 's'}` : ''}`
}

function toggle(run: Run) {
  const next = new Set(expanded.value)
  if (next.has(run.key)) next.delete(run.key)
  else next.add(run.key)
  expanded.value = next
}

const keysWith = (run: Run, status: ForeverFight['status']) =>
  run.fights.filter((f) => f.status === status).map((f) => f.key)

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
          v-if="waitingCount > 0"
          class="sync-btn"
          :disabled="working"
          @click="upload()"
        >
          Upload all ({{ waitingCount }})
        </button>
        <button
          class="refresh-btn"
          :disabled="fetching"
          title="Reads the boss fights out of your older combat log files (each file once)"
          @click="fetchOlder"
        >
          {{ fetching ? 'Reading old logs…' : 'Fetch older logs' }}
        </button>
        <button
          class="refresh-btn"
          :disabled="working || fetching || (waitingCount === 0 && ignored.length === 0 && !lastError)"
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
            A card per run - one trip through a dungeon or raid - newest first, with its kills,
            wipes and upload status. Click a card for its pulls. The run you're in now is on top,
            open, with every boss known for that instance: killed, wipe, in progress or not yet.
          </p>
          <h3>Uploading</h3>
          <p>
            With <strong>Upload fights automatically</strong> on, everything syncs: each fight
            uploads as soon as it ends - a kill, a wipe, or <strong>Incomplete</strong> when it
            ended without the game saying how (you left or disconnected) - and so do fights found
            in older logs. Off, fights wait on their card with <strong>Upload</strong> and
            <strong>Ignore</strong>. Everyone in the group uploads; the website merges the copies.
          </p>
          <h3>Older logs</h3>
          <p>
            <strong>Fetch older logs</strong> reads your earlier combat log files once.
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
      Upload fights automatically
    </label>

    <p v-if="fetchResult" class="hint">{{ fetchResult }}</p>
    <p v-if="lastError && fights.some((f) => f.status === 'pending')" class="hint error">
      Upload failed: {{ lastError }}
    </p>

    <p v-if="loadError" class="empty error">{{ loadError }}</p>
    <p v-else-if="!loading && fights.length === 0 && !live" class="empty">
      No fights yet. Pull a boss in a raid or dungeon with the SoT addon enabled.
    </p>

    <template v-else>
      <!-- The run going on now: open, every boss of the instance -->
      <section v-if="ongoing" class="current">
        <header class="current-head">
          <span class="live-dot" :class="{ on: !!live }" />
          <span class="card-text">
            <span class="card-name">{{ ongoing.zone }}</span>
            <span class="card-meta">{{ live ? 'Now' : 'Last pull ' + formatTime(new Date(ongoing.endMs)) }} · {{ summary(ongoing) }}</span>
          </span>
          <span class="upload-state" :class="uploadState(ongoing).tone">{{ uploadState(ongoing).text }}</span>
        </header>
        <ul class="boss-list">
          <li v-for="row in bossRows(ongoing)" :key="row.name" class="boss-row" :class="row.state">
            <span class="boss-name">{{ row.name }}</span>
            <span class="boss-state">{{ bossStateText(row) }}</span>
          </li>
        </ul>
        <div class="card-actions">
          <button class="link-btn end-run" title="Left the instance or done: stop showing it in progress" @click="endRun(ongoing)">
            End run
          </button>
          <template v-if="keysWith(ongoing, 'fetched').length">
            <button class="ghost-btn" :disabled="working" @click="ignore(keysWith(ongoing, 'fetched'), true)">Ignore</button>
            <button class="sync-btn" :disabled="working" @click="upload(keysWith(ongoing, 'fetched'))">Upload</button>
          </template>
        </div>
      </section>

      <!-- Past runs: compact cards -->
      <div class="cards">
        <article v-for="r in pastRuns" :key="r.key" class="card" :class="{ open: expanded.has(r.key) }">
          <button class="card-head" @click="toggle(r)">
            <span class="card-text">
              <span class="card-name">{{ r.zone }}</span>
              <span class="card-date">{{ formatDayHeading(new Date(r.startMs)) }}</span>
              <span class="card-meta">{{ summary(r) }}</span>
            </span>
            <span class="upload-state" :class="uploadState(r).tone">{{ uploadState(r).text }}</span>
          </button>

          <!-- Always rendered: opening slides it down (grid rows 0fr -> 1fr)
               and fades the pulls in one after another. -->
          <div class="reveal" :class="{ open: expanded.has(r.key) }" :inert="!expanded.has(r.key) || undefined">
            <div class="reveal-inner">
              <ul class="pulls">
                <li
                  v-for="(f, i) in r.fights"
                  :key="f.key"
                  class="pull"
                  :class="f.status"
                  :style="{ '--i': Math.min(i, 12) }"
                >
                  <span class="pull-title">
                    <span class="npc-name">{{ bosses(f) }}</span>
                    <span class="outcome" :class="f.outcome">{{ OUTCOME_TEXT[f.outcome] }}</span>
                  </span>
                  <span class="pull-meta">
                    {{ formatTime(new Date(f.startedAtMs)) }} · {{ duration(f) }} · {{ statusText(f) }}
                  </span>
                </li>
              </ul>
            </div>
          </div>

          <div
            v-if="keysWith(r, 'fetched').length || keysWith(r, 'ignored').length"
            class="card-actions"
          >
            <button
              v-if="keysWith(r, 'ignored').length"
              class="link-btn"
              :disabled="working"
              @click="ignore(keysWith(r, 'ignored'), false)"
            >
              Unignore
            </button>
            <template v-if="keysWith(r, 'fetched').length">
              <button class="ghost-btn" :disabled="working" @click="ignore(keysWith(r, 'fetched'), true)">Ignore</button>
              <button class="sync-btn" :disabled="working" @click="upload(keysWith(r, 'fetched'))">Upload</button>
            </template>
          </div>
        </article>
      </div>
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

.checkbox-row {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 13px;
  color: var(--text);
  margin: 0 0 16px;
}

.ghost-btn {
  background: transparent;
  color: var(--text-dim);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 5px 12px;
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
  padding: 6px 12px;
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

.empty {
  margin: 20px 0;
  font-size: 13px;
  color: var(--text-dim);
  text-align: center;
}

.empty.error {
  color: var(--danger);
}

/* The run going on now */
.current {
  background: var(--bg-panel);
  border: 1px solid var(--accent-dim);
  border-radius: var(--radius);
  margin-bottom: 18px;
  overflow: hidden;
}

.current-head {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 12px 14px;
  border-bottom: 1px solid var(--border);
}

.live-dot {
  width: 9px;
  height: 9px;
  border-radius: 50%;
  background: var(--text-dim);
  flex-shrink: 0;
}

.live-dot.on {
  background: var(--danger);
  box-shadow: 0 0 0 3px rgba(255, 80, 80, 0.2);
  animation: pulse 1.4s ease-in-out infinite;
}

@keyframes pulse {
  50% {
    opacity: 0.4;
  }
}

.boss-list {
  list-style: none;
  margin: 0;
  padding: 6px 0;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
}

.boss-row {
  display: flex;
  justify-content: space-between;
  gap: 10px;
  padding: 6px 14px;
  font-size: 13px;
}

.boss-name {
  color: var(--text);
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.boss-state {
  font-size: 10px;
  font-weight: 700;
  text-transform: uppercase;
  white-space: nowrap;
  color: var(--text-dim);
  align-self: center;
}

.boss-row.killed .boss-state {
  color: var(--success);
}

.boss-row.wipe .boss-state {
  color: var(--danger);
}

.boss-row.live .boss-state {
  color: var(--accent);
}

.boss-row.not-yet .boss-name {
  color: var(--text-dim);
  font-weight: 400;
}

/* Past runs: compact cards */
.cards {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
  gap: 10px;
  align-items: start;
}

.card {
  background: var(--bg-panel);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  overflow: hidden;
}

.card.open {
  border-color: var(--accent-dim);
}

.card-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 8px;
  width: 100%;
  padding: 10px 12px;
  background: none;
  border: none;
  color: inherit;
  text-align: left;
  cursor: pointer;
}

.card-head:hover {
  background: rgba(255, 255, 255, 0.03);
}

.card-text {
  display: flex;
  flex-direction: column;
  min-width: 0;
  flex: 1;
}

.card-name {
  font-size: 13px;
  font-weight: 700;
  color: var(--text);
}

.card-date,
.card-meta {
  font-size: 11px;
  color: var(--text-dim);
  margin-top: 2px;
}

.upload-state {
  font-size: 10px;
  font-weight: 700;
  text-transform: uppercase;
  white-space: nowrap;
  flex-shrink: 0;
}

.upload-state.ok {
  color: var(--success);
}

.upload-state.busy {
  color: var(--accent);
}

.upload-state.warn {
  color: var(--warning, #e0b050);
}

.upload-state.error {
  color: var(--danger);
}

.upload-state.dim {
  color: var(--text-dim);
}

.end-run {
  margin-right: auto;
}

.card-actions {
  display: flex;
  justify-content: flex-end;
  align-items: center;
  gap: 8px;
  padding: 8px 12px;
  border-top: 1px solid var(--border);
}

.pulls {
  list-style: none;
  margin: 0;
  padding: 4px 0;
  border-top: 1px solid var(--border);
}

.pull {
  display: flex;
  flex-direction: column;
  padding: 6px 12px;
}

.pull.ignored {
  opacity: 0.55;
}

/* A past run's pulls: collapsed to no height until the card opens. */
.reveal {
  display: grid;
  grid-template-rows: 0fr;
  opacity: 0;
  transition:
    grid-template-rows 260ms cubic-bezier(0.2, 0.7, 0.2, 1),
    opacity 180ms ease;
}

.reveal.open {
  grid-template-rows: 1fr;
  opacity: 1;
}

.reveal-inner {
  min-height: 0;
  overflow: hidden;
}

.reveal .pull {
  opacity: 0;
  transform: translateY(-5px);
  transition:
    opacity 160ms ease,
    transform 200ms ease;
}

.reveal.open .pull {
  opacity: 1;
  transform: none;
  transition-delay: calc(var(--i, 0) * 30ms + 50ms);
}

.reveal.open .pull.ignored {
  opacity: 0.55;
}

@media (prefers-reduced-motion: reduce) {
  .reveal,
  .reveal .pull {
    transition: none;
  }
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
  margin-right: auto;
}

.link-btn:disabled {
  opacity: 0.5;
  cursor: default;
}
</style>
