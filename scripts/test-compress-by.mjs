// Tests for "Compress by N%" (src/utils/compressBy.ts): the target sizes that make a file N% smaller, and that the
// menu, the app and these sizes agree on the percentages. Run with: pnpm test:compress-by
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import ts from 'typescript'

const read = (path) =>
  readFileSync(new URL(`../${path}`, import.meta.url), 'utf8')
const { outputText } = ts.transpileModule(read('src/utils/compressBy.ts'), {
  compilerOptions: { module: ts.ModuleKind.ESNext },
})
const {
  alreadyFits,
  COMPRESS_BY_PERCENTS,
  FIT_SIZES_IN_MB,
  imageFitSizeInKB,
  imageTargetSizeInKB,
  smallestTarget,
  videoTargetSizeInMB,
} = await import(
  `data:text/javascript;base64,${Buffer.from(outputText).toString('base64')}`
)

test('a video 30% smaller targets 70% of its size, in MB', () => {
  assert.equal(videoTargetSizeInMB(100_000_000, 30), 70)
  assert.equal(videoTargetSizeInMB(7_690_000, 50), 3.84)
})

test('an image 50% smaller targets half its size, in KB', () => {
  assert.equal(imageTargetSizeInKB(2_000_000, 50), 1000)
})

test('tiny files never go below the smallest target size', () => {
  assert.equal(videoTargetSizeInMB(5_000, 90), 0.001)
  assert.equal(imageTargetSizeInKB(20_000, 90), 10)
  const imageTargetSize = read('src/utils/imageTargetSize.ts')
  assert.match(imageTargetSize, /MIN_IMAGE_TARGET_SIZE_IN_KB = 10\b/)
})

// Their target used to be 1 MB, larger than the file: "50% smaller" made a 601 KB MP3 938 KB
test('a video or audio file under 1 MB gets smaller too', () => {
  assert.equal(videoTargetSizeInMB(601_023, 50), 0.3)
  assert.equal(videoTargetSizeInMB(758_727, 20), 0.606)
  for (const percent of COMPRESS_BY_PERCENTS) {
    const bytes = videoTargetSizeInMB(300_000, percent) * 1_000_000
    assert.ok(bytes < 300_000, `${percent}% smaller targets ${bytes} bytes`)
  }
})

test('the smallest size sound can have is a target it reaches', () => {
  assert.ok(smallestTarget(0.0342) >= 0.0342)
  assert.ok(smallestTarget(0.0342) < 0.0365)
})

test('the menu, the app and the sizes offer the same percentages', () => {
  const menu = read('src-tauri/windows/hooks.nsh')
  const menuPercents = [...menu.matchAll(/--compress-by=(\d+)/g)].map((m) =>
    Number(m[1]),
  )
  assert.deepEqual(menuPercents, COMPRESS_BY_PERCENTS)
  const rust = read('src-tauri/src/sys/explorer_menu.rs')
  assert.match(
    rust,
    /COMPRESS_BY_PERCENTS: \[u8; 9\] = \[10, 20, 30, 40, 50, 60, 70, 80, 90\]/,
  )
})

test('fit to size offers the same sizes in the menu, the app and here', () => {
  const menu = read('src-tauri/windows/hooks.nsh')
  const sizes = [...menu.matchAll(/--fit-to=(\d+)/g)].map((m) => Number(m[1]))
  assert.deepEqual(sizes, FIT_SIZES_IN_MB)
  assert.match(menu, /--fit-to=custom/)
  const rust = read('src-tauri/src/sys/explorer_menu.rs')
  assert.match(rust, /FIT_SIZES_IN_MB: \[u16; 3\] = \[8, 10, 25\]/)
})

test('an image fits within a size given in MB, counted in KB', () => {
  assert.equal(imageFitSizeInKB(8), 8000)
  assert.equal(imageFitSizeInKB(0.001), 10)
})

test('Fit to size: a file already within the size skips the target search', () => {
  assert.equal(alreadyFits(5_500_000, 10), true, 'a 5.5 MB video and 10 MB')
  assert.equal(alreadyFits(10_000_000, 10), true, 'exactly the size')
  assert.equal(alreadyFits(10_000_001, 10), false)
  assert.equal(alreadyFits(null, 10), false, 'an unknown size is searched for')
  assert.equal(alreadyFits(0, 10), false)
})

// "Compress by 10%" on a video its preset shrinks a lot: the quality settings' 3 MB fits the 17 MB target, which used
// to be kept, so 10% to 80% all came out as small as Quick Compress
const { planTargetSize } = await import(
  `data:text/javascript;base64,${Buffer.from(
    ts.transpileModule(read('src/utils/targetSize.ts'), {
      compilerOptions: { module: ts.ModuleKind.ESNext },
    }).outputText,
  ).toString('base64')}`
)
const easyVideo = {
  targetSizeInMB: 16.9,
  durationInSeconds: 20,
  dimensions: { width: 1280, height: 720 },
  fps: 30,
  sourceSizeInBytes: 18_800_000,
  sourceDurationInSeconds: 20,
  audioTrackCount: 1,
  audioBitrate: null,
  videoCodec: null,
  qualitySizeInBytes: 2_850_000,
}

test('Fit to size keeps the quality settings when they already fit', () => {
  assert.equal(planTargetSize(easyVideo).fitsAtQuality, true)
})

test('Compress by aims for its size even when the quality settings give less', () => {
  const plan = planTargetSize({ ...easyVideo, shouldReachSize: true })
  assert.equal(plan.fitsAtQuality, false)
  const plannedBytes = ((plan.videoBitrate + plan.audioBitrate) * 1000 * 20) / 8
  assert.ok(plannedBytes > 15_000_000, `plans ${plannedBytes} bytes`)
})

test('the right-click queue asks Compress by, and only it, to reach its size', () => {
  const queue = read('src/routes/webviews/tray/-queue.ts')
  assert.equal(queue.match(/shouldReachTargetSize: true/g)?.length, 1)
  assert.match(
    queue,
    /videoTargetSizeInMB\(sizeInBytes, item\.targetPercent\),\s*shouldReachTargetSize: true/,
  )
  const compression = read('src/routes/(root)/-compression.ts')
  assert.match(
    compression,
    /shouldReachSize: config\.shouldReachTargetSize === true/,
  )
})
