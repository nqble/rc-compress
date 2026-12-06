// rc-compress: whether an output is worth saving, by its size against the original's. Used by
// `saveQueueOutput` (the queue: right-click menu, drop zone, command line) and
// `autoSaveCompressedMedia` (the main window) in src/routes/(root)/-save.ts; tested by scripts/test-output-size.mjs. Kept free of imports so the
// test can load it on its own.

/** Why an output is not saved: larger than the original, or exactly the same size */
export type OutputSizeReason = 'larger' | 'notSmaller'

/**
 * An output exactly the size of its original saved nothing (e.g. a WAV, which stays uncompressed
 * PCM), so it is never saved, whatever "Skip larger outputs" says; a larger one is skipped only
 * when that setting is on.
 */
export function outputSizeReason(
  originalSize: number,
  outputSize: number,
  saveLargerOutputs: boolean,
): OutputSizeReason | null {
  if (originalSize <= 0) {
    return null
  }
  if (outputSize === originalSize) {
    return 'notSmaller'
  }
  if (!saveLargerOutputs && outputSize > originalSize) {
    return 'larger'
  }
  return null
}

/** How many finished queue items were not saved because of their size (see `outputSizeReason`) */
export function countNotSavedBySize(
  items: readonly { reason: string | null }[],
) {
  return items.filter(
    (item) => item.reason === 'larger' || item.reason === 'notSmaller',
  ).length
}
