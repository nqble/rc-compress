// Settings of the file manager's right-click menu: Windows Explorer's (added by the installer, see
// `src-tauri/windows/hooks.nsh`), Finder's Quick Actions on macOS and the Linux file managers'
// (added by the app, with the switch here, see `file_manager_menu.rs`); the actions themselves are
// in `explorer_menu.rs`
import { SelectItem } from '@heroui/react'
import { Trans, useTranslation } from 'react-i18next'
import { useSnapshot } from 'valtio'

import Button from '@/components/Button'
import InfoTooltip from '@/components/InfoTooltip'
import NumberInput from '@/components/NumberInput'
import Select from '@/components/Select'
import SettingLink from '@/components/SettingLink'
import Switch from '@/components/Switch'
import { presetsStore } from '@/stores/presetsStore'
import { showSettings } from '@/stores/settingsDialogStore'
import { settingsStore } from '@/stores/settingsStore'
import type { PresetMediaType } from '@/types/preset'
import {
  fileManagerMenuContext,
  hasFileManagerMenuSwitch,
} from '@/utils/fileManagerMenu'
import { getPlatform } from '@/utils/fs'
import { hasMenuNoticeSwitch } from '@/utils/menuNoticeSetting'
import { isPdfLevel, PDF_LEVELS } from '@/utils/pdfLevels'
import {
  getPresetOutput,
  type PresetsState,
  QUICK_COMPRESS_PRESET_SETTINGS,
  resolvePresetChoice,
  savesAutomatically,
} from '@/utils/presetOutput'
import {
  MAX_TARGET_SIZE_IN_MB,
  MIN_TARGET_SIZE_IN_MB,
} from '@/utils/targetSize'
import PresetChoiceSelect from './PresetChoiceSelect'
import QuickCompressGroups from './QuickCompressGroups'
import { SettingsRow, SettingsSection } from './SettingsLayout'

const { isMacOS, isWindows } = getPlatform()

const MEDIA_TYPES: PresetMediaType[] = ['video', 'image', 'audio']

const SETTING_IDS = {
  video: 'quickCompressVideoPreset',
  image: 'quickCompressImagePreset',
  audio: 'quickCompressAudioPreset',
} as const satisfies Record<PresetMediaType, string>

/** Picks the preset "Quick Compress" uses for one type of media (Default unless chosen) */
function QuickCompressPresetSelect({
  mediaType,
}: {
  mediaType: PresetMediaType
}) {
  const { t } = useTranslation()
  const settings = useSnapshot(settingsStore)
  const settingKey = QUICK_COMPRESS_PRESET_SETTINGS[mediaType]

  return (
    <PresetChoiceSelect
      aria-label={t(`settings.rightClickMenu.groups.kind_${mediaType}`)}
      mediaType={mediaType}
      value={settings[settingKey]}
      onChange={(choice) => {
        settingsStore[settingKey] = choice
      }}
      className="w-[220px]"
      classNames={{ popoverContent: 'settings-dialog' }}
    />
  )
}

/**
 * Whether the Quick Compress preset of this kind of media saves without asking where: nothing can
 * ask, so its files would wait in the queue to be saved by hand
 */
function usePresetSaves(mediaType: PresetMediaType) {
  const settings = useSnapshot(settingsStore)
  const presetsState = useSnapshot(presetsStore) as PresetsState
  const choice = settings[QUICK_COMPRESS_PRESET_SETTINGS[mediaType]]
  const presetId = resolvePresetChoice(choice, mediaType, presetsState)
  const output = getPresetOutput(presetId, {
    presets: presetsState.presets,
    settings: settings as typeof settingsStore,
  })
  return savesAutomatically(output)
}

/** One kind of media's preset, with a warning when it asks where to save */
function QuickCompressPresetRow({ mediaType }: { mediaType: PresetMediaType }) {
  const { t } = useTranslation()
  const saves = usePresetSaves(mediaType)

  return (
    <SettingsRow
      settingId={SETTING_IDS[mediaType]}
      title={t(`settings.rightClickMenu.groups.kind_${mediaType}`)}
    >
      <div className="flex items-center gap-2">
        <InfoTooltip
          variant="warning"
          content={
            !saves && (
              <Trans
                i18nKey="settings.rightClickMenu.quickCompress.needsSaveLocation"
                components={{
                  setting: (
                    <SettingLink target={{ settingId: 'saveLocation' }} />
                  ),
                }}
              />
            )
          }
        />
        <QuickCompressPresetSelect mediaType={mediaType} />
      </div>
    </SettingsRow>
  )
}

/** The level Quick Compress makes PDFs at (see `utils/pdfLevels.ts`) */
function PdfLevelRow() {
  const { t } = useTranslation()
  const { quickCompressPdfLevel } = useSnapshot(settingsStore)

  return (
    <SettingsRow
      settingId="quickCompressPdfLevel"
      title={t('settings.rightClickMenu.pdf.title')}
      description={t('settings.rightClickMenu.pdf.description')}
    >
      <Select
        aria-label={t('settings.rightClickMenu.pdf.title')}
        selectedKeys={[quickCompressPdfLevel]}
        disallowEmptySelection
        onSelectionChange={(keys) => {
          const [key] = Array.from(keys)
          if (isPdfLevel(key)) settingsStore.quickCompressPdfLevel = key
        }}
        className="w-[220px]"
        classNames={{ popoverContent: 'settings-dialog' }}
      >
        {/* The box shows the level's name only; what it's for is in the list, under it: "Medium (most documents)"
            didn't fit the box in most languages */}
        {PDF_LEVELS.map((level) => (
          <SelectItem
            key={level}
            description={t('settings.rightClickMenu.pdf.levelHint', {
              context: level,
            })}
          >
            {t('settings.rightClickMenu.pdf.level', { context: level })}
          </SelectItem>
        ))}
      </Select>
    </SettingsRow>
  )
}

/** The preset per kind of file, then the user's own for some file types, which win over those */
function QuickCompress() {
  const { t } = useTranslation()

  return (
    <SettingsSection
      title={t('settings.rightClickMenu.quickCompress.title')}
      description={t('settings.rightClickMenu.quickCompress.description')}
    >
      {MEDIA_TYPES.map((mediaType) => (
        <QuickCompressPresetRow key={mediaType} mediaType={mediaType} />
      ))}
      <PdfLevelRow />
      <QuickCompressGroups />
    </SettingsSection>
  )
}

/** "Fit to" the user's size: the size it fits within, in MB */
function FitSize() {
  const { t } = useTranslation()
  const { quickCompressFitSizeInMB } = useSnapshot(settingsStore)

  return (
    <SettingsSection title={t('settings.rightClickMenu.fitSize.title')}>
      <SettingsRow
        settingId="quickCompressFitSize"
        title={t('settings.rightClickMenu.fitSize.yourSize')}
        description={t('settings.rightClickMenu.fitSize.description')}
      >
        <NumberInput
          aria-label={t('settings.rightClickMenu.fitSize.yourSize')}
          value={quickCompressFitSizeInMB}
          minValue={MIN_TARGET_SIZE_IN_MB}
          maxValue={MAX_TARGET_SIZE_IN_MB}
          endContent={<span className="text-sm text-gray-500">MB</span>}
          onValueChange={(value) => {
            if (value > 0) settingsStore.quickCompressFitSizeInMB = value
          }}
          className="w-[140px]"
        />
      </SettingsRow>
    </SettingsSection>
  )
}

/** The switch that adds or removes rc-compress's entries in the file manager's menu (macOS & Linux) */
function FileManagerMenu() {
  const { t } = useTranslation()
  const { fileManagerMenuEnabled } = useSnapshot(settingsStore)
  const context = fileManagerMenuContext
  const title = t('settings.rightClickMenu.fileManagerMenu.title', { context })

  return (
    <SettingsSection
      title={t('settings.rightClickMenu.fileManagerMenu.section', { context })}
    >
      <SettingsRow
        settingId="fileManagerMenu"
        title={title}
        description={t('settings.rightClickMenu.fileManagerMenu.description', {
          context,
        })}
      >
        <Switch
          aria-label={title}
          isSelected={fileManagerMenuEnabled}
          onValueChange={(isSelected) => {
            settingsStore.fileManagerMenuEnabled = isSelected
          }}
        />
      </SettingsRow>
      {isMacOS && fileManagerMenuEnabled && <FinderSteps />}
    </SettingsSection>
  )
}

/** macOS leaves new Quick Actions turned off: how to tick them */
function FinderSteps() {
  const { t } = useTranslation()
  const strong = <strong className="font-semibold" />

  return (
    <div className="pt-4">
      <div className="rounded-xl border border-zinc-300 p-4 dark:border-zinc-700">
        <p className="mb-2 text-sm font-semibold">
          {t('settings.rightClickMenu.fileManagerMenu.stepsTitle')}
        </p>
        <ol className="list-decimal space-y-1.5 pl-5 text-sm">
          <li>{t('settings.rightClickMenu.fileManagerMenu.step1')}</li>
          <li>
            <Trans
              i18nKey="settings.rightClickMenu.fileManagerMenu.step2"
              components={{ strong }}
            />
          </li>
          <li>{t('settings.rightClickMenu.fileManagerMenu.step3')}</li>
        </ol>
      </div>
      <p className="mt-3 text-xs text-zinc-500 dark:text-zinc-400">
        {t('settings.rightClickMenu.fileManagerMenu.cleanUp')}
      </p>
    </div>
  )
}

/** Where Explorer shows the menu: Windows 11 keeps it one step away */
function WhereItIs() {
  return (
    <p className="mb-8 text-sm text-zinc-500 dark:text-zinc-400">
      <Trans
        i18nKey="settings.rightClickMenu.where"
        components={{
          strong: <strong className="font-semibold text-foreground" />,
        }}
      />
    </p>
  )
}

/** Where copies go, in words (Settings -> Output): "Next to the original, as “name (compressed)”." */
function useCopiesText() {
  const { t } = useTranslation()
  const { saveLocation, saveFolder, outputFileNameTemplate } =
    useSnapshot(settingsStore)
  const sampleName = t('settings.rightClickMenu.afterClick.sampleName')
  const name = (outputFileNameTemplate || '{name}').replaceAll(
    '{name}',
    sampleName,
  )
  if (saveLocation === 'sameFolder') {
    return t('settings.rightClickMenu.afterClick.copiesSameFolder', { name })
  }
  if (saveLocation === 'fixedFolder' && saveFolder) {
    return t('settings.rightClickMenu.afterClick.copiesFixedFolder', {
      folder: saveFolder,
      name,
    })
  }
  return t('settings.output.saving.location.option_ask')
}

function AfterClick() {
  const { t } = useTranslation()
  const { menuNoticeEnabled } = useSnapshot(settingsStore)
  const copiesText = useCopiesText()
  const noticeTitle = t('settings.rightClickMenu.afterClick.notice')

  return (
    <SettingsSection title={t('settings.rightClickMenu.afterClick.title')}>
      {hasMenuNoticeSwitch && (
        <SettingsRow
          settingId="menuNotice"
          title={noticeTitle}
          description={t(
            'settings.rightClickMenu.afterClick.noticeDescription',
          )}
        >
          <Switch
            aria-label={noticeTitle}
            isSelected={menuNoticeEnabled}
            onValueChange={(isSelected) => {
              settingsStore.menuNoticeEnabled = isSelected
            }}
          />
        </SettingsRow>
      )}
      <SettingsRow
        title={t('settings.rightClickMenu.afterClick.copies')}
        description={copiesText}
      >
        <Button
          size="sm"
          onPress={() => showSettings({ settingId: 'saveLocation' })}
        >
          {t('settings.output.saving.folder.change')}
        </Button>
      </SettingsRow>
    </SettingsSection>
  )
}

function RightClickMenu() {
  return (
    <>
      {isWindows && <WhereItIs />}
      {hasFileManagerMenuSwitch && <FileManagerMenu />}
      <QuickCompress />
      <FitSize />
      <AfterClick />
    </>
  )
}

export default RightClickMenu
