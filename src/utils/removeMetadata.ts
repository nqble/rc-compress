// "Remove metadata" in the right-click menu (see `explorer_menu.rs`): the settings that copy an image without its
// metadata (location, camera, dates), saved losslessly. A video or audio file is copied by ffmpeg instead (see
// `remove_metadata.rs`); these settings are for one that can't be: encoded again at a high quality, as compressO's
// `shouldDisableCompression` still does. The preset's other edits (size, frame rate, target size) are turned off. Kept
// free of imports so `scripts/test-remove-metadata.mjs` can run it.

type MetadataFields = {
  shouldStripMetadata?: boolean
  metadataConfig?: unknown
  shouldUseTargetSize?: boolean
  shouldEnableCustomDimensions?: boolean
  shouldEnableCustomFPS?: boolean
  shouldDisableCompression?: boolean
  isLossless?: boolean
}

/** `config` changed to only remove the metadata of an image (`isImage`) or a video or audio file */
export function metadataOnlyConfig<Config extends MetadataFields>(
  config: Config,
  isImage: boolean,
): Config {
  const withoutMetadata = {
    ...config,
    shouldStripMetadata: true,
    metadataConfig: null,
    shouldUseTargetSize: false,
    shouldEnableCustomDimensions: false,
  }
  if (isImage) {
    return { ...withoutMetadata, isLossless: true }
  }
  return {
    ...withoutMetadata,
    shouldDisableCompression: true,
    shouldEnableCustomFPS: false,
  }
}
