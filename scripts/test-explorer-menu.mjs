// Checks that the installer's right-click menu (src-tauri/windows/hooks.nsh) launches the
// app with the options the app reads (src-tauri/src/sys/explorer_menu.rs), and that the installer
// is set to use it. Run with: pnpm test:explorer-menu
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'

const read = (path) =>
  readFileSync(new URL(`../${path}`, import.meta.url), 'utf8')

const menu = read('src-tauri/windows/hooks.nsh')
const rust =
  read('src-tauri/src/sys/explorer_menu.rs') +
  read('src-tauri/src/sys/fit_size_setting.rs')

test('every option the menu passes is one the app reads', () => {
  const options = [...menu.matchAll(/\.exe" (--[a-z-]+=?)/g)].map(
    (match) => match[1],
  )
  assert.ok(options.length > 0, 'the menu passes no option')
  for (const option of options) {
    assert.ok(
      rust.includes(`"${option}"`),
      `${option} is not read by explorer_menu.rs or fit_size_setting.rs`,
    )
  }
})

test('the menu is installed on files and folders, and the uninstaller removes both', () => {
  assert.match(
    menu,
    /!macro RC_MENU_ENTRIES KEY[\s\S]*WriteRegStr HKCU "\$\{KEY\}"/,
  )
  for (const key of ['RC_MENU_KEY', 'RC_FOLDER_MENU_KEY']) {
    assert.match(
      menu,
      new RegExp(
        `!macro RC_MENU_INSTALL[\\s\\S]*!insertmacro RC_MENU_ENTRIES "\\$\\{${key}\\}"`,
      ),
    )
    assert.match(
      menu,
      new RegExp(
        `!macro RC_MENU_UNINSTALL[\\s\\S]*DeleteRegKey HKCU "\\$\\{${key}\\}"`,
      ),
    )
  }
  assert.match(
    menu,
    /RC_FOLDER_MENU_KEY "Software\\Classes\\Directory\\shell\\rc-compress"/,
  )
})

test('the install and uninstall hooks run the menu steps', () => {
  assert.match(
    menu,
    /!macro NSIS_HOOK_POSTINSTALL\n\s*!insertmacro RC_MENU_INSTALL/,
  )
  assert.match(
    menu,
    /!macro NSIS_HOOK_PREUNINSTALL\n\s*!insertmacro RC_MENU_UNINSTALL/,
  )
})

test('the installer is set to use the menu hooks', () => {
  const config = JSON.parse(read('src-tauri/tauri.conf.json'))
  assert.equal(config.bundle.windows.nsis.installerHooks, 'windows/hooks.nsh')
})

test('an update leaves no item of the earlier menu behind', () => {
  const install = menu.match(/!macro RC_MENU_INSTALL([\s\S]*?)!macroend/)[1]
  for (const key of ['RC_MENU_KEY', 'RC_FOLDER_MENU_KEY']) {
    const deleted = install.indexOf(`DeleteRegKey HKCU "\${${key}}"`)
    const written = install.indexOf(`RC_MENU_ENTRIES "\${${key}}"`)
    assert.ok(deleted !== -1, `${key} is not cleared first`)
    assert.ok(deleted < written, `${key} is cleared after it is written`)
  }
})

test('the menu says what each item does, in few words', () => {
  const names = [...menu.matchAll(/"MUIVerb" "([^"]+)"/g)].map((m) => m[1])
  assert.deepEqual(
    names.filter((name) => !/^\d+%$/.test(name)),
    [
      'rc-compress',
      'Quick Compress',
      'Make smaller by',
      'Fit to',
      '20 MB (Discord)',
      '25 MB (email)',
      '$R0',
      'Other size...',
      'Remove metadata',
      'Open in app...',
    ],
  )
})

test("the installer & the app name the user's size in the same key", () => {
  const app = read('src-tauri/src/win/explorer_fit_size.rs')
  const [, key] = app.match(/FIT_SIZE_ITEM: &str = r"([^"]+)"/)
  assert.ok(menu.includes(`"\${KEY}\\${key}" "MUIVerb" "$R0"`), key)
})
