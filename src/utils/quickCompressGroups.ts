// The user's own Quick Compress groups (Settings -> Right-click Menu): file types with the preset
// "Quick Compress" uses for them, checked before the built-in video, image and audio presets.
// Kept free of imports so `scripts/test-quick-compress-groups.mjs` can run it on its own.

/** The kinds of media a preset is made for (`PresetMediaType`) */
type GroupMediaType = 'video' | 'image' | 'audio'

export type QuickCompressGroup = {
  id: string
  /** The name given in versions before 0.2.3, no longer shown (`""` since) */
  name: string
  /** A group holds one kind of media, as its preset is made for one kind */
  mediaType: GroupMediaType
  /** Lower case, without the dot, e.g. `mov` */
  extensions: string[]
  /** A preset choice, as `PresetChoiceSelect` gives it (Default unless chosen) */
  presetId: string
}

const MEDIA_TYPES: GroupMediaType[] = ['video', 'image', 'audio']

/** A file's extension, lower case and without the dot (`""` when it has none) */
export function extensionOf(path: string) {
  const name = path.split(/[\\/]/).pop() ?? ''
  const dot = name.lastIndexOf('.')
  if (dot <= 0) {
    return ''
  }
  return name.slice(dot + 1).toLowerCase()
}

/**
 * The first of the user's groups, in their order, that holds this file's type, for the kind of
 * media the file is compressed as; `undefined` falls back to the built-in preset of that kind
 */
export function findQuickCompressGroup(
  groups: readonly QuickCompressGroup[],
  path: string,
  mediaType: GroupMediaType,
) {
  const extension = extensionOf(path)
  return groups.find(
    (group) =>
      group.mediaType === mediaType && group.extensions.includes(extension),
  )
}

/** The kind of media a file type is; GIF, in both lists, is opened as an image */
function kindOf(
  extension: string,
  typesByKind: Record<GroupMediaType, readonly string[]>,
) {
  const kinds: GroupMediaType[] = ['image', 'video', 'audio']
  return kinds.find((kind) => typesByKind[kind].includes(extension))
}

/**
 * The groups with the typed file types added ("mov, .MKV mp3"): one new group per kind of media, as a preset
 * is for one kind. A type another group had moves to the new one. `unknown`: the types that can't be compressed.
 */
export function addFileTypes(
  groups: readonly QuickCompressGroup[],
  text: string,
  typesByKind: Record<GroupMediaType, readonly string[]>,
  newId: () => string,
) {
  const words = text.split(/[\s,;]+/).filter(Boolean)
  const typed = Array.from(
    new Set(words.map((word) => word.replace(/^\*?\./, '').toLowerCase())),
  )
  const unknown = typed.filter((type) => !kindOf(type, typesByKind))
  const added = MEDIA_TYPES.map((mediaType) => ({
    id: newId(),
    name: '',
    mediaType,
    extensions: typed.filter((type) => kindOf(type, typesByKind) === mediaType),
    presetId: 'default',
  })).filter((group) => group.extensions.length > 0)
  if (added.length === 0) return { groups: [...groups], unknown }
  const kept = groups
    .map((group) => ({
      ...group,
      extensions: group.extensions.filter((type) => !typed.includes(type)),
    }))
    .filter((group) => group.extensions.length > 0)
  return { groups: [...kept, ...added], unknown }
}

/** The stored groups, dropping any that are not valid */
export function readQuickCompressGroups(stored: unknown): QuickCompressGroup[] {
  if (!Array.isArray(stored)) {
    return []
  }
  return stored.filter(
    (group): group is QuickCompressGroup =>
      typeof group?.id === 'string' &&
      typeof group?.name === 'string' &&
      MEDIA_TYPES.includes(group?.mediaType) &&
      Array.isArray(group?.extensions) &&
      group.extensions.every(
        (extension: unknown) => typeof extension === 'string',
      ) &&
      typeof group?.presetId === 'string',
  )
}
