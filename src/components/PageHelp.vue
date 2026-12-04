<script setup lang="ts">
import { onUnmounted, ref, watch } from 'vue';
import { PhQuestion } from '@phosphor-icons/vue';

/**
 * The "?" button at the top right of a page: opens "How this page works".
 * Explanations live here instead of as help text all over the page - the
 * page itself only shows state (what's uploaded, what failed, what's
 * missing). Content is the default slot: <h3> + <p>/<ul> per topic.
 */
const { title } = defineProps<{ title: string }>();

const open = ref(false);

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape') open.value = false;
}

watch(open, (isOpen) => {
  if (isOpen) window.addEventListener('keydown', onKey);
  else window.removeEventListener('keydown', onKey);
});
onUnmounted(() => window.removeEventListener('keydown', onKey));
</script>

<template>
  <button
    class="help-btn"
    type="button"
    :title="`How ${title} works`"
    :aria-label="`How ${title} works`"
    @click="open = true"
  >
    <PhQuestion :size="16" weight="bold" />
  </button>

  <Teleport to="body">
    <div v-if="open" class="overlay" @click.self="open = false">
      <div class="dialog" role="dialog" aria-modal="true" :aria-label="`How ${title} works`">
        <div class="dialog-header">
          <h2>How {{ title }} works</h2>
        </div>
        <div class="help-body">
          <slot />
        </div>
        <div class="actions">
          <button class="btn" @click="open = false">Got it</button>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.help-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  border-radius: 50%;
  background: var(--bg-panel);
  border: 1px solid var(--border);
  color: var(--text-dim);
  flex-shrink: 0;
  transition:
    color 0.12s,
    border-color 0.12s;
}

.help-btn:hover {
  color: var(--accent-strong);
  border-color: var(--accent-dim);
}

.overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.55);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 1000;
}

.dialog {
  width: 520px;
  max-width: calc(100% - 48px);
  max-height: calc(100% - 96px);
  background: var(--bg-panel);
  border: 1px solid var(--border);
  border-radius: 12px;
  padding: 20px;
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.4);
  display: flex;
  flex-direction: column;
}

.dialog-header h2 {
  margin: 0 0 12px;
  font-size: 15px;
  color: var(--text);
}

.help-body {
  overflow-y: auto;
  font-size: 13px;
  line-height: 1.55;
  color: var(--text-dim);
}

.help-body :deep(h3) {
  margin: 14px 0 4px;
  font-size: 12px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: var(--text);
}

.help-body :deep(h3:first-child) {
  margin-top: 0;
}

.help-body :deep(p) {
  margin: 0 0 8px;
}

.help-body :deep(ul) {
  margin: 0 0 8px;
  padding-left: 18px;
}

.help-body :deep(li) {
  margin-bottom: 3px;
}

.help-body :deep(strong) {
  color: var(--text);
}

.help-body :deep(code) {
  background: var(--bg-elevated);
  padding: 1px 5px;
  border-radius: 4px;
  font-size: 12px;
}

.actions {
  display: flex;
  justify-content: flex-end;
  margin-top: 16px;
}

.btn {
  background: var(--bg-elevated);
  border: 1px solid var(--border);
  color: var(--text);
  border-radius: var(--radius);
  padding: 8px 16px;
  font-size: 12px;
  font-weight: 600;
}

.btn:hover {
  border-color: var(--accent-dim);
}
</style>
