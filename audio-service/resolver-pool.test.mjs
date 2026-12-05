import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {ResolverPool} from './resolver-pool.mjs';
import {AUDIO_FORMAT, inspectionArgs, createDesktopResolver} from './desktop-source.mjs';

test('thirty listeners share one extraction and reuse its result', async () => {
  const pool = new ResolverPool(); let calls = 0, release;
  const job = () => { calls++; return new Promise(yes => { release = yes; }); };
  const requests = Array.from({length: 30}, () => pool.resolve('song', job));
  assert.equal(calls, 1); release('audio');
  assert.deepEqual(await Promise.all(requests), Array(30).fill('audio'));
  assert.equal(await pool.resolve('song', job), 'audio'); assert.equal(calls, 1);
});
test('distinct extractions and queue remain bounded, then slots recover', async () => {
  const pool = new ResolverPool({concurrency: 2, queueLimit: 2});
  const releases = []; let active = 0, peak = 0;
  const job = () => new Promise(yes => {
    active++; peak = Math.max(peak, active);
    releases.push(() => { active--; yes('ok'); });
  });
  const requests = [0, 1, 2, 3].map(id => pool.resolve(id, job));
  await assert.rejects(pool.resolve(4, job), /busy/);
  for (let index = 0; index < 4; index++) { releases[index](); await new Promise(setImmediate); }
  await Promise.all(requests); assert.equal(peak, 2);
  assert.equal(await pool.resolve(4, async () => 'recovered'), 'recovered');
});
test('provider rejection is shared briefly, redacted, and can be retried after TTL', async () => {
  let clock = 0, calls = 0;
  const pool = new ResolverPool({now: () => clock, failureTtl: 15});
  const job = async () => { calls++; throw Error('private signed URL or cookie'); };
  for (let i = 0; i < 3; i++) await assert.rejects(pool.resolve('id', job), /^Error: Audio resolution failed$/);
  assert.equal(calls, 1); clock = 16;
  await assert.rejects(pool.resolve('id', job)); assert.equal(calls, 2);
});
test('cache is bounded and successful metadata expires', async () => {
  let clock = 0, calls = 0;
  const pool = new ResolverPool({cacheLimit: 1, successTtl: 10, now: () => clock});
  const job = async () => ++calls;
  await pool.resolve('a', job); await pool.resolve('b', job); await pool.resolve('a', job);
  assert.equal(calls, 3); clock = 11; await pool.resolve('a', job); assert.equal(calls, 4);
});
test('audio format matches desktop and IDs cannot inject arguments or URLs', async () => {
  const desktop = await readFile(new URL('../src/player.rs', import.meta.url), 'utf8');
  assert.equal(desktop.match(/pub const YOUTUBE_AUDIO_FORMAT: &str = "([^"]+)"/)[1], AUDIO_FORMAT);
  assert.equal(inspectionArgs('kXYiU_JCYtU')[1], '');
  for (const id of ['https://evil.test', '--cookies', 'kXYiU_JCYtU\n', null]) {
    assert.throws(() => inspectionArgs(id), /Invalid/);
  }
  await assert.rejects(createDesktopResolver('nonexistent-vibefy-test-binary')('kXYiU_JCYtU'), /Audio resolution failed/);
});
