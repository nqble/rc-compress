// Whether a right-click menu action shows its notice (Settings -> Right-click Menu, see `menu_notice.rs`)
import { settingsStore } from '@/stores/settingsStore'
import { hasTray } from '@/utils/tray'

/** Linux has no tray icon to show the progress instead, so its notice is always on */
export const hasMenuNoticeSwitch = hasTray

export function isMenuNoticeOn() {
  return !hasMenuNoticeSwitch || settingsStore.menuNoticeEnabled
}
