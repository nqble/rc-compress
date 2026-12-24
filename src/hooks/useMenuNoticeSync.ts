import { useEffect } from 'react'
import { subscribeKey } from 'valtio/utils'

import { settingsStore } from '@/stores/settingsStore'
import { setMenuNoticeEnabled } from '@/tauri/commands/menuNotice'

/**
 * Tells the backend whether to show the notice of a right-click menu action (Settings -> Right-click Menu): in
 * the main window, & in the notice's own, which may load first in an app the menu started
 */
export function useMenuNoticeSync() {
  useEffect(() => {
    const apply = () => {
      setMenuNoticeEnabled(settingsStore.menuNoticeEnabled).catch(() => {})
    }
    apply()
    return subscribeKey(settingsStore, 'menuNoticeEnabled', apply)
  }, [])
}
