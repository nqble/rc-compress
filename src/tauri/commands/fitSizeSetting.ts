import { core } from '@tauri-apps/api'

/** Must match `CHANGE_FIT_SIZE_EVENT` in `fit_size_setting.rs` */
export const CHANGE_FIT_SIZE_EVENT = 'change-fit-size'

/** Whether "Fit to > Other size…" in the right-click menu asked for its setting; true once */
export function takeFitSizeRequest() {
  return core.invoke<boolean>('take_fit_size_request')
}
