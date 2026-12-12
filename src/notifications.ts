import * as api from './api'
import type { HomeOverview } from './types'

/**
 * Desktop notifications from what GET /home says (owner, 2026-12-12 -
 * suggestion 7), checked after every Home refresh (store.ts - on start,
 * after syncs and every few minutes):
 *  - a raid you answered as coming to starts within 30 minutes;
 *  - an item was awarded to one of your characters;
 *  - your characters' EP changed (an EPGP upload, decay).
 * What was already told is kept in localStorage, so a restart doesn't say
 * it again; the first check after sign-in only records (no flood of old
 * loot). Off in Settings: the Rust side drops them (show_notification).
 */

const KEY = 'sot:notified'
const REMINDER_MS = 30 * 60 * 1000
/** Answers that mean "I'm coming" (Raid-Helper's: not bench / absence). */
const COMING = new Set(['signed', 'late', 'tentative'])

interface Told {
  /** Raids already reminded of. */
  raids: number[]
  /** The newest award id seen; null = never checked. */
  lastAwardId: number | null
  /** EP per character name at the last check. */
  ep: Record<string, number>
}

function load(): Told {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? 'null')
    if (saved && Array.isArray(saved.raids)) return saved as Told
  } catch {
    // Unreadable: start over.
  }
  return { raids: [], lastAwardId: null, ep: {} }
}

function save(told: Told) {
  try {
    localStorage.setItem(KEY, JSON.stringify(told))
  } catch {
    // Storage blocked: only told again next time.
  }
}

function notify(title: string, body: string) {
  void api.showNotification(title, body).catch(() => {
    // No notification service (some Linux desktops): nothing to do.
  })
}

/** Forgets what was told (sign-out: the next account starts fresh). */
export function resetNotifications() {
  localStorage.removeItem(KEY)
}

export function checkHomeNotifications(home: HomeOverview, now = Date.now()) {
  const told = load()
  const firstCheck = told.lastAwardId === null

  // Raid reminders.
  for (const raid of home.upcomingRaids) {
    const startsAt = raid.startsAt?.raw ? Date.parse(String(raid.startsAt.raw)) : NaN
    if (!Number.isFinite(startsAt) || told.raids.includes(raid.id)) continue
    const left = startsAt - now
    if (left <= 0 || left > REMINDER_MS || !COMING.has(raid.myAnswer ?? '')) continue
    told.raids.push(raid.id)
    const minutes = Math.max(1, Math.round(left / 60000))
    notify(
      `${raid.name} starts in ${minutes} min`,
      raid.instance ? `${raid.instance} - see you there.` : 'See you there.',
    )
  }
  // Only the latest few matter (raids come and go).
  told.raids = told.raids.slice(-20)

  // Loot awarded to your characters.
  const newestId = home.awards.reduce((max, award) => Math.max(max, award.id), told.lastAwardId ?? 0)
  if (!firstCheck) {
    const mine = home.awards
      .filter((award) => award.character.isMine && award.id > (told.lastAwardId ?? 0))
      .sort((a, b) => a.id - b.id)
    for (const award of mine.slice(-3)) {
      const parts = [award.bossName, award.gp ? `${award.gp} GP` : null].filter(Boolean)
      notify(
        `${award.character.name} received ${award.item.name}`,
        parts.length ? parts.join(' · ') : (award.raidName ?? ''),
      )
    }
    if (mine.length > 3) {
      notify('More loot', `${mine.length - 3} more items for your characters - see Loot.`)
    }
  }
  told.lastAwardId = newestId

  // EP changes, one notification for all your characters.
  const changes: string[] = []
  const ep: Record<string, number> = {}
  for (const row of home.epgp.standings) {
    const name = row.character.name
    ep[name] = row.ep
    const before = told.ep[name]
    if (!firstCheck && before !== undefined && before !== row.ep) {
      const delta = row.ep - before
      changes.push(`${name}: ${row.ep} EP (${delta > 0 ? '+' : ''}${delta})`)
    }
  }
  if (changes.length) notify('EP updated', changes.join('\n'))
  told.ep = ep

  save(told)
}
