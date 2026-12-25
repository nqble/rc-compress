import { core } from '@tauri-apps/api'

/** Must match `MENU_NOTICE_WINDOW_LABEL` in `menu_notice.rs` */
export const MENU_NOTICE_WINDOW_LABEL = 'menu-notice'

/** Closes the notice; an app a menu launch started then quits, when it has no window or tray icon */
export function closeMenuNotice() {
  return core.invoke<void>('close_menu_notice')
}

/** Shows the main window, with the queue, & closes the notice */
export function openMainWindowFromNotice() {
  return core.invoke<void>('open_main_window_from_notice')
}

/** How many files a menu launch chose that can't be compressed (0 for none), cleared as it is taken */
export function takeSkippedNote() {
  return core.invoke<number>('take_skipped_note')
}

/** Makes the notice as tall as its content (logical pixels); `show` shows it, without taking the keyboard */
export function fitMenuNotice(height: number, show: boolean) {
  return core.invoke<void>('fit_menu_notice', { height, show })
}

/** Hides the notice until it closes, while its files are compressed */
export function hideMenuNotice() {
  return core.invoke<void>('hide_menu_notice')
}

/** The queue's media that was done before the notice opened, which it doesn't show */
export function getMenuNoticeEarlierIds() {
  return core.invoke<string[]>('menu_notice_earlier_ids')
}

/** Whether a right-click menu action shows the notice */
export function setMenuNoticeEnabled(enabled: boolean) {
  return core.invoke<void>('set_menu_notice_enabled', { enabled })
}
