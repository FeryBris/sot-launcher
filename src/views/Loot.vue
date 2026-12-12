<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import type { UnlistenFn } from "@tauri-apps/api/event";
import * as api from "../api";
import { errorText, navigation, store } from "../store";
import { recordedRaids, type RecordedRaid } from "../raids";
import PageHelp from "../components/PageHelp.vue";
import type { LedgerEntry, LocalLoot } from "../types";

// Loot: what the SoT addons saved on this PC (owner, 2026-12-12: "new page
// Loot which would show data from addon savedvariable") - SoTEPGP's ledger
// (standings worked out from it, its history) and the items that dropped
// in each raid / dungeon SoT recorded. Nothing from the website: Home
// shows that.

type LootTab = "standings" | "history" | "drops";

const local = ref<LocalLoot | null>(null);
const raids = ref<RecordedRaid[]>([]);
const loading = ref(false);
const loadError = ref("");
const tab = ref<LootTab>("standings");
const search = ref("");
const onlyMine = ref(false);

async function load() {
  loading.value = true;
  loadError.value = "";
  try {
    const [loot, captured] = await Promise.all([
      api.getLocalLoot(),
      api.getCapturedRaids(),
    ]);
    local.value = loot;
    raids.value = recordedRaids(captured);
  } catch (e) {
    loadError.value = errorText(e);
  } finally {
    loading.value = false;
  }
}

// Read when opened, and again whenever WoW saves the SoT files (/reload,
// logout) while the page is open.
watch(
  () => navigation.page,
  (page) => page === "loot" && load(),
  { immediate: true },
);
let unlisten: UnlistenFn | undefined;
onMounted(async () => {
  unlisten = await api.onGuildDataChanged(() => {
    if (navigation.page === "loot") void load();
  });
});
onUnmounted(() => unlisten?.());

// This account's characters (SoT's character part) are "mine".
const myNames = computed(() => new Set(store.guildSyncData.map((c) => c.name)));
const classOf = computed(
  () =>
    new Map(
      store.guildSyncData.map((c) => [c.name, c.class] as [string, string]),
    ),
);
const rosterClass = computed(() => {
  const map = new Map<string, string>();
  for (const m of store.guildRoster?.members ?? []) {
    if (m.name && m.class) map.set(m.name, m.class);
  }
  return map;
});

const CLASS_COLOR: Record<string, string> = {
  WARRIOR: "#C79C6E",
  PALADIN: "#F58CBA",
  HUNTER: "#ABD473",
  ROGUE: "#FFF569",
  PRIEST: "#FFFFFF",
  SHAMAN: "#0070DE",
  MAGE: "#69CCF0",
  WARLOCK: "#9482C9",
  DRUID: "#FF7D0A",
};
function nameColor(name: string): string {
  const cls = classOf.value.get(name) ?? rosterClass.value.get(name) ?? "";
  return CLASS_COLOR[cls.toUpperCase().replace(/\s/g, "")] ?? "var(--text)";
}

// WoW item quality 0-7.
const QUALITY_COLOR = [
  "#9d9d9d",
  "#ffffff",
  "#1eff00",
  "#0070dd",
  "#a335ee",
  "#ff8000",
  "#e6cc80",
  "#00ccff",
];
function qualityColor(q: number | null | undefined): string {
  return q != null && QUALITY_COLOR[q] ? QUALITY_COLOR[q] : "var(--text)";
}

function wanted(name: string, extra = ""): boolean {
  if (onlyMine.value && !myNames.value.has(name)) return false;
  const q = search.value.trim().toLowerCase();
  return !q || `${name} ${extra}`.toLowerCase().includes(q);
}

const ledger = computed(() => local.value?.epgp ?? null);
const entries = computed<LedgerEntry[]>(() => ledger.value?.entries ?? []);
const baseGp = computed(() => ledger.value?.settings?.baseGp ?? 0);
const minEp = computed(() => ledger.value?.settings?.minEp ?? 0);

/** EP / GP per character = the sum of their ledger rows; PR = EP / (GP +
 *  base GP), none below min EP - as SoTEPGP and the website compute it. */
const standings = computed(() => {
  const sums = new Map<string, { ep: number; gp: number }>();
  for (const e of entries.value) {
    const row = sums.get(e.character) ?? { ep: 0, gp: 0 };
    row.ep += e.ep ?? 0;
    row.gp += e.gp ?? 0;
    sums.set(e.character, row);
  }
  return [...sums.entries()]
    .map(([name, { ep, gp }]) => ({
      name,
      ep,
      gp,
      pr:
        ep >= minEp.value && gp + baseGp.value > 0
          ? Math.round((ep / (gp + baseGp.value)) * 100) / 100
          : null,
    }))
    .sort((a, b) => (b.pr ?? -1) - (a.pr ?? -1) || b.ep - a.ep)
    .map((row, index) => ({ ...row, rank: index + 1 }))
    .filter((row) => wanted(row.name));
});

function itemName(id: number | undefined): string {
  if (!id) return "";
  return local.value?.items[String(id)]?.name ?? `Item ${id}`;
}
function itemQuality(id: number | undefined): number | null {
  return id ? (local.value?.items[String(id)]?.quality ?? null) : null;
}

const KIND_LABEL: Record<string, string> = {
  boss: "Boss kill",
  loot: "Loot",
  ep: "EP",
  gp: "GP",
  undo: "Undo",
  decay: "Decay",
};

const history = computed(() =>
  [...entries.value]
    .sort((a, b) => b.at - a.at)
    .filter((e) =>
      wanted(
        e.character,
        `${itemName(e.itemId)} ${e.reason ?? ""} ${e.boss ?? ""}`,
      ),
    ),
);

/** Drops per recorded raid / dungeon, newest first; runs with none left out. */
interface Drop {
  id: number;
  name: string;
  rarity: number | null;
  looter: string;
  source: string;
  time: string;
}
const drops = computed(() =>
  raids.value
    .map((r) => {
      let loot: Drop[] = [];
      try {
        const parsed = JSON.parse(r.raid.raidJson);
        loot = (Array.isArray(parsed.loot) ? parsed.loot : []).map(
          (l: Record<string, unknown>) => ({
            id: Number(l.id) || 0,
            name: String(l.name ?? ""),
            rarity: typeof l.rarity === "number" ? l.rarity : null,
            looter: String(l.looter ?? ""),
            source: String(l.source ?? ""),
            time: String(l.time ?? ""),
          }),
        );
      } catch {
        // An export that doesn't parse shows no drops.
      }
      return {
        key: r.raid.raidId,
        summary: r.summary,
        loot: loot.filter((d) => wanted(d.looter, `${d.name} ${d.source}`)),
      };
    })
    .filter((r) => r.loot.length),
);
const dropCount = computed(() =>
  drops.value.reduce((n, r) => n + r.loot.length, 0),
);

function when(at: number): string {
  return new Date(at * 1000).toLocaleString(undefined, {
    day: "numeric",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
  });
}
function signed(n: number): string {
  return n > 0 ? `+${n}` : String(n);
}
</script>

<template>
  <div class="loot page">
    <div class="header">
      <h1>Loot</h1>
      <div class="header-actions">
        <button class="refresh-btn" :disabled="loading" @click="load">
          {{ loading ? "Reading…" : "Refresh" }}
        </button>
        <PageHelp title="Loot">
          <h3>What's here</h3>
          <p>
            What the SoT addons saved on this PC: <strong>Standings</strong> -
            everyone's EP, GP and priority (PR = EP / (GP + base GP)) from
            SoTEPGP's ledger; <strong>History</strong> - every ledger row (boss
            kills, loot, manual EP / GP, undo); <strong>Drops</strong> - the
            items that dropped in each raid or dungeon SoT recorded.
          </p>
          <h3>When it changes</h3>
          <p>
            WoW writes these files on /reload or logout, so the page shows the
            state as of then. Your characters (the ones on this WoW account) are
            highlighted. The website's numbers are on Home; the ledger goes up
            from Sync &gt; Raids.
          </p>
        </PageHelp>
      </div>
    </div>

    <p v-if="loadError" class="empty error">{{ loadError }}</p>

    <div class="tabs" role="tablist">
      <button
        class="tab"
        :class="{ active: tab === 'standings' }"
        role="tab"
        :aria-selected="tab === 'standings'"
        @click="tab = 'standings'"
      >
        Standings
        <span class="tab-sub">SoTEPGP</span>
      </button>
      <button
        class="tab"
        :class="{ active: tab === 'history' }"
        role="tab"
        :aria-selected="tab === 'history'"
        @click="tab = 'history'"
      >
        History
        <span class="tab-sub">{{ entries.length }} rows</span>
      </button>
      <button
        class="tab"
        :class="{ active: tab === 'drops' }"
        role="tab"
        :aria-selected="tab === 'drops'"
        @click="tab = 'drops'"
      >
        Drops
        <span class="tab-sub">SoT raids</span>
      </button>
    </div>

    <div class="filters">
      <input
        v-model="search"
        class="search"
        type="search"
        :placeholder="
          tab === 'standings' ? 'Search player' : 'Search player, item or boss'
        "
      />
      <label v-if="myNames.size" class="mine-toggle">
        <input v-model="onlyMine" type="checkbox" />
        Only my characters
      </label>
    </div>

    <!-- Standings, from the ledger -->
    <template v-if="tab === 'standings'">
      <p v-if="ledger" class="meta">
        Base GP {{ baseGp }} · min EP {{ minEp }}
        <template v-if="ledger.settings?.decayPercent != null">
          · decay {{ ledger.settings.decayPercent }} %
        </template>
        <template v-if="ledger.exportedAt">
          · saved {{ when(ledger.exportedAt) }}</template
        >
        <template v-if="ledger.exportedBy">
          by {{ ledger.exportedBy }}</template
        >
      </p>
      <p v-if="!loading && !ledger" class="empty">
        No SoTEPGP ledger on this PC. It's saved by an officer's SoT
        (SoT_EPGP.lua) on /reload or logout.
      </p>
      <p v-else-if="ledger && !standings.length" class="empty">
        Nobody matches.
      </p>
      <table v-else-if="standings.length" class="table">
        <thead>
          <tr>
            <th class="num">#</th>
            <th>Player</th>
            <th class="num">EP</th>
            <th class="num">GP</th>
            <th class="num">PR</th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="row in standings"
            :key="row.name"
            :class="{ mine: myNames.has(row.name) }"
          >
            <td class="num dim">{{ row.rank }}</td>
            <td class="name" :style="{ color: nameColor(row.name) }">
              {{ row.name }}
            </td>
            <td class="num">{{ row.ep }}</td>
            <td class="num">{{ row.gp }}</td>
            <td class="num pr">{{ row.pr ?? "–" }}</td>
          </tr>
        </tbody>
      </table>
    </template>

    <!-- Ledger history -->
    <template v-else-if="tab === 'history'">
      <p v-if="!loading && !ledger" class="empty">
        No SoTEPGP ledger on this PC.
      </p>
      <p v-else-if="ledger && !history.length" class="empty">
        Nothing matches.
      </p>
      <table v-else-if="history.length" class="table">
        <thead>
          <tr>
            <th>When</th>
            <th>Player</th>
            <th>What</th>
            <th class="num">EP</th>
            <th class="num">GP</th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="e in history"
            :key="e.id"
            :class="{ mine: myNames.has(e.character) }"
          >
            <td class="dim nowrap">{{ when(e.at) }}</td>
            <td class="name" :style="{ color: nameColor(e.character) }">
              {{ e.character }}
            </td>
            <td>
              <span class="kind" :class="`kind-${e.kind}`">{{
                KIND_LABEL[e.kind] ?? e.kind
              }}</span>
              <span
                v-if="e.itemId"
                class="item-name"
                :style="{ color: qualityColor(itemQuality(e.itemId)) }"
              >
                {{ itemName(e.itemId) }}
              </span>
              <span v-if="e.kind === 'boss' && e.boss" class="dim">
                {{ e.boss }}</span
              >
              <span v-else-if="e.reason && e.reason !== e.boss" class="dim">
                {{ e.reason }}</span
              >
            </td>
            <td class="num" :class="{ neg: e.ep < 0 }">
              {{ e.ep ? signed(e.ep) : "" }}
            </td>
            <td class="num" :class="{ neg: e.gp < 0 }">
              {{ e.gp ? signed(e.gp) : "" }}
            </td>
          </tr>
        </tbody>
      </table>
    </template>

    <!-- Drops per recorded raid / dungeon -->
    <template v-else>
      <p v-if="!loading && !drops.length" class="empty">
        {{
          search || onlyMine
            ? "Nothing matches."
            : "No drops recorded yet. SoT records what drops in raids and dungeons and saves it on /reload or logout."
        }}
      </p>
      <p v-else class="meta">
        {{ dropCount }} items in {{ drops.length }} runs
      </p>
      <section v-for="run in drops" :key="run.key" class="run">
        <div class="run-title">
          <span class="zone">{{ run.summary.zone }}</span>
          <span class="dim">{{ run.summary.difficulty }}</span>
          <span class="dim small">{{ run.summary.start }}</span>
        </div>
        <table class="table">
          <tbody>
            <tr
              v-for="(d, i) in run.loot"
              :key="`${d.id}-${i}`"
              :class="{ mine: myNames.has(d.looter) }"
            >
              <td class="item-name" :style="{ color: qualityColor(d.rarity) }">
                {{ d.name }}
              </td>
              <td class="name" :style="{ color: nameColor(d.looter) }">
                {{ d.looter }}
              </td>
              <td class="dim">{{ d.source }}</td>
              <td class="dim nowrap">{{ d.time.split(" ")[1] ?? d.time }}</td>
            </tr>
          </tbody>
        </table>
      </section>
    </template>
  </div>
</template>

<style scoped>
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

.tabs {
  display: flex;
  gap: 4px;
  border-bottom: 1px solid var(--border);
  margin-bottom: 12px;
}

.tab {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 2px;
  background: transparent;
  border: none;
  border-bottom: 2px solid transparent;
  color: var(--text-dim);
  padding: 8px 14px;
  font-size: 13px;
  font-weight: 600;
  margin-bottom: -1px;
}

.tab:hover {
  color: var(--text);
}

.tab.active {
  color: var(--text);
  border-bottom-color: var(--accent);
}

.tab-sub {
  font-size: 10px;
  font-weight: 500;
  color: var(--text-dim);
}

.filters {
  display: flex;
  align-items: center;
  gap: 14px;
  margin-bottom: 10px;
}

.search {
  flex: 1;
  max-width: 320px;
  background: var(--bg-panel);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  color: var(--text);
  padding: 7px 10px;
  font-size: 13px;
}

.mine-toggle {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 13px;
  color: var(--text-dim);
  cursor: pointer;
}

.mine-toggle input {
  accent-color: var(--accent);
}

.meta {
  margin: 0 0 10px;
  font-size: 12px;
  color: var(--text-dim);
}

.table {
  width: 100%;
  border-collapse: collapse;
  font-size: 13px;
}

.table th {
  text-align: left;
  font-size: 11px;
  font-weight: 600;
  color: var(--text-dim);
  text-transform: uppercase;
  letter-spacing: 0.04em;
  padding: 6px 8px;
  border-bottom: 1px solid var(--border);
}

.table td {
  padding: 6px 8px;
  border-bottom: 1px solid color-mix(in srgb, var(--border) 60%, transparent);
}

.table tr.mine td {
  background: color-mix(in srgb, var(--accent) 10%, transparent);
}

.table tr.mine td:first-child {
  box-shadow: inset 2px 0 0 var(--accent);
}

.table th.num,
.table .num {
  text-align: right;
  font-variant-numeric: tabular-nums;
}

.table .name {
  font-weight: 600;
}

.table .pr {
  font-weight: 700;
}

.table .neg {
  color: var(--danger);
}

.kind {
  display: inline-block;
  margin-right: 6px;
  padding: 1px 6px;
  border-radius: 999px;
  font-size: 10px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.03em;
  background: color-mix(in srgb, var(--text-dim) 18%, transparent);
  color: var(--text-dim);
}

.kind-loot {
  background: color-mix(in srgb, #a335ee 22%, transparent);
  color: #c58cf5;
}

.kind-boss {
  background: color-mix(in srgb, var(--accent) 18%, transparent);
  color: var(--accent-strong);
}

.kind-undo {
  background: color-mix(in srgb, var(--danger) 18%, transparent);
  color: var(--danger);
}

.item-name {
  font-weight: 600;
}

.run {
  margin-bottom: 16px;
}

.run-title {
  display: flex;
  align-items: baseline;
  gap: 8px;
  margin-bottom: 4px;
  font-size: 13px;
}

.run-title .zone {
  font-weight: 700;
}

.dim {
  color: var(--text-dim);
}

.small {
  font-size: 11px;
}

.nowrap {
  white-space: nowrap;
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
</style>
