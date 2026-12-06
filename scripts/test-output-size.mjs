// Tests for rc-compress's rule on which queue outputs are saved by size (src/utils/outputSize.ts).
// Run with: pnpm test:output-size
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import ts from 'typescript'

const source = readFileSync(
  new URL('../src/utils/outputSize.ts', import.meta.url),
  'utf8',
)
const { outputText } = ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.ESNext },
})
const { countNotSavedBySize, outputSizeReason } = await import(
  `data:text/javascript;base64,${Buffer.from(outputText).toString('base64')}`
)

test('a smaller output is saved', () => {
  assert.equal(outputSizeReason(1000, 400, false), null)
  assert.equal(outputSizeReason(1000, 400, true), null)
})

test('an output the same size as the original is never saved (e.g. a WAV)', () => {
  assert.equal(outputSizeReason(5292078, 5292078, true), 'notSmaller')
  assert.equal(outputSizeReason(5292078, 5292078, false), 'notSmaller')
})

test('a larger output is skipped only when "Skip larger outputs" is on', () => {
  assert.equal(outputSizeReason(1000, 1200, false), 'larger')
  assert.equal(outputSizeReason(1000, 1200, true), null)
})

test('an unknown original size never blocks saving', () => {
  assert.equal(outputSizeReason(0, 0, false), null)
  assert.equal(outputSizeReason(0, 500, false), null)
})

test('the queue counts items not saved because of their size', () => {
  const items = [
    { reason: null },
    { reason: 'notSmaller' },
    { reason: 'larger' },
    { reason: 'compressFailed' },
  ]
  assert.equal(countNotSavedBySize(items), 2)
  assert.equal(countNotSavedBySize([{ reason: null }]), 0)
})
