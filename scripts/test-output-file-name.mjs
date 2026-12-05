// Tests for rc-compress's rule on the template a copy is saved with (src/utils/outputFileName.ts); the
// templates themselves are tested in test-file-name-template.mjs. Run with: pnpm test:output-file-name
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import ts from 'typescript'

const source = readFileSync(
  new URL('../src/utils/outputFileName.ts', import.meta.url),
  'utf8',
)
const { outputText } = ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.ESNext },
})
const { COMPRESSED_TEMPLATE, templateForSave } = await import(
  `data:text/javascript;base64,${Buffer.from(outputText).toString('base64')}`
)

const templateSource = readFileSync(
  new URL('../src/utils/fileNameTemplate.ts', import.meta.url),
  'utf8',
)

test('the default template matches fileNameTemplate.ts', () => {
  assert.ok(
    templateSource.includes(
      `DEFAULT_FILE_NAME_TEMPLATE = '${COMPRESSED_TEMPLATE}'`,
    ),
  )
})

test('with Replace original files on, the default template keeps the original name', () => {
  assert.equal(templateForSave(COMPRESSED_TEMPLATE, true), '')
  assert.equal(templateForSave(null, true), '')
})

test('without replacing, or with a template of your own, the template is used as it is', () => {
  assert.equal(templateForSave(COMPRESSED_TEMPLATE, false), COMPRESSED_TEMPLATE)
  assert.equal(templateForSave('small-{name}', true), 'small-{name}')
  assert.equal(templateForSave('', false), '')
})
