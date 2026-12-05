// rc-compress's rule on top of compressO's file name templates (`utils/fileNameTemplate.ts`): with "Replace
// original files" on and the default template, the copy keeps the original's name, because that option replaces an
// original by a copy of the same name. Any other template is used as it is. Kept free of imports so
// `scripts/test-output-file-name.mjs` can run it.

/** rc-compress's default template; must match `DEFAULT_FILE_NAME_TEMPLATE` in `fileNameTemplate.ts` */
export const COMPRESSED_TEMPLATE = '{name} (compressed)'

/** The template a copy is saved with (see the header); an empty template keeps the original name */
export function templateForSave(
  template: string | null | undefined,
  replacesOriginal: boolean,
) {
  const isDefault = (template ?? COMPRESSED_TEMPLATE) === COMPRESSED_TEMPLATE
  if (replacesOriginal && isDefault) {
    return ''
  }
  return template
}
