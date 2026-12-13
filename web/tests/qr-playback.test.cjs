const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync(path.join(__dirname, '../public/player.js'), 'utf8');
const start = source.indexOf('const playbackMatches =');
const resolver = source.slice(start, source.indexOf('function loadCurrent(', start));
const song = {id: 'spotify:0123456789abcdefghijkl', title: 'Example', artist: 'Artist', duration: 180};

test('Connect receives the saved recording before playback, without changing playlist identity',()=>{
    const recordings={[song.id]:'abcdefghijk'};
    const calls=[];
    const context={window:{vibefyDeviceSync:{active:()=>true,command:(...args)=>{calls.push(args);return true;}}},shuffle:false};
    vm.runInNewContext(source.slice(source.indexOf('function playbackCopy('),source.indexOf('function embeddedQueue(')),context);
    vm.runInNewContext(source.slice(source.indexOf('function addQueue('),source.indexOf('function renderQueue(')),context);
    context.start([song],0,{youtubeRecordings:recordings});
    context.addQueue(song,recordings);
    assert.equal(calls[0][1].queue[0].id,'abcdefghijk');
    assert.equal(calls[1][1].track.id,'abcdefghijk');
    assert.equal(calls[1][1].track.spotifyId,song.id.slice(8));
    assert.equal(song.id,'spotify:0123456789abcdefghijkl');
    assert.equal(context.playbackCopy(song,{[song.id]:'invalid'}),song);
    assert.equal(context.playbackCopy({...song,audioId:'local'},recordings).id,song.id);
});

test('Android updates each ready recording without waiting for a slower lookup or replacing a new queue', async()=>{
    const lookups=[],renders=[];
    const context={window:{},navigator:{},queue:[{id:'playing'},{...song},{...song,title:'Second'}],index:0,
        audio:{canMoveTo:()=>false},playOrder:()=>[0,1,2],current:()=>context.queue[0],loadedTrackId:'playing',
        renderQueue:()=>renders.push(context.queue[1].id),
        resolvePlaybackTrack:()=>new Promise(resolve=>lookups.push(resolve))};
    vm.runInNewContext(source.slice(source.indexOf('const nativePreparation='),source.indexOf('function prepareNextAudio(')),context);
    const task=context.prepareNativeUpcoming();
    await context.prepareNativeUpcoming();
    assert.equal(lookups.length,2);
    lookups[0]({id:'abcdefghijk'});
    await new Promise(setImmediate);
    assert.deepEqual(renders,['abcdefghijk']);
    context.queue=[{id:'other'}];
    lookups[1]({id:'lmnopqrstuv'});
    await task;
    assert.equal(context.queue.length,1);
    assert.equal(renders.length,1);
});

test('a QR lookup distinguishes provider errors, limits and genuine missing recordings', async () => {
    let response;
    const context = {
        AbortSignal, fetch: async () => response, window: {},
        normalizeTrack: value => value && {...value}
    };
    vm.runInNewContext(resolver, context);
    response = Response.json({detail: 'Provider error'}, {status: 502});
    await assert.rejects(context.resolvePlaybackTrack(song), /temporarily unavailable/);
    response = Response.json({}, {status: 429});
    await assert.rejects(context.resolvePlaybackTrack(song), /lookup is busy/);
    response = Response.json({track: null});
    await assert.rejects(context.resolvePlaybackTrack(song), /No matching recording/);
    response = Response.json({track: {id: 'abcdefghijk'}});
    const resolved = await context.resolvePlaybackTrack(song);
    assert.equal(resolved.id, 'abcdefghijk');
    assert.equal(resolved.spotifyId, '0123456789abcdefghijkl');
    context.fetch = () => { throw Error('repeated catalogue request'); };
    assert.equal((await context.resolvePlaybackTrack(song)).id, resolved.id);
});

test('a QR track can use the existing YouTube account when the public search is down', async () => {
    const requests = [];
    const track = {id: 'abcdefghijk', title: 'Example', artist: 'Artist', duration: 180};
    const context = {
        AbortSignal, window: {vibefyYouTube: {connected: true, recordingCandidates: async () => [track]}},
        fetch: async (_url, options) => {
            requests.push(JSON.parse(options.body));
            return requests.length === 1 ? Response.json({}, {status: 502}) : Response.json({track});
        },
        normalizeTrack: value => value && {...value}
    };
    vm.runInNewContext(resolver, context);
    assert.equal((await context.resolvePlaybackTrack(song)).id, track.id);
    assert.equal(requests[0].candidates, undefined);
    assert.deepEqual(requests[1].candidates, [track]);
});
