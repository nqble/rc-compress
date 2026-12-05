// rc-compress: copies are saved next to the originals, so the default never takes the original's name ("video
// (compressed).mp4"); compressO's is 'compressO-{name}'. Must match `COMPRESSED_TEMPLATE` in `outputFileName.ts`.
export const DEFAULT_FILE_NAME_TEMPLATE = '{name} (compressed)'

/** compressO's default prefix, which rc-compress 0.1.x stored but read as no prefix */
const COMPRESSO_DEFAULT_PREFIX = 'compressO-'

export const FILE_NAME_TOKENS = [
  '{name}',
  '{date}',
  '{time}',
  '{preset}',
] as const

export type FileNameToken = (typeof FILE_NAME_TOKENS)[number]

/** Removes characters that aren't allowed in file names */
export function sanitizeFileNamePart(value: string) {
  return value.replace(/[/\\:*?"<>|\u0000-\u001f]/g, '')
}

/**
 * Converts a legacy prefix setting (e.g. `compressO-` or `""`) to a file name template
 * (`compressO-{name}` or `""` to keep the original name).
 */
export function migratePrefixToTemplate(prefix: string | null | undefined) {
  // rc-compress 0.1.x: no prefix (or compressO's, read as none) meant "video (compressed).mp4"
  if (prefix == null || prefix === '' || prefix === COMPRESSO_DEFAULT_PREFIX) {
    return DEFAULT_FILE_NAME_TEMPLATE
  }
  return `${prefix}{name}`
}

/**
 * Extracts a legacy prefix when `template` is strictly `<prefix>{name}`, so older readers that
 * only understand `filePrefix` stay compatible.
 */
export function getLegacyPrefixFromTemplate(template: string) {
  if (!template) return ''
  const match = /^([^{}]*)\{name\}$/i.exec(template)
  return match ? match[1] : ''
}

/** Splits a file name into its base stem and extension (without the leading dot) */
export function splitFileName(fileName: string) {
  const lastDot = fileName.lastIndexOf('.')
  if (lastDot > 0 && lastDot < fileName.length - 1) {
    return {
      stem: fileName.slice(0, lastDot),
      extension: fileName.slice(lastDot + 1),
    }
  }
  return { stem: fileName, extension: '' }
}

function pad2(value: number) {
  return String(value).padStart(2, '0')
}

export function formatLocalDate(date: Date) {
  return `${date.getFullYear()}-${pad2(date.getMonth() + 1)}-${pad2(date.getDate())}`
}

export function formatLocalTime(date: Date) {
  return `${pad2(date.getHours())}-${pad2(date.getMinutes())}-${pad2(date.getSeconds())}`
}

/**
 * Formats an output file name (preserving its extension) with a template such as
 * `compressO-{name}`, `{name}_compressed`, or `{name}_{date}`. Empty templates keep the original
 * file name.
 */
export function applyFileNameTemplate(
  fileName: string,
  template: string | null | undefined,
  {
    presetName = 'Standard',
    now = new Date(),
  }: {
    presetName?: string | null
    now?: Date
  } = {},
) {
  if (!fileName) return ''
  const { stem, extension } = splitFileName(fileName)
  const rawTemplate = template ?? ''
  const pattern = rawTemplate.trim().length > 0 ? rawTemplate : '{name}'
  const tokens: Record<string, string> = {
    name: stem,
    date: formatLocalDate(now),
    time: formatLocalTime(now),
    preset: sanitizeFileNamePart(presetName || 'Standard').trim() || 'Standard',
  }
  const rendered = pattern.replace(
    /\{(name|date|time|preset)\}/gi,
    (_, key: string) => tokens[key.toLowerCase()] ?? '',
  )
  // Trailing dots/spaces are invalid on Windows file names
  const cleanedStem = sanitizeFileNamePart(rendered)
    .replace(/[. ]+$/, '')
    .trim()
  const finalStem = cleanedStem || stem
  return extension ? `${finalStem}.${extension}` : finalStem
}
