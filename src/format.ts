const MONTH_NAMES = [
  'January',
  'February',
  'March',
  'April',
  'May',
  'June',
  'July',
  'August',
  'September',
  'October',
  'November',
  'December',
]

const BRATISLAVA_TZ = 'Europe/Bratislava'

/** Pulls the wall-clock fields (as numbers) that `date` corresponds to in
 *  Bratislava specifically - not this machine's own system timezone, which
 *  could be set to anything regardless of where the launcher's actually
 *  run from. hourCycle 'h23' avoids Intl's midnight-as-"24" quirk under
 *  'h24'. */
function bratislavaParts(date: Date) {
  const parts = new Intl.DateTimeFormat('en-US', {
    timeZone: BRATISLAVA_TZ,
    year: 'numeric',
    month: 'numeric',
    day: 'numeric',
    hour: 'numeric',
    minute: 'numeric',
    second: 'numeric',
    hourCycle: 'h23',
  }).formatToParts(date)

  const get = (type: string) => Number(parts.find((p) => p.type === type)?.value ?? 0)
  return {
    year: get('year'),
    month: get('month'),
    day: get('day'),
    hour: get('hour'),
    minute: get('minute'),
    second: get('second'),
  }
}

/** House date/time format for the whole launcher: "HH:MM:SS D. MonthName
 *  YYYY" - e.g. "14:36:59 28. February 2026" - always in Europe/Bratislava
 *  (this guild runs on Slovak time), regardless of the viewing machine's
 *  own system timezone. */
export function formatDateTime(date: Date): string {
  const { year, month, day, hour, minute, second } = bratislavaParts(date)
  const pad = (n: number) => String(n).padStart(2, '0')
  const time = `${pad(hour)}:${pad(minute)}:${pad(second)}`
  return `${time} ${day}. ${MONTH_NAMES[month - 1]} ${year}`
}

const WEEKDAY_NAMES = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday']

/** The Bratislava calendar day, "YYYY-MM-DD" - for grouping by date. */
export function dayKey(date: Date): string {
  const { year, month, day } = bratislavaParts(date)
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${year}-${pad(month)}-${pad(day)}`
}

/** "Sunday, 6. December 2026" (Bratislava). */
export function formatDayHeading(date: Date): string {
  const { year, month, day } = bratislavaParts(date)
  // The weekday of that calendar day, independent of this machine's zone.
  const weekday = WEEKDAY_NAMES[new Date(Date.UTC(year, month - 1, day)).getUTCDay()]
  return `${weekday}, ${day}. ${MONTH_NAMES[month - 1]} ${year}`
}

/** "HH:MM" (Bratislava). */
export function formatTime(date: Date): string {
  const { hour, minute } = bratislavaParts(date)
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${pad(hour)}:${pad(minute)}`
}
