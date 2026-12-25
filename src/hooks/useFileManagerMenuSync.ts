import { useEffect } from 'react'
import { subscribe } from 'valtio'

import { settingsStore } from '@/stores/settingsStore'
import { setFileManagerMenuEnabled } from '@/tauri/commands/fileManagerMenu'

/**
 * Keeps rc-compress's entries in the file manager's menu as Settings -> Right-click Menu has them: at each
 * start, so they follow the app when it is moved, & when a setting changes. That is the switch (macOS & Linux;
 * on Windows the installer adds the entries) and the name of the user's size of "Fit to" (every system).
 */
export function useFileManagerMenuSync() {
  useEffect(() => {
    let lastSent = ''
    const apply = () => {
      const { fileManagerMenuEnabled, quickCompressFitSizeInMB } = settingsStore
      const toSend = `${fileManagerMenuEnabled} ${quickCompressFitSizeInMB}`
      if (toSend === lastSent) return
      lastSent = toSend
      setFileManagerMenuEnabled(
        fileManagerMenuEnabled,
        quickCompressFitSizeInMB,
      ).catch(() => {})
    }
    apply()
    return subscribe(settingsStore, apply)
  }, [])
}
