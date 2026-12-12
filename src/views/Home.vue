<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue';
import { PhArrowSquareOut } from '@phosphor-icons/vue';
import {
  GAME_NAMES,
  askToSignIn,
  currentGamePath,
  goTo,
  refreshHomeOverview,
  refreshMyLoot,
  sotAddonStatus,
  store,
  supports,
} from '../store';
import { openCharacterPage } from '../api';
import type { SyncedCharacter } from '../types';
import LegacyCard from '../components/LegacyCard.vue';
import MyLoot from '../components/MyLoot.vue';
import SiteOverview from '../components/SiteOverview.vue';
import { legacyByAccount } from '../legacy';
import FetchedAgo from '../components/FetchedAgo.vue';
import PageHelp from '../components/PageHelp.vue';

// Same filenames the guild website uses for portraits (gender-race-class.webp,
// snake_case, e.g. "male-night_elf-death_knight.webp") — copied locally so
// the launcher doesn't need a network round-trip just to show them.
const portraitModules = import.meta.glob('../assets/portraits/*.webp', {
  eager: true,
  import: 'default',
}) as Record<string, string>;
const portraitsByFile: Record<string, string> = {};
for (const path in portraitModules) {
  const file = path.split('/').pop()!;
  portraitsByFile[file] = portraitModules[path];
}

// Fallback when a specific gender/race/class combo has no portrait (not
// every race/class pairing exists in WotLK) — the generic per-class icon,
// same one ClassPortrait.vue uses on the website.
const classIconModules = import.meta.glob('../assets/classes/*.webp', {
  eager: true,
  import: 'default',
}) as Record<string, string>;
const classIconsByFile: Record<string, string> = {};
for (const path in classIconModules) {
  const file = path.split('/').pop()!;
  classIconsByFile[file] = classIconModules[path];
}

// The addon reports WoW's raw, non-localized API tokens (e.g. class
// "WARLOCK", race "NightElf", "Scourge" for Undead) — map those to the
// portrait filenames' snake_case pieces, same normalization the website's
// CharacterSyncService does server-side for display.
const CLASS_KEY: Record<string, string> = {
  WARRIOR: 'warrior',
  PALADIN: 'paladin',
  HUNTER: 'hunter',
  ROGUE: 'rogue',
  PRIEST: 'priest',
  DEATHKNIGHT: 'death_knight',
  SHAMAN: 'shaman',
  MAGE: 'mage',
  WARLOCK: 'warlock',
  DRUID: 'druid',
};
const RACE_KEY: Record<string, string> = {
  Human: 'human',
  Dwarf: 'dwarf',
  NightElf: 'night_elf',
  Gnome: 'gnome',
  Draenei: 'draenei',
  Orc: 'orc',
  Scourge: 'undead',
  Tauren: 'tauren',
  Troll: 'troll',
  BloodElf: 'blood_elf',
};

const gameName = computed(() => GAME_NAMES[store.settings.activeClient]);

// Forever only: Legacy is per WoW account, one card each (legacy.ts).
const accountLegacies = computed(() =>
  store.settings.activeClient === 'forever' ? legacyByAccount(store.guildSyncData) : [],
);
const characterAddon = computed(() => sotAddonStatus('SoTCharacterSync'));

// Re-render "5 min ago" once a minute.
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

function portraitSrc(character: SyncedCharacter): string {
  const gender = (character.gender ?? 'Male').toLowerCase();
  // Forever can have races and classes WotLK's portraits don't: fall back
  // to the class icon, never crash the page on a missing field.
  const race = RACE_KEY[character.race ?? ''] ?? (character.race ?? '').toLowerCase();
  const cls = CLASS_KEY[(character.class ?? '').toUpperCase()] ?? (character.class ?? '').toLowerCase();
  const file = `${gender}-${race}-${cls}.webp`;
  const classIconFile = `${cls.replace(/_/g, '')}.webp`;
  return portraitsByFile[file] ?? classIconsByFile[classIconFile] ?? portraitsByFile['blank.webp'];
}

function classIconSrc(rawClass: string | undefined): string {
  const cls = CLASS_KEY[(rawClass ?? '').toUpperCase()] ?? (rawClass ?? '').toLowerCase();
  const classIconFile = `${cls.replace(/_/g, '')}.webp`;
  return classIconsByFile[classIconFile] ?? portraitsByFile['blank.webp'];
}

// Standard WoW class colors — same convention as the website's own class
// badges (see App/Character/Index.vue's ".Badge--<Class>" backgrounds).
const CLASS_COLOR: Record<string, string> = {
  WARRIOR: '#C79C6E',
  PALADIN: '#F58CBA',
  HUNTER: '#ABD473',
  ROGUE: '#FFF569',
  PRIEST: '#FFFFFF',
  DEATHKNIGHT: '#C41F3B',
  SHAMAN: '#0070DE',
  MAGE: '#69CCF0',
  WARLOCK: '#9482C9',
  DRUID: '#FF7D0A',
};
function classColor(rawClass: string | undefined): string {
  return CLASS_COLOR[(rawClass ?? '').toUpperCase()] ?? '#c9cdd6';
}

// Highest level first; within the same level, higher guild rank first
// (lower guildRankIndex = higher rank, matching WoW's own 0-based
// convention where 0 is Guild Master). Characters with no rank yet known
// sort after ones that do.
const sortedCharacters = computed<SyncedCharacter[]>(() => {
  return [...store.guildSyncData].sort((a, b) => {
    if (a.level !== b.level) return b.level - a.level;
    const rankA = a.guildRankIndex ?? Infinity;
    const rankB = b.guildRankIndex ?? Infinity;
    return rankA - rankB;
  });
});

// Only worth labeling characters with their WoW account when this install
// actually has more than one - the common single-account case would just
// be redundant clutter on every card.
const showAccounts = computed(() => new Set(store.guildSyncData.map((c) => c.account)).size > 1);

function viewCharacterOnWeb(character: SyncedCharacter) {
  void openCharacterPage(store.apiBaseUrl, character.name);
}
</script>

<template>
  <div class="home">
    <section class="character">
      <div class="character-header">
        <h2>My Characters</h2>
        <PageHelp title="Home">
          <h3>My Characters</h3>
          <p>
            The guild characters you've played on this PC, read from the SoTCharacterSync addon.
            They're uploaded to the guild website on their own whenever they change; the line
            under them says when that last happened. Click a character to open it on the website.
          </p>
          <h3>My Loot</h3>
          <p>
            What your characters got in raids, from the guild website, grouped by raid. It's
            fetched again whenever you come back to this page (at most every few minutes), or
            with <strong>Refresh</strong>.
          </p>
        </PageHelp>
      </div>

      <div v-if="!supports('characterSync')" class="empty">
        Character sync for {{ GAME_NAMES[store.settings.activeClient] }} is coming in the next
        SoT Companion update. Until then you can already set the game folder in Settings and launch the
        game with Play.
      </div>

      <!-- Empty states: say what's missing, offer the button that fixes it. -->
      <div v-else-if="!currentGamePath()" class="empty">
        <p>No {{ gameName }} folder chosen yet — SoT Companion reads your characters from it.</p>
        <button class="action" @click="goTo('settings')">Choose the {{ gameName }} folder</button>
      </div>

      <div v-else-if="!store.guildSyncData.length && characterAddon === 'missing'" class="empty">
        <p>The SoTCharacterSync addon isn't installed in your {{ gameName }} folder yet.</p>
        <button class="action" @click="goTo('addons')">Install SoT addons</button>
      </div>

      <div v-else-if="!store.guildSyncData.length" class="empty">
        <p>
          No character data yet. Log in to a Stalkers of Time character once with SoTCharacterSync
          enabled — it appears here when you log out.
        </p>
      </div>

      <template v-else>
        <div class="character-grid">
          <div
            v-for="character in sortedCharacters"
            :key="character.name"
            class="character-card"
            :style="{ '--class-color': classColor(character.class) }"
          >
            <img class="card-portrait" :src="portraitSrc(character)" alt="" />

            <div class="card-level" title="Level">{{ character.level }}</div>
            <img class="card-class-icon" :src="classIconSrc(character.class)" alt="" />

            <div class="card-footer">
              <span class="card-name">{{ character.name }}</span>
              <span v-if="character.guildRank" class="card-rank">{{ character.guildRank }}</span>
              <span v-if="character.quests?.completed?.length" class="card-quests">
                {{ character.quests.completed.length }} quests done
              </span>
              <span v-if="showAccounts" class="card-account">{{ character.account }}</span>
            </div>

            <button
              class="card-web-link"
              title="View on website"
              @click="viewCharacterOnWeb(character)"
            >
              <PhArrowSquareOut :size="16" weight="duotone" />
            </button>
          </div>
        </div>
        <!-- Upload state, with the next step when something's wrong. -->
        <div class="upload-status">
          <template v-if="!store.settings.discordSignedIn">
            <span>Not uploaded — sign in so the website gets these characters.</span>
            <button class="action" @click="askToSignIn('Sign in with Discord to upload your characters to the website.')">
              Sign in
            </button>
          </template>
          <template v-else-if="store.guildSyncing">
            <span>Uploading…</span>
          </template>
          <template v-else-if="store.guildSyncError">
            <!-- The reason and Retry are on the Sync page (one place per error). -->
            <span class="error">Upload failed.</span>
            <button class="action" @click="goTo('sync')">Open Sync</button>
          </template>
          <template v-else-if="store.guildLastSyncedAt">
            <span>Uploaded to the website {{ ago(store.guildLastSyncedAt) }}.</span>
          </template>
          <template v-else>
            <span>Uploads automatically when the addon saves (log out or /reload).</span>
          </template>
        </div>
      </template>
    </section>

    <section v-if="accountLegacies.length" class="legacy">
      <div class="legacy-grid">
        <LegacyCard
          v-for="legacy in accountLegacies"
          :key="legacy.account"
          :legacy="legacy"
          :show-account="accountLegacies.length > 1"
        />
      </div>
    </section>

    <section v-if="supports('siteOverview')" class="loot">
      <div class="loot-heading">
        <h2>From the website</h2>
        <FetchedAgo
          v-if="store.settings.discordSignedIn"
          :at="store.homeOverviewFetchedAt"
          :loading="store.homeOverviewLoading"
          @refresh="refreshHomeOverview"
        />
      </div>
      <SiteOverview />
    </section>

    <section v-if="supports('myLoot')" class="loot">
      <div class="loot-heading">
        <h2>My Loot</h2>
        <FetchedAgo
          v-if="store.settings.discordSignedIn"
          :at="store.myLootFetchedAt"
          :loading="store.myLootLoading"
          @refresh="refreshMyLoot"
        />
      </div>
      <MyLoot />
    </section>
  </div>
</template>

<style scoped>
.home {
  padding: 24px 28px;
}

.character {
  margin-bottom: 28px;
}

.legacy {
  margin-bottom: 28px;
}

.legacy-grid {
  display: grid;
  gap: 12px;
  grid-template-columns: repeat(auto-fill, minmax(320px, 1fr));
}

.character h2 {
  font-size: 14px;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--text-dim);
  margin: 0;
}

.character-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 12px;
  margin-bottom: 12px;
}

.character-grid {
  display: flex;
  flex-wrap: wrap;
  gap: 14px;
}

.character-card {
  position: relative;
  width: 140px;
  height: 186px;
  border-radius: 10px;
  border: 2px solid var(--class-color);
  overflow: hidden;
  background: var(--bg-panel);
  box-shadow:
    0 0 0 1px rgba(0, 0, 0, 0.35),
    inset 0 0 24px 4px rgba(0, 0, 0, 0.7);
}

.card-portrait {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.card-level {
  position: absolute;
  top: 6px;
  right: 6px;
  width: 24px;
  height: 24px;
  border-radius: 50%;
  background: rgba(14, 17, 22, 0.85);
  border: 2px solid var(--class-color);
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 11px;
  font-weight: 700;
  color: var(--text);
}

.card-class-icon {
  position: absolute;
  top: 6px;
  left: 6px;
  width: 24px;
  height: 24px;
  border-radius: 50%;
  border: 2px solid var(--class-color);
  object-fit: cover;
  background: rgba(14, 17, 22, 0.85);
}

.card-footer {
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  /* Extra right padding keeps long names/ranks from running under the
     web-link button sitting in the bottom-right corner. */
  padding: 20px 32px 8px 10px;
  display: flex;
  flex-direction: column;
  gap: 2px;
  background: linear-gradient(0deg, rgba(10, 12, 16, 0.95) 15%, rgba(10, 12, 16, 0));
}

.card-name {
  font-size: 13px;
  font-weight: 700;
  color: var(--class-color);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.card-rank {
  font-size: 11px;
  color: var(--text-dim);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.card-quests {
  font-size: 11px;
  color: var(--text-dim);
  white-space: nowrap;
}

.card-account {
  font-size: 10px;
  color: var(--text-dim);
  opacity: 0.75;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.card-web-link {
  position: absolute;
  right: 6px;
  bottom: 6px;
  display: flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  border-radius: 50%;
  background: rgba(14, 17, 22, 0.85);
  color: var(--text-dim);
}

.card-web-link:hover {
  color: var(--accent-strong);
  background: rgba(14, 17, 22, 1);
}

.hint {
  margin: 8px 0 0;
  font-size: 11px;
  color: var(--text-dim);
}

.hint.error {
  color: var(--danger);
}

.loot-heading {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 12px;
  margin: 0 0 12px;
}

.loot h2 {
  font-size: 14px;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--text-dim);
  margin: 0;
}

.empty {
  color: var(--text-dim);
  font-size: 13px;
  padding: 16px 0;
}

.empty p {
  margin: 0 0 10px;
  line-height: 1.5;
}

.action {
  background: var(--accent);
  color: #062028;
  border: none;
  border-radius: var(--radius);
  padding: 7px 14px;
  font-size: 12px;
  font-weight: 600;
  flex-shrink: 0;
}

.action:hover {
  filter: brightness(1.1);
}

.upload-status {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-top: 12px;
  font-size: 12px;
  color: var(--text-dim);
}

.upload-status .error {
  color: var(--danger);
}

.empty.error {
  color: var(--danger);
}
</style>
