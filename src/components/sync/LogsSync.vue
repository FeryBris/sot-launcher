<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { UnlistenFn } from '@tauri-apps/api/event'
import * as api from '../../api'
import { formatDayHeading, formatTime } from '../../format'
import { confirmCleanUpFights, errorText, setAutoUpload, store, withSignIn } from '../../store'
import type { ForeverFight } from '../../types'

// Sync > Logs (Forever): the boss fights' upload - what's waiting, what's
// uploading and how far, older logs, clean up. The Logs page only shows
// the runs (owner, 2026-12-11).

const fights = ref<ForeverFight[]>([])
const lastError = ref<string | null>(null)
const loading = ref(true)
const loadError = ref('')
const working = ref(false)
const fetching = ref(false)
const message = ref('')
/** An upload started here: the fights sent, to show how far it got. */
const batchKeys = ref<string[] | null>(null)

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

const unlisten: UnlistenFn[] = []
onMounted(async () => {
  await load()
  unlisten.push(await api.onForeverFightsChanged(() => load()))
  unlisten.push(
    await api.onForeverImportFinished((count) => {
      fetching.value = false
      message.value =
        count === 0
          ? 'No new fights in the older logs.'
          : store.settings.autoUploadFightsOff
            ? `${count} fight(s) found - upload or ignore them below.`
            : `${count} fight(s) found - uploading.`
      load()
    }),
  )
})
onUnmounted(() => unlisten.forEach((u) => u()))

const byStatus = (status: ForeverFight['status']) => fights.value.filter((f) => f.status === status)
const waiting = computed(() => byStatus('fetched'))
const pending = computed(() => byStatus('pending'))
const ignored = computed(() => byStatus('ignored'))
const uploadedCount = computed(() => byStatus('uploaded').length)
/** Not on the website yet, newest first: the list below. */
const listed = computed(() =>
  [...pending.value, ...waiting.value, ...ignored.value].sort((a, b) => b.startedAtMs - a.startedAtMs),
)

const progress = computed(() => {
  const keys = batchKeys.value
  if (!keys) return null
  const left = fights.value.filter(
    (f) => keys.includes(f.key) && (f.status === 'pending' || f.status === 'fetched'),
  ).length
  if (left === 0) return null
  return { done: keys.length - left, total: keys.length }
})

async function run(action: () => Promise<void>) {
  working.value = true
  message.value = ''
  try {
    await action()
    await load()
  } catch (e) {
    message.value = errorText(e)
  } finally {
    working.value = false
  }
}

function upload(keys?: string[]) {
  batchKeys.value = keys ?? waiting.value.map((f) => f.key)
  withSignIn('Sign in with Discord to upload fights.', () => run(() => api.uploadForeverFights(keys)))
}

function ignore(keys: string[], on: boolean) {
  run(() => api.setForeverFightsIgnored(keys, on))
}

async function fetchOlder() {
  fetching.value = true
  message.value = ''
  try {
    await api.importForeverLogs()
  } catch (e) {
    fetching.value = false
    message.value = errorText(e)
  }
}

async function cleanUp() {
  if (!(await confirmCleanUpFights(waiting.value.length + ignored.value.length))) return
  await run(() => api.cleanUpForeverFights())
}

/** No character in the guild (GET /me): the site refuses the fights, they wait here. */
const blocked = computed(() => store.settings.discordSignedIn && store.settings.notGuildMember)

const OUTCOME_TEXT = { kill: 'Kill', wipe: 'Wipe', incomplete: 'Incomplete' } as const

function state(f: ForeverFight): { text: string; tone: string } {
  if (f.status === 'pending' && blocked.value) return { text: 'Waiting', tone: 'warn' }
  if (f.status === 'pending') return lastError.value ? { text: 'Failed, retrying', tone: 'error' } : { text: 'Uploading', tone: 'busy' }
  if (f.status === 'ignored') return { text: 'Ignored', tone: '' }
  return { text: 'Not uploaded', tone: 'warn' }
}
</script>

<template>
  <div class="tab-panel">
    <div class="status">
      <span v-if="blocked" class="state failed">Guild members only</span>
      <span v-else-if="pending.length && lastError" class="state failed">Upload failed</span>
      <span v-else-if="pending.length" class="state busy">Uploading</span>
      <span v-else-if="waiting.length" class="state idle">Waiting</span>
      <span v-else class="state done">Up to date</span>
      <span class="detail">
        <template v-if="progress">{{ progress.done }} of {{ progress.total }} uploaded</template>
        <template v-else-if="pending.length">{{ pending.length }} uploading</template>
        <template v-else>
          {{ waiting.length }} not uploaded · {{ uploadedCount }} uploaded
          <template v-if="ignored.length"> · {{ ignored.length }} ignored</template>
        </template>
      </span>
      <button class="btn accent sync-btn" :disabled="working || blocked || !waiting.length" @click="upload()">
        Upload all{{ waiting.length ? ` (${waiting.length})` : '' }}
      </button>
    </div>
    <div v-if="progress" class="progress">
      <span :style="{ width: `${(progress.done / Math.max(1, progress.total)) * 100}%` }" />
    </div>
    <p v-if="blocked" class="hint error">
      Only guild members can upload combat logs, and none of your account's characters is in the guild.
      Log in to a guild character with the Companion running (it links the character to your account),
      or ask an officer to link it. Your fights stay here and upload once it's linked.
    </p>
    <p v-else-if="lastError && pending.length" class="hint error">Upload failed: {{ lastError }}</p>
    <p v-if="loadError" class="hint error">{{ loadError }}</p>
    <p v-if="message" class="hint">{{ message }}</p>

    <label class="checkbox-row">
      <input
        type="checkbox"
        :checked="!store.settings.autoUploadFightsOff"
        @change="setAutoUpload('fights', ($event.target as HTMLInputElement).checked)"
      />
      Upload fights automatically (each fight as soon as it ends)
    </label>

    <div class="row">
      <button
        class="btn"
        :disabled="fetching"
        title="Reads the boss fights out of your older combat log files (each file once)"
        @click="fetchOlder"
      >
        {{ fetching ? 'Reading old logs…' : 'Fetch older logs' }}
      </button>
      <button
        class="btn"
        :disabled="working || fetching || (!waiting.length && !ignored.length && !lastError)"
        title="Deletes the fights not uploaded and forgets which older logs were fetched (uploaded fights stay)"
        @click="cleanUp"
      >
        Clean up
      </button>
    </div>

    <p v-if="!loading && !listed.length" class="empty">
      Every fight is on the website. New ones appear here only when they wait for you
      (automatic upload off) or an upload fails.
    </p>
    <table v-else-if="listed.length" class="table">
      <thead>
        <tr>
          <th>Fight</th>
          <th>Instance</th>
          <th>When</th>
          <th>Outcome</th>
          <th>Status</th>
          <th></th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="f in listed" :key="f.key">
          <td class="name">{{ f.encounters.map((e) => e.name).join(' + ') }}</td>
          <td>{{ f.zone ?? '—' }}</td>
          <td class="dim">{{ formatDayHeading(new Date(f.startedAtMs)) }} {{ formatTime(new Date(f.startedAtMs)) }}</td>
          <td>{{ OUTCOME_TEXT[f.outcome] }}</td>
          <td><span class="fight-state" :class="state(f).tone">{{ state(f).text }}</span></td>
          <td class="actions">
            <template v-if="f.status === 'fetched'">
              <button class="link" :disabled="working" @click="ignore([f.key], true)">Ignore</button>
              <button class="link accent" :disabled="working || blocked" @click="upload([f.key])">Upload</button>
            </template>
            <button v-else-if="f.status === 'ignored'" class="link" :disabled="working" @click="ignore([f.key], false)">
              Unignore
            </button>
          </td>
        </tr>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
.actions {
  text-align: right;
  white-space: nowrap;
}

.link {
  background: none;
  border: none;
  color: var(--text-dim);
  font-size: 12px;
  font-weight: 600;
  padding: 0 0 0 10px;
}

.link.accent {
  color: var(--accent);
}

.link:hover:not(:disabled) {
  color: var(--text);
}

.fight-state {
  font-size: 10px;
  font-weight: 700;
  text-transform: uppercase;
  color: var(--text-dim);
}

.fight-state.warn {
  color: var(--warning, #e0b050);
}

.fight-state.busy {
  color: var(--accent);
}

.fight-state.error {
  color: var(--danger);
}
</style>
