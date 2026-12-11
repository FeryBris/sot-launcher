// Raids recorded by SoT (SoTRaid) / SoTRaidLootSync, as the Raids page
// shows them and Sync > Raids uploads them.
import type { SyncableRaid } from './types'

/** The fields of an export (`raidJson`) the views show; the whole string is
 *  what gets uploaded, untouched. */
export interface RaidSummary {
  /** "dungeon": SoT records dungeon groups too (they go to the website's
   *  dungeon runs, not raids). */
  kind: 'raid' | 'dungeon'
  zone: string
  difficulty: string
  start: string
  end: string
  playerCount: number
  bossKillCount: number
}

export function parseSummary(raidJson: string): RaidSummary | null {
  try {
    const parsed = JSON.parse(raidJson)
    return {
      kind: parsed.kind === 'dungeon' ? 'dungeon' : 'raid',
      zone: parsed.zone ?? 'Unknown',
      difficulty: parsed.difficulty ?? 'Unknown',
      start: parsed.start ?? '',
      end: parsed.end ?? '',
      playerCount: Array.isArray(parsed.players) ? parsed.players.length : 0,
      bossKillCount: Array.isArray(parsed.bossKills) ? parsed.bossKills.length : 0,
    }
  } catch {
    return null
  }
}

/** Short raid-group formations that never entered an instance (no zone, no
 *  boss kills): recorded like any other, never worth uploading. */
export function isWorthShowing(summary: RaidSummary | null): summary is RaidSummary {
  return !!summary && summary.zone !== 'None' && summary.bossKillCount > 0
}

export interface RecordedRaid {
  raid: SyncableRaid
  summary: RaidSummary
}

/** The exports worth showing, newest first. */
export function recordedRaids(raids: SyncableRaid[]): RecordedRaid[] {
  return raids
    .map((raid) => ({ raid, summary: parseSummary(raid.raidJson) }))
    .filter((r): r is RecordedRaid => isWorthShowing(r.summary))
}
