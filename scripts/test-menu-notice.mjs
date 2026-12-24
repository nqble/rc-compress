// Checks what the brief notice of a right-click menu launch says (src/utils/menuNotice.ts): how far its files are,
// then how it went, and how long it stays.
// Run with: pnpm test:menu-notice
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import ts from 'typescript'

const source = readFileSync(
  new URL('../src/utils/menuNotice.ts', import.meta.url),
  'utf8',
)
const { outputText } = ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.ESNext },
})
const { closeDelay, noticeItems, summarize } = await import(
  `data:text/javascript;base64,${Buffer.from(outputText).toString('base64')}`
)

const item = (id, status, more = {}) => ({
  id,
  path: `C:\\Trip\\${id}.mp4`,
  status,
  progress: 0,
  quickCompress: true,
  removeMetadata: false,
  originalSize: 1000,
  outputSize: null,
  savedPath: null,
  ...more,
})
const saved = (id, outputSize, more) =>
  item(id, 'done', { outputSize, savedPath: `${id}-out.mp4`, ...more })

test('only the files of this menu launch count, not what else is in the queue', () => {
  const items = [
    item('earlier', 'done'),
    item('dropped', 'compressing', { quickCompress: false }),
    item('mine', 'waiting'),
  ]
  assert.deepEqual(
    noticeItems(items, ['earlier']).map(({ id }) => id),
    ['mine'],
  )
})

test('compressing: which file, how many, and the progress of all of them', () => {
  const items = [
    saved('a', 500),
    item('b', 'compressing', { progress: 50 }),
    item('c', 'waiting'),
    item('d', 'waiting'),
  ]
  assert.deepEqual(summarize(items), {
    state: 'compressing',
    name: 'b.mp4',
    position: 2,
    total: 4,
    progress: 38,
  })
})

test('compressing: the first waiting file is named before any has started', () => {
  const { name, position } = summarize([
    item('a', 'waiting'),
    item('b', 'waiting'),
  ])
  assert.equal(name, 'a.mp4')
  assert.equal(position, 1)
})

test('done: how many, their sizes before and after, and where to show them', () => {
  assert.deepEqual(summarize([saved('a', 200), saved('b', 440)]), {
    state: 'saved',
    count: 2,
    originalSize: 2000,
    outputSize: 640,
    percentSmaller: 68,
    savedPath: 'b-out.mp4',
    isMetadataOnly: false,
  })
})

test('done, but not smaller (saved at any size): no percentage', () => {
  assert.equal(summarize([saved('a', 1200)]).percentSmaller, 0)
})

test('Remove metadata says so, not how much smaller', () => {
  const summary = summarize([saved('a', 990, { removeMetadata: true })])
  assert.equal(summary.isMetadataOnly, true)
})

test('some not saved: how many of each, and why the first was not', () => {
  const summary = summarize([
    saved('a', 500),
    item('b', 'done', { reason: 'notSmaller' }),
    item('c', 'failed', { reason: 'compressFailed' }),
  ])
  assert.deepEqual(summary, {
    state: 'partly',
    saved: 1,
    notSaved: 2,
    name: 'b.mp4',
    isTooSmall: true,
    savedPath: 'a-out.mp4',
  })
})

test('one file that got no smaller', () => {
  for (const reason of ['larger', 'notSmaller']) {
    assert.deepEqual(summarize([item('a', 'done', { reason })]), {
      state: 'notSmaller',
      name: 'a.mp4',
    })
  }
})

test('lossless sound that has no size to choose can be made an MP3 instead', () => {
  assert.deepEqual(summarize([item('a', 'failed', { reason: 'lossless' })]), {
    state: 'lossless',
    ids: ['a'],
    name: 'a.mp4',
    count: 1,
  })
})

test('one file that failed can be tried again', () => {
  assert.deepEqual(
    summarize([item('a', 'failed', { message: 'Why', error: 'Details' })]),
    {
      state: 'failed',
      ids: ['a'],
      name: 'a.mp4',
      count: 1,
      message: 'Why',
      error: 'Details',
    },
  )
})

test('a preset that asks where to save: the copy waits in the app, so trying again is no use', () => {
  const summary = summarize([
    item('a', 'failed', { reason: 'noSaveLocation', message: 'Choose' }),
  ])
  assert.deepEqual(summary, {
    state: 'needsSaving',
    name: 'a.mp4',
    message: 'Choose',
  })
  assert.equal(closeDelay(summary, 0), 30000)
})

test('stopped: the notice has nothing to say', () => {
  assert.deepEqual(summarize([item('a', 'cancelled')]), { state: 'stopped' })
  const summary = summarize([saved('a', 500), item('b', 'cancelled')])
  assert.equal(summary.state, 'saved')
  assert.equal(summary.count, 1)
})

test('still waiting for the queue to arrive', () => {
  assert.deepEqual(summarize([]), { state: 'waiting' })
})

test('the notice never closes itself while something is compressing', () => {
  assert.equal(closeDelay(summarize([item('a', 'compressing')]), 0), null)
  assert.equal(closeDelay(summarize([item('a', 'waiting')]), 0), null)
})

test('it stays long enough to read, longer when there is something to decide', () => {
  const done = closeDelay(summarize([saved('a', 500)]), 0)
  const failed = closeDelay(summarize([item('a', 'failed')]), 0)
  assert.equal(done, 8000)
  assert.equal(failed, 30000)
  assert.equal(closeDelay(summarize([]), 2), 8000)
  assert.equal(closeDelay({ state: 'stopped' }, 0), 0)
})

test('it closes even when no media ever arrives', () => {
  assert.equal(closeDelay(summarize([]), 0), 15000)
})
