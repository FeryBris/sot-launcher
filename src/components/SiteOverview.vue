<script setup lang="ts">
import { computed } from "vue";
import { openSitePage } from "../api";
import { askToSignIn, goTo, store } from "../store";
import type { LootCharacter } from "../types";
import blankIcon from "../assets/blank.webp";

// Home's "From the website" part (owner, 2026-12-12: "home could fetch info
// from web, as loot, epgp, raids"): the user's EPGP, the next raids with
// their own signup, the latest loot and the last raids - GET /home.

const data = computed(() => store.homeOverview);

/** The user's characters in the standings, with their place in it. */
const myStandings = computed(() =>
  (data.value?.epgp.standings ?? [])
    .map((row, index) => ({ ...row, rank: index + 1 }))
    .filter((row) => row.character.isMine),
);
const totalStandings = computed(() => data.value?.epgp.standings.length ?? 0);

const ANSWER_LABEL: Record<string, string> = {
  signed: "Signed up",
  late: "Late",
  tentative: "Tentative",
  bench: "Bench",
  absence: "Absent",
};

const CLASS_COLOR: Record<string, string> = {
  WARRIOR: "#C79C6E",
  PALADIN: "#F58CBA",
  HUNTER: "#ABD473",
  ROGUE: "#FFF569",
  PRIEST: "#FFFFFF",
  DEATHKNIGHT: "#C41F3B",
  SHAMAN: "#0070DE",
  MAGE: "#69CCF0",
  WARLOCK: "#9482C9",
  DRUID: "#FF7D0A",
};
function classColor(character: LootCharacter): string {
  return CLASS_COLOR[(character.class ?? "").toUpperCase()] ?? "var(--text)";
}

const QUALITY_COLOR: Record<string, string> = {
  Poor: "#9d9d9d",
  Common: "#ffffff",
  Uncommon: "#1eff00",
  Rare: "#0070dd",
  Epic: "#a335ee",
  Legendary: "#ff8000",
};
function qualityColor(quality: string | null): string {
  return (quality && QUALITY_COLOR[quality]) || "var(--text)";
}

function onIconError(event: Event) {
  const img = event.target as HTMLImageElement;
  if (!img.src.endsWith(blankIcon)) img.src = blankIcon;
}
</script>

<template>
  <div v-if="!store.settings.discordSignedIn" class="empty">
    <p>
      Sign in to see your EPGP, the next raids and the latest loot from the
      website.
    </p>
    <button
      class="action"
      @click="
        askToSignIn(
          'Sign in with Discord to see the website\'s raids, loot and EPGP.',
        )
      "
    >
      Sign in
    </button>
  </div>

  <p v-else-if="store.homeOverviewError && !data" class="empty error">
    {{ store.homeOverviewError }}
  </p>

  <p v-else-if="!data" class="empty">Loading…</p>

  <div v-else class="overview">
    <!-- My EPGP -->
    <article class="card">
      <h3>My EPGP</h3>
      <p v-if="!myStandings.length" class="dim">
        {{
          totalStandings
            ? "None of your characters is in the ledger yet."
            : "No EPGP uploaded yet."
        }}
      </p>
      <div v-for="row in myStandings" :key="row.character.id" class="epgp-row">
        <span class="name" :style="{ color: classColor(row.character) }">{{
          row.character.name
        }}</span>
        <span class="figures">
          <span
            ><b>{{ row.pr ?? "–" }}</b> PR</span
          >
          <span class="dim">{{ row.ep }} EP · {{ row.gp }} GP</span>
          <span class="dim">#{{ row.rank }} of {{ totalStandings }}</span>
        </span>
      </div>
      <button class="link" @click="goTo('loot')">Standings on this PC →</button>
    </article>

    <!-- Next raids -->
    <article class="card">
      <h3>Next raids</h3>
      <p v-if="!data.upcomingRaids.length" class="dim">No raid planned yet.</p>
      <button
        v-for="raid in data.upcomingRaids"
        :key="raid.id"
        class="raid-row"
        title="Open on the website"
        @click="openSitePage(raid.url)"
      >
        <span class="raid-name">{{ raid.name }}</span>
        <span class="dim"
          >{{ raid.startsAt?.stringDate }} {{ raid.startsAt?.time }}</span
        >
        <span class="raid-meta">
          <span class="dim">{{ raid.signedUp }} coming</span>
          <span
            class="chip"
            :class="raid.myAnswer ? `answer-${raid.myAnswer}` : 'answer-none'"
          >
            {{
              raid.myAnswer
                ? (ANSWER_LABEL[raid.myAnswer] ?? raid.myAnswer)
                : "Not signed up"
            }}
          </span>
        </span>
      </button>
    </article>

    <!-- Latest loot -->
    <article class="card wide">
      <h3>Latest loot</h3>
      <p v-if="!data.awards.length" class="dim">
        No loot awarded this tier yet.
      </p>
      <div
        v-for="a in data.awards"
        :key="a.id"
        class="award"
        :class="{ mine: a.character.isMine }"
      >
        <img
          class="icon"
          :src="a.item.icon ?? blankIcon"
          alt=""
          loading="lazy"
          @error="onIconError"
        />
        <div class="award-main">
          <span
            class="item-name"
            :style="{ color: qualityColor(a.item.quality) }"
            >{{ a.item.name }}</span
          >
          <span class="dim small">{{
            [a.bossName, a.givenAt?.stringDate].filter(Boolean).join(" · ")
          }}</span>
        </div>
        <span class="name" :style="{ color: classColor(a.character) }">{{
          a.character.name
        }}</span>
        <span class="dim small response">{{ a.response ?? "" }}</span>
        <span class="gp">{{ a.gp != null ? `${a.gp} GP` : "" }}</span>
      </div>
    </article>

    <!-- Last raids -->
    <article class="card wide">
      <h3>Last raids</h3>
      <p v-if="!data.recentRaids.length" class="dim">No raid published yet.</p>
      <button
        v-for="raid in data.recentRaids"
        :key="raid.id"
        class="raid-row"
        title="Open on the website"
        @click="openSitePage(raid.url)"
      >
        <span class="raid-name">{{ raid.name }}</span>
        <span class="dim">{{ raid.startedAt?.stringDate }}</span>
        <span class="raid-meta dim"
          >{{ raid.bossKills }} bosses · {{ raid.players }} players</span
        >
      </button>
    </article>
  </div>
</template>

<style scoped>
.overview {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
}

.card {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 14px 16px;
  background: var(--bg-panel);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  min-width: 0;
}

.card.wide {
  grid-column: 1 / -1;
}

.card h3 {
  margin: 0 0 2px;
  font-size: 12px;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--text-dim);
}

.card p {
  margin: 0;
  font-size: 13px;
}

.epgp-row {
  display: flex;
  justify-content: space-between;
  align-items: baseline;
  gap: 10px;
  font-size: 13px;
}

.figures {
  display: flex;
  gap: 10px;
  font-variant-numeric: tabular-nums;
}

.figures b {
  font-size: 16px;
}

.name {
  font-weight: 600;
}

.link {
  align-self: flex-start;
  margin-top: auto;
  background: none;
  border: none;
  padding: 0;
  color: var(--accent-strong);
  font-size: 12px;
  font-weight: 600;
}

.raid-row {
  display: grid;
  grid-template-columns: 1fr auto;
  gap: 2px 10px;
  text-align: left;
  background: transparent;
  border: 1px solid transparent;
  border-radius: var(--radius);
  padding: 6px 8px;
  margin: 0 -8px;
  color: var(--text);
  font-size: 13px;
}

.raid-row:hover {
  border-color: var(--accent-dim);
}

.raid-name {
  font-weight: 600;
}

.raid-meta {
  grid-column: 1 / -1;
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
}

.chip {
  padding: 1px 8px;
  border-radius: 999px;
  font-size: 11px;
  font-weight: 700;
  background: color-mix(in srgb, var(--text-dim) 18%, transparent);
  color: var(--text-dim);
}

.answer-signed,
.answer-late {
  background: color-mix(in srgb, #1eff00 16%, transparent);
  color: #6dff5c;
}

.answer-tentative,
.answer-bench {
  background: color-mix(in srgb, #ffb300 18%, transparent);
  color: #ffc94d;
}

.answer-absence,
.answer-none {
  background: color-mix(in srgb, var(--danger) 16%, transparent);
  color: var(--danger);
}

.award {
  display: grid;
  grid-template-columns: 28px minmax(0, 1fr) auto auto 52px;
  align-items: center;
  gap: 10px;
  padding: 4px 6px;
  margin: 0 -6px;
  border-radius: var(--radius);
  font-size: 13px;
}

.award.mine {
  background: color-mix(in srgb, var(--accent) 10%, transparent);
  box-shadow: inset 2px 0 0 var(--accent);
}

.award-main {
  display: flex;
  flex-direction: column;
  min-width: 0;
}

.item-name {
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.icon {
  width: 28px;
  height: 28px;
  border-radius: 4px;
  border: 1px solid var(--border);
}

.gp {
  text-align: right;
  font-variant-numeric: tabular-nums;
  font-weight: 600;
}

.response {
  white-space: nowrap;
}

.dim {
  color: var(--text-dim);
}

.small {
  font-size: 11px;
}

.empty {
  margin: 0;
  font-size: 13px;
  color: var(--text-dim);
}

.empty.error {
  color: var(--danger);
}

.empty p {
  margin: 0 0 10px;
}

.action {
  background: var(--accent);
  color: #062028;
  border: none;
  border-radius: var(--radius);
  padding: 7px 14px;
  font-size: 12px;
  font-weight: 600;
}

.action:hover {
  filter: brightness(1.1);
}

@media (max-width: 760px) {
  .overview {
    grid-template-columns: 1fr;
  }
}
</style>
