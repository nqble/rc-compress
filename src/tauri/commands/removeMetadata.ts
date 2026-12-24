import { core } from '@tauri-apps/api'

import type { FileMetadata } from '@/types/fs'

/**
 * Copies a video or audio file without its metadata, its picture and sound untouched (see
 * `remove_metadata.rs`), into the app's cache; cancelled like a compression, by `id`
 */
export function copyWithoutMetadata(id: string, path: string) {
  return core.invoke<FileMetadata>('copy_without_metadata', { id, path })
}
