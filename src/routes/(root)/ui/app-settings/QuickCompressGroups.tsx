// The user's own presets for some file types (Settings -> Right-click Menu -> Quick Compress), which win over the
// preset of the file's kind. How they are kept and matched is in `utils/quickCompressGroups.ts`.
import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useSnapshot } from 'valtio'

import Button from '@/components/Button'
import Icon from '@/components/Icon'
import TextInput from '@/components/TextInput'
import { settingsStore } from '@/stores/settingsStore'
import { inputExtensions } from '@/types/compression'
import {
  addFileTypes,
  type QuickCompressGroup,
} from '@/utils/quickCompressGroups'
import PresetChoiceSelect from './PresetChoiceSelect'
import { SettingsRow } from './SettingsLayout'

/** ".mov, .mkv" */
function typeList(extensions: readonly string[]) {
  return extensions.map((extension) => `.${extension}`).join(', ')
}

function FileTypeChips({ extensions }: { extensions: readonly string[] }) {
  return (
    <span className="flex flex-wrap gap-1.5">
      {extensions.map((extension) => (
        <span
          key={extension}
          className="rounded-md bg-zinc-200 px-2 py-0.5 text-xs dark:bg-zinc-700"
        >
          .{extension}
        </span>
      ))}
    </span>
  )
}

/** Some file types, their preset, and ✕ */
function FileTypesRow({ group }: { group: QuickCompressGroup }) {
  const { t } = useTranslation()
  const name = typeList(group.extensions)

  const choosePreset = (presetId: string) => {
    settingsStore.quickCompressGroups = settingsStore.quickCompressGroups.map(
      (other) => (other.id === group.id ? { ...other, presetId } : other),
    )
  }
  const remove = () => {
    settingsStore.quickCompressGroups =
      settingsStore.quickCompressGroups.filter((other) => other.id !== group.id)
  }

  return (
    <SettingsRow title={<FileTypeChips extensions={group.extensions} />}>
      <div className="flex items-center gap-2">
        <PresetChoiceSelect
          aria-label={t('settings.rightClickMenu.groups.preset', { name })}
          mediaType={group.mediaType}
          value={group.presetId}
          onChange={choosePreset}
          className="w-[220px]"
          classNames={{ popoverContent: 'settings-dialog' }}
        />
        <Button
          isIconOnly
          size="sm"
          aria-label={t('settings.rightClickMenu.groups.removeNamed', { name })}
          onPress={remove}
        >
          <Icon name="cross" size={18} />
        </Button>
      </div>
    </SettingsRow>
  )
}

/** The field for the types, in place of the button until they are added */
function FileTypesField({ onAdded }: { onAdded: () => void }) {
  const { t } = useTranslation()
  const [text, setText] = useState('')
  const [unknown, setUnknown] = useState<string[]>([])

  const add = () => {
    const result = addFileTypes(
      settingsStore.quickCompressGroups,
      text,
      inputExtensions,
      () => crypto.randomUUID(),
    )
    settingsStore.quickCompressGroups = result.groups
    if (result.unknown.length === 0) {
      onAdded()
      return
    }
    // The others were added; these stay to be corrected
    setUnknown(result.unknown)
    setText(result.unknown.join(', '))
  }

  return (
    <form
      className="flex items-start gap-2"
      onSubmit={(evt) => {
        evt.preventDefault()
        add()
      }}
    >
      <TextInput
        autoFocus
        className="flex-1"
        aria-label={t('settings.rightClickMenu.groups.fileTypes')}
        placeholder={t('settings.rightClickMenu.groups.fileTypesPlaceholder')}
        value={text}
        onValueChange={(value) => {
          setText(value)
          setUnknown([])
        }}
        isInvalid={unknown.length > 0}
        errorMessage={t('settings.rightClickMenu.groups.unknown', {
          types: typeList(unknown),
        })}
      />
      <Button type="submit">{t('settings.rightClickMenu.groups.add')}</Button>
    </form>
  )
}

function QuickCompressGroups() {
  const { t } = useTranslation()
  const { quickCompressGroups } = useSnapshot(settingsStore)
  const [isAdding, setIsAdding] = useState(false)
  // One without types, which an earlier version could leave, does nothing
  const groups = quickCompressGroups.filter(
    (group) => group.extensions.length > 0,
  )

  return (
    <>
      {groups.map((group) => (
        <FileTypesRow key={group.id} group={group as QuickCompressGroup} />
      ))}
      {isAdding ? (
        <div className="py-4">
          <FileTypesField onAdded={() => setIsAdding(false)} />
        </div>
      ) : (
        <SettingsRow
          settingId="quickCompressGroups"
          title={
            <Button size="sm" onPress={() => setIsAdding(true)}>
              {t('settings.rightClickMenu.groups.addTypes')}
            </Button>
          }
        />
      )}
    </>
  )
}

export default QuickCompressGroups
