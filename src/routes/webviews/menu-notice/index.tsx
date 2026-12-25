// The brief notice a right-click menu launch shows (see `menu_notice.rs`): how far its files are, then how it went.
// It closes itself a few seconds later. The files are compressed meanwhile by another window of the app. What it says
// is worked out in `utils/menuNotice.ts`.
import { createFileRoute } from '@tanstack/react-router'
import { event } from '@tauri-apps/api'
import type { TFunction } from 'i18next'
import { type ReactNode, useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'

import Button from '@/components/Button'
import Icon from '@/components/Icon'
import Progress from '@/components/Progress'
import { useDropQueue } from '@/hooks/useDropQueue'
import {
  cancelQuickCompress,
  retryDropQueueItem,
} from '@/tauri/commands/dropQueue'
import { showItemInFileManager } from '@/tauri/commands/fs'
import {
  closeMenuNotice,
  fitMenuNotice,
  getMenuNoticeEarlierIds,
  hideMenuNotice,
  openMainWindowFromNotice,
  takeSkippedNote,
} from '@/tauri/commands/menuNotice'
import { formatBytes } from '@/utils/fs'
import {
  closeDelay,
  type NoticeSummary,
  noticeItems,
  summarize,
} from '@/utils/menuNotice'
import { isMenuNoticeOn } from '@/utils/menuNoticeSetting'

export const Route = createFileRoute('/webviews/menu-notice/')({
  component: MenuNotice,
})

/** Must match `NOTHING_TO_COMPRESS_EVENT` in explorer_menu.rs */
const NOTHING_TO_COMPRESS_EVENT = 'nothing-to-compress'

/** How many of the chosen files can't be compressed, once the backend says (0 until then) */
function useSkippedCount() {
  const [skipped, setSkipped] = useState(0)
  useEffect(() => {
    const take = () => {
      // Turned off: this window is about to close, & the tray's panel says so instead
      if (!isMenuNoticeOn()) return
      takeSkippedNote()
        .then((count) => {
          if (count > 0) setSkipped(count)
        })
        .catch(() => {})
    }
    take()
    const unlisten = event.listen(NOTHING_TO_COMPRESS_EVENT, take)
    return () => {
      unlisten.then((stop) => stop())
    }
  }, [])
  return skipped
}

/** The queue's media that was done before the notice opened, `null` until the backend says */
function useEarlierIds() {
  const [earlierIds, setEarlierIds] = useState<string[] | null>(null)
  useEffect(() => {
    getMenuNoticeEarlierIds()
      .then(setEarlierIds)
      .catch(() => setEarlierIds([]))
  }, [])
  return earlierIds
}

/** Closes the notice after `delay` milliseconds, or not yet when it is `null` (see `closeDelay`) */
function useCloseAfter(delay: number | null) {
  useEffect(() => {
    if (delay === null) return
    // Again if it stays open: it isn't closed while another launch's files are being read
    const timer = setInterval(
      () => {
        closeMenuNotice().catch(() => {})
      },
      Math.max(delay, 100),
    )
    return () => clearInterval(timer)
  }, [delay])
}

/** Keeps the window as tall as the notice, & shows it once it is `isReady` */
function useFittedWindow(isReady: boolean) {
  const ref = useRef<HTMLElement>(null)
  const isShown = useRef(false)
  useEffect(() => {
    const element = ref.current
    if (!element || !isReady) return
    const fit = () => {
      fitMenuNotice(element.offsetHeight, !isShown.current).catch(() => {})
      isShown.current = true
    }
    // At once, as nothing is observed while the window is still hidden
    fit()
    const observer = new ResizeObserver(fit)
    observer.observe(element)
    return () => observer.disconnect()
  }, [isReady])
  return ref
}

type NoticeContent = {
  title: string
  detail?: string
  isError?: boolean
  progress?: number
  buttons?: ReactNode
}

function ShowInFolder({ path }: { path: string | null }) {
  const { t } = useTranslation()
  if (!path) return null
  return (
    <Button
      size="sm"
      color="primary"
      variant="solid"
      onPress={() => {
        showItemInFileManager(path).catch(() => {})
        closeMenuNotice().catch(() => {})
      }}
    >
      {t('menuNotice.showInFolder')}
    </Button>
  )
}

function OpenApp() {
  const { t } = useTranslation()
  return (
    <Button
      size="sm"
      onPress={() => {
        openMainWindowFromNotice().catch(() => {})
      }}
    >
      {t('dropZone.openApp')}
    </Button>
  )
}

/** Compresses the files again, as an MP3 with `convertTo` */
function RetryButton({
  ids,
  label,
  convertTo,
}: {
  ids: string[]
  label: string
  convertTo?: 'mp3'
}) {
  return (
    <Button
      size="sm"
      color="primary"
      variant="solid"
      onPress={() => {
        for (const id of ids) retryDropQueueItem(id, convertTo).catch(() => {})
      }}
    >
      {label}
    </Button>
  )
}

function compressingContent(
  t: TFunction,
  summary: Extract<NoticeSummary, { state: 'compressing' }>,
): NoticeContent {
  const { name, position, total, progress } = summary
  return {
    title:
      total === 1
        ? t('menuNotice.compressing')
        : t('queue.summary.compressing', { position, total }),
    detail: `${name}, ${progress}%`,
    progress,
    buttons: (
      <>
        <Button
          size="sm"
          onPress={() => {
            cancelQuickCompress().catch(() => {})
          }}
        >
          {t('queue.stop')}
        </Button>
        <OpenApp />
      </>
    ),
  }
}

function savedContent(
  t: TFunction,
  summary: Extract<NoticeSummary, { state: 'saved' }>,
): NoticeContent {
  const { count, originalSize, outputSize, percentSmaller } = summary
  const buttons = <ShowInFolder path={summary.savedPath} />
  if (summary.isMetadataOnly) {
    return {
      title: t('presets.summary.metadataRemoved'),
      detail: t('menuNotice.keepsMetadata'),
      buttons,
    }
  }
  return {
    title:
      percentSmaller > 0
        ? t('menuNotice.filesAndSize', {
            files: t('menuNotice.files', { count }),
            size: t('queue.status.smaller', { value: percentSmaller }),
          })
        : t('menuNotice.done', { count }),
    detail: `${formatBytes(originalSize)} → ${formatBytes(outputSize)}`,
    buttons,
  }
}

function failedContent(
  t: TFunction,
  summary: Extract<NoticeSummary, { state: 'failed' }>,
  isWhyShown: boolean,
  showWhy: () => void,
): NoticeContent {
  const { count, name, message, error } = summary
  const why = [message, error].filter(Boolean).join(' ')
  return {
    title:
      count === 1
        ? t('menuNotice.failedNamed', { name })
        : t('menuNotice.failed', { count }),
    detail: isWhyShown ? why : t('menuNotice.unchanged'),
    isError: true,
    buttons: (
      <>
        {!isWhyShown && why && (
          <Button size="sm" onPress={showWhy}>
            {t('menuNotice.seeWhy')}
          </Button>
        )}
        <RetryButton ids={summary.ids} label={t('queue.tryAgain')} />
      </>
    ),
  }
}

function useNoticeContent(
  summary: NoticeSummary,
  skipped: number,
): NoticeContent {
  const { t } = useTranslation()
  const [isWhyShown, setIsWhyShown] = useState(false)
  switch (summary.state) {
    case 'compressing':
      return compressingContent(t, summary)
    case 'saved':
      return savedContent(t, summary)
    case 'partly':
      return {
        title: t('menuNotice.partly', {
          saved: summary.saved,
          notSaved: summary.notSaved,
        }),
        detail: summary.isTooSmall
          ? t('menuNotice.noSmaller', { name: summary.name })
          : t('menuNotice.failedNamed', { name: summary.name }),
        buttons: <ShowInFolder path={summary.savedPath} />,
      }
    case 'notSmaller':
      return {
        title: t('menuNotice.noSmaller', { name: summary.name }),
        detail: t('menuNotice.unchanged'),
      }
    case 'lossless':
      return {
        title:
          summary.count === 1
            ? t('menuNotice.tooSmallNamed', { name: summary.name })
            : t('menuNotice.tooSmall', { count: summary.count }),
        detail: t('menuNotice.mp3Hint'),
        buttons: (
          <RetryButton
            ids={summary.ids}
            label={t('menuNotice.saveAsMp3')}
            convertTo="mp3"
          />
        ),
      }
    case 'needsSaving':
      return {
        title: summary.name,
        detail: summary.message ?? undefined,
        buttons: <OpenApp />,
      }
    case 'failed':
      return failedContent(t, summary, isWhyShown, () => setIsWhyShown(true))
    default:
      return skipped > 0
        ? {
            title: t('menuNotice.nothing'),
            detail: t('menuNotice.nothingHint'),
          }
        : { title: t('menuNotice.starting') }
  }
}

function MenuNotice() {
  const { t } = useTranslation()
  const queue = useDropQueue()
  const earlierIds = useEarlierIds()
  const summary = summarize(noticeItems(queue, earlierIds ?? []))
  const skipped = useSkippedCount()
  const content = useNoticeContent(summary, skipped)
  // Kept open while the mouse is on it, so it doesn't close under a click
  const [isHovered, setIsHovered] = useState(false)
  const isCompressing = summary.state === 'compressing'
  useCloseAfter(isHovered ? null : closeDelay(summary, skipped))
  const ref = useFittedWindow(earlierIds !== null)

  return (
    <main
      ref={ref}
      className="flex flex-col gap-2.5 bg-white p-3.5 dark:bg-zinc-900"
      onMouseEnter={() => setIsHovered(true)}
      onMouseLeave={() => setIsHovered(false)}
    >
      <div className="flex items-start gap-3">
        <img src="/logo.png" alt="" className="size-8 shrink-0 rounded-lg" />
        <div className="min-w-0 flex-1" aria-live="polite">
          <p
            className={`break-words text-sm font-semibold ${
              content.isError ? 'text-red-700 dark:text-red-400' : ''
            }`}
          >
            {content.title}
          </p>
          {content.detail && (
            <p className="line-clamp-4 break-words text-xs text-zinc-600 dark:text-zinc-400">
              {content.detail}
            </p>
          )}
        </div>
        <Button
          isIconOnly
          size="sm"
          variant="light"
          aria-label={t('common.close')}
          onPress={() => {
            // The files go on: closing could quit the app
            const close = isCompressing ? hideMenuNotice : closeMenuNotice
            close().catch(() => {})
          }}
        >
          <Icon name="cross" size={18} />
        </Button>
      </div>
      {content.progress !== undefined && (
        <Progress
          aria-label={content.title}
          size="sm"
          value={content.progress}
        />
      )}
      {content.buttons && (
        <div className="flex justify-end gap-2">{content.buttons}</div>
      )}
    </main>
  )
}
