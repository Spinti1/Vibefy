const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');
const vm = require('node:vm');

test('prepares exact catalog matches in a QR playlist without replacing its source IDs or order', async () => {
    const elements = new Map();
    const handlers = new Map();
    const catalog = 'https://audio.example.workers.dev';
    const hash = 'a'.repeat(64);
    const first = {id: '123456789ab', title: 'First'};
    const second = {id: 'spotify:1234567890abcdefghijkl', title: 'Second'};
    let playlist = {id: 'shared:test', tracks: [first, second], shared: {follow: true}};
    const requested = [];
    const bridge = {
        selected: () => null,
        collections: () => [playlist],
        save: value => { playlist = value; },
        toast: () => {}
    };
    const window = {vibefyWebLibrary: bridge};
    const document = {
        getElementById(id) {
            if (!elements.has(id)) elements.set(id, {hidden: true, addEventListener() {}});
            return elements.get(id);
        },
        addEventListener: (name, listener) => handlers.set(name, listener)
    };
    const fetch = async url => {
        if (url === '/api/audio-catalog-config') return Response.json({origin: catalog});
        const request = new URL(url);
        assert.equal(request.origin, catalog);
        requested.push(...request.searchParams.getAll('source'));
        return Response.json({matches: {'youtube:123456789ab': hash}});
    };
    const source = fs.readFileSync(path.join(__dirname, '../public/audio-catalog.js'), 'utf8');
    vm.runInNewContext(source, {window, document, fetch, URLSearchParams, URL, AbortSignal});
    await new Promise(resolve => setImmediate(resolve));

    bridge.selected = () => playlist;
    await handlers.get('vibefy-collection-open')();
    assert.deepEqual(requested, ['youtube:123456789ab', 'spotify:1234567890abcdefghijkl']);
    assert.equal(playlist.tracks[0].id, first.id);
    assert.equal(playlist.tracks[0].audioId, hash);
    assert.equal(playlist.tracks[1], second);
    assert.equal(playlist.shared.follow, true);
    assert.equal(window.vibefyAudioCatalog.mediaUrl(playlist.tracks[0]), catalog + '/media/' + hash);
    assert.equal(window.vibefyAudioCatalog.mediaUrl(second), '');
    await handlers.get('vibefy-collection-open')();
    assert.equal(requested.length, 2);
});
