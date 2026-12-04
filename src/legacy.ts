import type { LegacyAchievement, SyncedCharacter } from './types'

/**
 * Legacy is per WoW account (probe 2): every character of one account reports
 * the same achievements and Legacy Track, so it's shown once per account,
 * from that account's newest save. Labelled "Account 1", "Account 2" - the
 * WTF/Account folder name isn't shown.
 */
export interface AccountLegacy {
  account: string
  label: string
  /** The character whose save it's read from (the newest). */
  character: SyncedCharacter
  /** Legacy Points; null from an addon before 0.7.0 (it had no points). */
  points: number | null
  trackLevel: number | null
  trackMax: number | null
  completed: number | null
  total: number | null
  lastEarned: LegacyAchievement | null
  closest: { achievement: LegacyAchievement; done: number; required: number }[]
}

/** How far an unfinished achievement is: criteria done / criteria, or one criterion's quantity. */
function progressOf(achievement: LegacyAchievement): { done: number; required: number } {
  const criteria = achievement.criteria ?? []
  if (criteria.length === 1 && (criteria[0].required ?? 0) > 1) {
    return { done: criteria[0].quantity ?? 0, required: criteria[0].required ?? 0 }
  }
  return { done: criteria.filter((c) => c.done).length, required: criteria.length }
}

export function legacyByAccount(characters: SyncedCharacter[]): AccountLegacy[] {
  const newest = new Map<string, SyncedCharacter>()
  for (const character of characters) {
    if (!character.legacy) continue
    const current = newest.get(character.account)
    if (!current || character.updatedAt > current.updatedAt) newest.set(character.account, character)
  }

  return [...newest.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([account, character], index) => {
      const legacy = character.legacy!
      const achievements = legacy.achievements ?? []
      // Account-wide ones are the Legacy ones; before 0.7.0 nothing says, so all count.
      const hasFlags = achievements.some((a) => a.accountWide !== undefined)
      const legacyOnes = hasFlags ? achievements.filter((a) => a.accountWide) : achievements

      const lastEarned =
        legacyOnes
          .filter((a) => a.completed && a.completedOn)
          .sort((a, b) => (b.completedOn ?? '').localeCompare(a.completedOn ?? ''))[0] ?? null

      const closest = legacyOnes
        .filter((a) => !a.completed)
        .map((achievement) => ({ achievement, ...progressOf(achievement) }))
        .filter((entry) => entry.required > 0 && entry.done > 0)
        .sort((a, b) => b.done / b.required - a.done / a.required)
        .slice(0, 3)

      return {
        account,
        label: `Account ${index + 1}`,
        character,
        points: legacy.points ?? null,
        trackLevel: legacy.trackLevel ?? null,
        trackMax: legacy.trackMax ?? null,
        completed: legacy.completed ?? null,
        total: legacy.total ?? null,
        lastEarned,
        closest,
      }
    })
}
