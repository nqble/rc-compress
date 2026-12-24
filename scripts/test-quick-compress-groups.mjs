// Tests for the user's Quick Compress groups (src/utils/quickCompressGroups.ts): which group a file
// falls under, how typed extensions are read, and which stored groups are kept.
// Run with: pnpm test:quick-compress-groups
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import ts from 'typescript'

const source = readFileSync(
  new URL('../src/utils/quickCompressGroups.ts', import.meta.url),
  'utf8',
)
const { outputText } = ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.ESNext },
})
const groupsModule = await import(
  `data:text/javascript;base64,${Buffer.from(outputText).toString('base64')}`
)
const {
  addFileTypes,
  extensionOf,
  findQuickCompressGroup,
  readQuickCompressGroups,
} = groupsModule

const screenRecordings = {
  id: 'a',
  name: 'Screen recordings',
  mediaType: 'video',
  extensions: ['mov', 'mkv'],
  presetId: 'small',
}
const allVideos = {
  id: 'b',
  name: 'All videos',
  mediaType: 'video',
  extensions: ['mov', 'mp4'],
  presetId: 'other',
}
const podcasts = {
  id: 'c',
  name: 'MP3',
  mediaType: 'audio',
  extensions: ['mp3'],
  presetId: 'podcast',
}

test('the first group holding the file type wins, in the user order', () => {
  const groups = [screenRecordings, allVideos, podcasts]
  assert.equal(
    findQuickCompressGroup(groups, 'C:\\clips\\a.MOV', 'video'),
    screenRecordings,
  )
  assert.equal(
    findQuickCompressGroup(groups, '/home/me/b.mp4', 'video'),
    allVideos,
  )
  assert.equal(
    findQuickCompressGroup(groups, 'C:\\talk.mp3', 'audio'),
    podcasts,
  )
})

test('no group, or a group of another kind of media, falls back to the built-in preset', () => {
  const groups = [screenRecordings, podcasts]
  assert.equal(
    findQuickCompressGroup(groups, 'C:\\photo.png', 'image'),
    undefined,
  )
  // An mp3 compressed as a video (it is not, but a group must match the kind too)
  assert.equal(
    findQuickCompressGroup(groups, 'C:\\talk.mp3', 'video'),
    undefined,
  )
  assert.equal(findQuickCompressGroup([], 'C:\\a.mov', 'video'), undefined)
})

test('a file type is read from the name, not the folders', () => {
  assert.equal(extensionOf('C:\\my.folder\\video'), '')
  assert.equal(extensionOf('/home/me/.hidden'), '')
  assert.equal(extensionOf('C:\\a.b.WebM'), 'webm')
})

test('stored groups that are not valid are dropped', () => {
  assert.deepEqual(readQuickCompressGroups('nope'), [])
  assert.deepEqual(
    readQuickCompressGroups([
      screenRecordings,
      { ...podcasts, mediaType: 'pdf' },
      { ...allVideos, extensions: 'mp4' },
      null,
    ]),
    [screenRecordings],
  )
})

const typesByKind = {
  video: ['mov', 'mkv', 'mp4', 'gif'],
  image: ['png', 'gif'],
  audio: ['mp3'],
}
let nextId = 0
const newId = () => `new-${nextId++}`

test('added file types need no kind: it is worked out from the types', () => {
  const { groups, unknown } = addFileTypes(
    [],
    '.MOV, mkv;mov  *.mkv',
    typesByKind,
    newId,
  )
  assert.deepEqual(unknown, [])
  assert.equal(groups.length, 1)
  assert.equal(groups[0].mediaType, 'video')
  assert.deepEqual(groups[0].extensions, ['mov', 'mkv'])
})

test('types of several kinds make one entry each, as a preset is for one kind', () => {
  const { groups } = addFileTypes([], 'mov mp3', typesByKind, newId)
  assert.deepEqual(
    groups.map(({ mediaType, extensions }) => [mediaType, extensions]),
    [
      ['video', ['mov']],
      ['audio', ['mp3']],
    ],
  )
  assert.notEqual(groups[0].id, groups[1].id)
})

test('a type that is an image and a video (GIF) counts as an image', () => {
  const { groups } = addFileTypes([], 'gif', typesByKind, newId)
  assert.deepEqual(
    groups.map(({ mediaType }) => mediaType),
    ['image'],
  )
})

test('a type added again moves to the new entry, and an entry left empty goes', () => {
  const { groups } = addFileTypes(
    [screenRecordings, podcasts],
    'mkv mp3',
    typesByKind,
    newId,
  )
  assert.deepEqual(
    groups.map(({ extensions }) => extensions),
    [['mov'], ['mkv'], ['mp3']],
  )
  // The user's older group keeps its name and preset
  assert.equal(groups[0].name, 'Screen recordings')
  assert.equal(groups[0].presetId, 'small')
})

test('types that can not be compressed are named, and change nothing', () => {
  const before = [podcasts]
  const { groups, unknown } = addFileTypes(
    before,
    'txt, .zip',
    typesByKind,
    newId,
  )
  assert.deepEqual(unknown, ['txt', 'zip'])
  assert.deepEqual(groups, before)
})
