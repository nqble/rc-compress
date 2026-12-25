// What the brief notice of a right-click menu launch says (see `menu_notice.rs` and `routes/webviews/menu-notice/`),
// worked out from the queue. Kept free of imports so `scripts/test-menu-notice.mjs` can run it.

/** The queue item fields the notice reads (a `DropQueueItem`) */
export type NoticeItem = {
  id: string
  path: string
  status: 'waiting' | 'compressing' | 'done' | 'failed' | 'cancelled'
  progress: number
  /** Chosen in the right-click menu */
  quickCompress: boolean
  removeMetadata: boolean
  originalSize: number | null
  outputSize: number | null
  savedPath: string | null
  message?: string | null
  /** Why it was not saved, or failed (see `DropQueueItemReason`) */
  reason?: string | null
  error?: string | null
}

export type NoticeSummary =
  | { state: 'waiting' }
  | {
      state: 'compressing'
      name: string
      /** The file it is at, from 1, of `total` */
      position: number
      total: number
      /** Of all the files, 0 to 100 */
      progress: number
    }
  | {
      state: 'saved'
      count: number
      originalSize: number
      outputSize: number
      /** 0 when the copies are not smaller */
      percentSmaller: number
      savedPath: string | null
      isMetadataOnly: boolean
    }
  /** Some saved, some not: `name` is the first that was not, `isTooSmall` when it got no smaller */
  | {
      state: 'partly'
      saved: number
      notSaved: number
      name: string
      isTooSmall: boolean
      savedPath: string | null
    }
  | { state: 'notSmaller'; name: string }
  /** Sound with no size to choose (WAV, FLAC) */
  | { state: 'lossless'; ids: string[]; name: string; count: number }
  | {
      state: 'failed'
      ids: string[]
      name: string
      count: number
      message: string | null
      error: string | null
    }
  /** Compressed, but its preset asks where to save, which only the app can */
  | { state: 'needsSaving'; name: string; message: string | null }
  | { state: 'stopped' }

const FINISHED = new Set(['done', 'failed', 'cancelled'])
/** Compressed, but the copy came out no smaller, so none was saved */
const NO_SMALLER = new Set(['larger', 'notSmaller'])

function fileName(path: string) {
  return path.split(/[\\/]/).pop() ?? path
}

/** The files of this notice: chosen in the menu, & not `earlierIds`, done before it opened */
export function noticeItems<T extends NoticeItem>(
  items: readonly T[],
  earlierIds: readonly string[],
) {
  return items.filter(
    (item) => item.quickCompress && !earlierIds.includes(item.id),
  )
}

function summarizeProgress(items: NoticeItem[]): NoticeSummary {
  const finished = items.filter((item) => FINISHED.has(item.status)).length
  const current =
    items.find((item) => item.status === 'compressing') ??
    items.find((item) => item.status === 'waiting')
  const total = items.reduce(
    (sum, item) => sum + (FINISHED.has(item.status) ? 100 : item.progress),
    0,
  )
  return {
    state: 'compressing',
    name: fileName(current?.path ?? ''),
    position: finished + 1,
    total: items.length,
    progress: Math.round(total / items.length),
  }
}

function summarizeSaved(items: NoticeItem[]): NoticeSummary {
  const sum = (size: (item: NoticeItem) => number | null) =>
    items.reduce((total, item) => total + (size(item) ?? 0), 0)
  const originalSize = sum((item) => item.originalSize)
  const outputSize = sum((item) => item.outputSize)
  const smaller = originalSize > 0 ? 1 - outputSize / originalSize : 0
  return {
    state: 'saved',
    count: items.length,
    originalSize,
    outputSize,
    percentSmaller: Math.max(0, Math.round(smaller * 100)),
    savedPath: items[items.length - 1].savedPath,
    isMetadataOnly: items.every((item) => item.removeMetadata),
  }
}

function summarizeNotSaved(items: NoticeItem[]): NoticeSummary {
  const failed = items.filter((item) => item.status === 'failed')
  const [first] = items
  const name = fileName(first.path)
  if (failed.length === 0) return { state: 'notSmaller', name }
  if (failed.every((item) => item.reason === 'noSaveLocation')) {
    return { state: 'needsSaving', name, message: failed[0].message ?? null }
  }
  const ids = failed.map((item) => item.id)
  const count = failed.length
  if (failed.every((item) => item.reason === 'lossless')) {
    return { state: 'lossless', ids, name, count }
  }
  return {
    state: 'failed',
    ids,
    name,
    count,
    message: failed[0].message ?? null,
    error: failed[0].error ?? null,
  }
}

/** What the notice says of its files (see `noticeItems`) */
export function summarize(items: NoticeItem[]): NoticeSummary {
  if (items.length === 0) return { state: 'waiting' }
  if (items.some((item) => !FINISHED.has(item.status))) {
    return summarizeProgress(items)
  }
  const isNotSaved = (item: NoticeItem) =>
    item.status === 'failed' ||
    (item.status === 'done' && NO_SMALLER.has(item.reason ?? ''))
  const notSaved = items.filter(isNotSaved)
  const saved = items.filter(
    (item) => item.status === 'done' && !isNotSaved(item),
  )
  if (saved.length === 0 && notSaved.length === 0) return { state: 'stopped' }
  if (notSaved.length === 0) return summarizeSaved(saved)
  if (saved.length === 0) return summarizeNotSaved(notSaved)
  return {
    state: 'partly',
    saved: saved.length,
    notSaved: notSaved.length,
    name: fileName(notSaved[0].path),
    isTooSmall: NO_SMALLER.has(notSaved[0].reason ?? ''),
    savedPath: saved[saved.length - 1].savedPath,
  }
}

/** Long enough to read it & to press its button */
const CLOSE_AFTER_MS = 8000
/** There is something to decide: try again, or save as another format */
const CLOSE_AFTER_CHOICE_MS = 30000
/** Closes even if no media ever arrives (e.g. a launch that failed to read its files) */
const GIVE_UP_AFTER_MS = 15000

/**
 * How long until the notice closes itself, or `null` while something is compressing: closing it can quit
 * the app, which would stop the compression. `skipped`: the files that can't be compressed.
 */
export function closeDelay(
  summary: NoticeSummary,
  skipped: number,
): number | null {
  switch (summary.state) {
    case 'compressing':
      return null
    case 'waiting':
      return skipped > 0 ? CLOSE_AFTER_MS : GIVE_UP_AFTER_MS
    case 'stopped':
      return 0
    case 'failed':
    case 'lossless':
    case 'needsSaving':
      return CLOSE_AFTER_CHOICE_MS
    default:
      return CLOSE_AFTER_MS
  }
}
