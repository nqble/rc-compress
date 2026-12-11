// Checks that rc-compress's second name for the command line (`EXTRA_COMMAND` in
// src-tauri/src/sys/cli_install.rs) is the one the Windows installer and the Linux package scripts
// install and remove. Run with: pnpm test:cli-command-name
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const read = (path) =>
  readFileSync(new URL(`../${path}`, import.meta.url), 'utf8')

const rustSource = read('src-tauri/src/sys/cli_install.rs')
const name = rustSource.match(/const EXTRA_COMMAND: &str = "([^"]+)";/)?.[1]

test('the second command name is rc-compress', () => {
  assert.equal(name, 'rc-compress')
})

test('the Windows installer copies and deletes it', () => {
  const hooks = read('src-tauri/windows/hooks.nsh')
  assert.ok(hooks.includes(`"$INSTDIR\\bin\\${name}.exe"`))
  assert.ok(hooks.includes(`Delete "$INSTDIR\\bin\\${name}.exe"`))
})

test('the Linux package links and removes it', () => {
  assert.ok(read('src-tauri/linux/postinst.sh').includes(`/usr/bin/${name}`))
  assert.ok(read('src-tauri/linux/prerm.sh').includes(`/usr/bin/${name}`))
})
