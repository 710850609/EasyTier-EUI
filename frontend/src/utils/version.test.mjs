import test from 'node:test'
import assert from 'node:assert/strict'
import { compareVersion, isNewerVersion } from './version.js'

test('prerelease numeric suffix compares by numeric value', () => {
  assert.equal(compareVersion('3.1.020702-100000', '3.1.020702-99999'), 1)
  assert.equal(compareVersion('3.1.020702-99999', '3.1.020702-100000'), -1)
  assert.equal(compareVersion('3.1.020702-10', '3.1.020702-2'), 1)
  assert.equal(compareVersion('3.1.020702-0010', '3.1.020702-10'), 0)
})

test('stable is newer than prerelease with the same base version', () => {
  assert.equal(compareVersion('3.1.020702', '3.1.020702-123456'), 1)
  assert.equal(compareVersion('3.1.020702-123456', '3.1.020702'), -1)
  assert.equal(isNewerVersion('3.1.020702', '3.1.020702-123456'), true)
})

test('parity versions order prerelease -> stable -> next prerelease', () => {
  assert.equal(compareVersion('3.2.020702', '3.1.020702-100000'), 1)
  assert.equal(compareVersion('3.3.020703-100000', '3.2.020702'), 1)
})

test('kernel versions keep numeric segment comparison', () => {
  assert.equal(compareVersion('v2.7.10', 'v2.7.9'), 1)
  assert.equal(compareVersion('2.7.1', '2.7.1'), 0)
})
