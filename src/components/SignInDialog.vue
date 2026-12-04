<script setup lang="ts">
import { watch } from 'vue'
import { closeSignInPrompt, signInPrompt, signInWithDiscord, store } from '../store'

// "Sign in with Discord" at the moment an action needs it, or when the site
// stopped accepting the stored sign-in (store.ts, askToSignIn / errorText).

async function signIn() {
  await signInWithDiscord()
  // The browser takes over; the modal closes itself once the pairing lands.
}

// Signed in (via this modal or anywhere else): nothing left to ask.
watch(
  () => store.settings.discordSignedIn,
  (signedIn) => {
    if (signedIn) closeSignInPrompt()
  },
)
</script>

<template>
  <div v-if="signInPrompt.open" class="overlay" @click.self="closeSignInPrompt">
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="sign-in-title">
      <h3 id="sign-in-title">Sign in with Discord</h3>
      <p class="message">{{ signInPrompt.reason }}</p>
      <p class="hint">
        Your browser opens the guild website; approve it there and come back. Uploads link your
        characters to your Discord account.
      </p>
      <p v-if="store.discordError" class="error">{{ store.discordError }}</p>
      <div class="actions">
        <button class="btn cancel" @click="closeSignInPrompt">Close</button>
        <button class="btn confirm" @click="signIn">Sign in</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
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
  width: 380px;
  max-width: calc(100% - 48px);
  background: var(--bg-panel);
  border: 1px solid var(--border);
  border-radius: 12px;
  padding: 20px;
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.4);
}

.dialog h3 {
  margin: 0 0 10px;
  font-size: 15px;
  color: var(--text);
}

.message {
  margin: 0 0 8px;
  font-size: 13px;
  line-height: 1.5;
  color: var(--text);
}

.hint {
  margin: 0 0 18px;
  font-size: 12px;
  line-height: 1.5;
  color: var(--text-dim);
}

.error {
  margin: -8px 0 14px;
  font-size: 12px;
  color: var(--danger);
}

.actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}

.btn {
  border-radius: var(--radius);
  padding: 8px 16px;
  font-size: 12px;
  font-weight: 600;
  border: 1px solid transparent;
}

.cancel {
  background: var(--bg-elevated);
  border-color: var(--border);
  color: var(--text);
}

.cancel:hover {
  border-color: var(--accent-dim);
}

.confirm {
  background: var(--accent);
  color: #062028;
}
</style>
