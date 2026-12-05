import {test} from 'node:test';
import assert from 'node:assert/strict';
import {mediaUrl, playerResponse, openAudio} from './source.mjs';

test('media delivery cannot become an arbitrary URL proxy', () => {
  for (const url of ['http://a.googlevideo.com/x', 'https://googlevideo.com.evil.test/x',
    'https://127.0.0.1/x', 'https://user:secret@a.googlevideo.com/x', 'https://a.googlevideo.com:8443/x'])
    assert.throws(() => mediaUrl(url));
  assert.equal(mediaUrl('https://rr1.googlevideo.com/videoplayback?n=test').hostname, 'rr1.googlevideo.com');
});
test('player parser respects braces and escaped quotes inside strings', () => {
  const data = {videoDetails: {title: 'a } "quoted" \\ title'}, nested: {ok: true}};
  assert.deepEqual(playerResponse('var ytInitialPlayerResponse = ' + JSON.stringify(data) + '; trailing invalid JS'), data);
  assert.throws(() => playerResponse('ytInitialPlayerResponse={"title":"unfinished"'));
});
test('invalid recording IDs fail before any network request', async () => {
  await assert.rejects(openAudio('https://example.com'), /Invalid recording/);
  await assert.rejects(openAudio('kXYiU_JCYtU\n'), /Invalid recording/);
});
