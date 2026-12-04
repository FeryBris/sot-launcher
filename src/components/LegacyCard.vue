<script setup lang="ts">
import { PhArrowSquareOut } from '@phosphor-icons/vue';
import { openCharacterPage } from '../api';
import type { AccountLegacy } from '../legacy';
import { store } from '../store';

/**
 * One WoW account's Legacy (Home): points and track, the last Legacy
 * achievement earned, the closest unfinished ones, and the character page's
 * Legacy tab on the website.
 */
const { legacy, showAccount } = defineProps<{ legacy: AccountLegacy; showAccount: boolean }>();

function openOnWeb() {
  void openCharacterPage(store.apiBaseUrl, legacy.character.name, 'legacy');
}
</script>

<template>
  <div class="legacy-card">
    <div class="legacy-head">
      <span class="legacy-title">Legacy<span v-if="showAccount" class="legacy-account"> · {{ legacy.label }}</span></span>
      <button class="legacy-web" title="View on website" @click="openOnWeb">
        <PhArrowSquareOut :size="16" weight="duotone" />
      </button>
    </div>

    <div class="legacy-numbers">
      <div>
        <span class="legacy-big">{{ legacy.points ?? '—' }}</span>
        <span class="legacy-dim">points</span>
      </div>
      <div v-if="legacy.trackLevel !== null">
        <span class="legacy-big">{{ legacy.trackLevel }}</span>
        <span class="legacy-dim">/ {{ legacy.trackMax ?? '?' }} track</span>
      </div>
    </div>
    <p v-if="legacy.points === null" class="legacy-dim legacy-note">
      Update SoTCharacterSync (0.7.0) for the points.
    </p>

    <div v-if="legacy.lastEarned" class="legacy-row">
      <span class="legacy-dim">Last earned</span>
      <span class="legacy-name">{{ legacy.lastEarned.name }}</span>
      <span class="legacy-dim">{{ legacy.lastEarned.completedOn }}</span>
    </div>

    <div v-if="legacy.closest.length" class="legacy-closest">
      <span class="legacy-dim">Closest</span>
      <div v-for="entry in legacy.closest" :key="entry.achievement.id" class="legacy-progress">
        <span class="legacy-name">{{ entry.achievement.name }}</span>
        <span class="legacy-bar"><span :style="{ width: `${Math.round((entry.done / entry.required) * 100)}%` }" /></span>
        <span class="legacy-dim">{{ entry.done }} / {{ entry.required }}</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.legacy-card {
  background: var(--bg-panel);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 14px 16px;
}

.legacy-head {
  align-items: center;
  display: flex;
  justify-content: space-between;
}

.legacy-title {
  color: var(--text-dim);
  font-size: 12px;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}

.legacy-web {
  background: none;
  border: none;
  color: var(--text-dim);
  cursor: pointer;
  padding: 2px;
}

.legacy-web:hover {
  color: var(--accent);
}

.legacy-numbers {
  display: flex;
  gap: 24px;
}

.legacy-big {
  font-size: 22px;
  font-weight: 600;
  margin-right: 6px;
}

.legacy-dim {
  color: var(--text-dim);
  font-size: 12px;
}

.legacy-note {
  margin: 0;
}

.legacy-row,
.legacy-progress {
  align-items: baseline;
  display: grid;
  font-size: 13px;
  gap: 8px;
}

.legacy-row {
  grid-template-columns: auto 1fr auto;
}

.legacy-closest {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.legacy-progress {
  align-items: center;
  grid-template-columns: 1fr 80px auto;
}

.legacy-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.legacy-bar {
  background: var(--border);
  border-radius: 3px;
  height: 6px;
  overflow: hidden;
}

.legacy-bar span {
  background: var(--accent);
  display: block;
  height: 100%;
}
</style>
