<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue';

/**
 * "Updated 5 min ago · Refresh" under data that comes from the website
 * (My Loot, the SoT addon list). The data is also re-fetched on its own
 * when the page is opened or the window comes back (store.ts,
 * refreshStaleSiteData); this shows how fresh it is and refreshes now.
 */
const { at, loading = false } = defineProps<{
  /** When the data last arrived (ms), null when never. */
  at: number | null;
  loading?: boolean;
}>();

const emit = defineEmits<{ refresh: [] }>();

// Re-render the "ago" text once a minute.
const now = ref(Date.now());
let timer: ReturnType<typeof setInterval> | undefined;
onMounted(() => (timer = setInterval(() => (now.value = Date.now()), 60_000)));
onUnmounted(() => clearInterval(timer));

function ago(ms: number): string {
  const minutes = Math.floor((now.value - ms) / 60_000);
  if (minutes < 1) return 'just now';
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  return new Date(ms).toLocaleString();
}
</script>

<template>
  <span class="fetched-ago">
    <template v-if="loading">Updating…</template>
    <template v-else>
      <template v-if="at">Updated {{ ago(at) }} · </template>
      <button class="refresh-link" @click="emit('refresh')">Refresh</button>
    </template>
  </span>
</template>

<style scoped>
.fetched-ago {
  font-size: 11px;
  color: var(--text-dim);
  white-space: nowrap;
}

.refresh-link {
  background: none;
  border: none;
  padding: 0;
  font-size: 11px;
  color: var(--accent-strong);
  text-decoration: underline;
  cursor: pointer;
}
</style>
