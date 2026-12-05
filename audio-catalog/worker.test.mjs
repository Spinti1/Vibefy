import assert from 'node:assert/strict';
import {test} from 'node:test';
import worker from './worker.mjs';

test('publishes authorized MP3s once, reuses aliases and streams byte ranges', async t => {
    const files = new Map();
    const recordings = new Map();
    const sources = new Map();
    let writes = 0;
    const origin = 'https://vibefy.example';
    const token = 'test-only-upload-token-at-least-32-bytes';
    const env = {
        SUPABASE_URL: 'https://project.supabase.co',
        SUPABASE_SERVER_KEY: 'sb_secret_test',
        UPLOAD_TOKEN: token,
        ALLOWED_ORIGINS: origin,
        AUDIO: {
            async head(key) {
                return files.has(key) ? {size: files.get(key).length} : null;
            },
            async put(key, bytes, options) {
                assert.deepEqual(options.onlyIf, {etagDoesNotMatch: '*'});
                if (files.has(key)) return null;
                files.set(key, bytes);
                writes++;
                return {};
            },
            async get(key, {range} = {}) {
                const file = files.get(key);
                if (!file) return null;
                return {body: range ? file.slice(range.offset, range.offset + range.length) : file};
            }
        }
    };
    t.mock.method(globalThis, 'fetch', async (url, options) => {
        assert.equal(url.origin, env.SUPABASE_URL);
        assert.equal(options.headers.get('apikey'), env.SUPABASE_SERVER_KEY);
        if (url.pathname.endsWith('/rpc/vibefy_register_audio')) {
            const data = JSON.parse(options.body);
            recordings.set(data.p_hash, {size: data.p_size});
            if (!sources.has(data.p_source)) sources.set(data.p_source, data.p_hash);
            return Response.json(sources.get(data.p_source) === data.p_hash);
        }
        if (url.pathname.endsWith('/vibefy_audio_sources')) {
            const filter = url.searchParams.get('source');
            const ids = filter.startsWith('eq.') ? [filter.slice(3)] : filter.slice(4, -1).split(',');
            return Response.json(ids.filter(id => sources.has(id)).map(source => ({source, hash: sources.get(source)})));
        }
        const hash = url.searchParams.get('hash').slice(3);
        return Response.json(recordings.has(hash) ? [recordings.get(hash)] : []);
    });
    const title = 'Authorized example';
    const source = 'youtube:123456789ab';
    const secondSource = 'spotify:1234567890abcdefghijkl';
    const mp3 = new Uint8Array(834);
    const frame = [255, 251, 144, 0];
    mp3.set(frame, 0);
    mp3.set(frame, 417);
    const hash = Buffer.from(await crypto.subtle.digest('SHA-256', mp3)).toString('hex');
    const call = (path, options = {}) => worker.fetch(new Request('https://catalog.example' + path, {
        ...options, headers: {Origin: origin, ...options.headers}
    }), env);
    const metadata = (overrides = {}) => encodeURIComponent(JSON.stringify({
        title, artist: 'Example', rights: 'Test fixture', size: mp3.length, hash, source, authorized: true, ...overrides
    }));
    const upload = (method, overrides, body) => call('/upload', {method, body, headers: {
        Authorization: `Bearer ${token}`,
        'X-Vibefy-Audio': metadata(overrides),
        ...(body ? {'Content-Type': 'audio/mpeg', 'Content-Length': String(body.length)} : {})
    }});

    assert.equal((await call('/upload', {method: 'POST'})).status, 401);
    assert.equal((await upload('POST', {authorized: false})).status, 400);
    assert.deepEqual(await (await upload('POST')).json(), {needsUpload: true});
    assert.equal((await upload('PUT', {hash: '0'.repeat(64)}, mp3)).status, 422);
    assert.deepEqual(await (await upload('PUT', {}, mp3)).json(), {hash, reused: false});
    assert.deepEqual(await (await upload('POST', {source: secondSource})).json(), {hash, reused: true});
    assert.deepEqual(await (await upload('POST', {hash: '0'.repeat(64)})).json(), {hash, reused: true});
    assert.equal(writes, 1);
    assert.deepEqual((await (await call('/matches?source=' + source + '&source=' + secondSource)).json()).matches,
        {[source]: hash, [secondSource]: hash});

    const partial = await call('/media/' + hash, {headers: {Range: 'bytes=0-1'}});
    assert.equal(partial.status, 206);
    assert.equal(partial.headers.get('Content-Range'), 'bytes 0-1/834');
    assert.equal(partial.headers.get('Access-Control-Allow-Origin'), origin);
    assert.deepEqual([...new Uint8Array(await partial.arrayBuffer())], [255, 251]);
    assert.equal((await call('/media/' + hash, {headers: {Range: 'bytes=834-'}})).status, 416);
    assert.equal((await call('/media/' + '0'.repeat(64))).status, 404);
    assert.equal((await call('/media/' + hash, {headers: {Origin: 'https://other.example'}})).status, 403);
});
