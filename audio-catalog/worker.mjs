const hashPattern = /^[0-9a-f]{64}$/;
const sourcePattern = /^(youtube:[A-Za-z0-9_-]{11}|spotify:[A-Za-z0-9]{22})$/;
const maxSize = 24 * 1024 * 1024;
const objectKey = hash => `tracks/${hash}.mp3`;
const json = (data, status = 200) => Response.json(data, {status});
const error = (message, status) => json({error: message}, status);
const encoder = new TextEncoder();

async function canUpload(request, env) {
    const actual = request.headers.get('Authorization') || '';
    if (!env.UPLOAD_TOKEN || env.UPLOAD_TOKEN.length < 32 || actual.length > 512) return false;
    const hashes = await Promise.all([actual, `Bearer ${env.UPLOAD_TOKEN}`].map(
        value => crypto.subtle.digest('SHA-256', encoder.encode(value))
    ));
    const [left, right] = hashes.map(hash => new Uint8Array(hash));
    return left.reduce((difference, byte, index) => difference | (byte ^ right[index]), 0) === 0;
}

function mediaRange(value, size) {
    if (!value) return null;
    const match = /^bytes=(\d{0,12})-(\d{0,12})$/.exec(value);
    if (!match || (!match[1] && !match[2])) return false;
    if (!match[1]) {
        const length = Math.min(size, Number(match[2]));
        return length ? {offset: size - length, length} : false;
    }
    const offset = Number(match[1]);
    const end = match[2] ? Math.min(size - 1, Number(match[2])) : size - 1;
    return offset <= end ? {offset, length: end - offset + 1} : false;
}

function mp3FrameSize(bytes, offset) {
    const [sync, flags, rate, mode] = bytes.subarray(offset, offset + 4);
    if (mode === undefined || sync !== 255 || (flags & 224) !== 224 || (flags & 6) !== 2) return 0;
    const version = (flags >> 3) & 3;
    const sampling = (rate >> 2) & 3;
    const index = rate >> 4;
    if (version === 1 || sampling === 3 || index === 0 || index === 15) return 0;
    const mpeg1 = version === 3;
    const rates = mpeg1 ? [32,40,48,56,64,80,96,112,128,160,192,224,256,320]
        : [8,16,24,32,40,48,56,64,80,96,112,128,144,160];
    const frequency = [44100,48000,32000][sampling] / (mpeg1 ? 1 : version === 2 ? 2 : 4);
    return Math.floor((mpeg1 ? 144000 : 72000) * rates[index - 1] / frequency) + ((rate >> 1) & 1);
}

function isMp3(bytes) {
    let start = 0;
    if (bytes[0] === 73 && bytes[1] === 68 && bytes[2] === 51) {
        const tagSize = bytes.subarray(6, 10);
        if (tagSize.length < 4 || tagSize.some(byte => byte > 127)) return false;
        start = 10 + tagSize.reduce((size, byte) => size * 128 + byte, 0);
        if (bytes[3] === 4 && (bytes[5] & 16)) start += 10;
    }
    const first = mp3FrameSize(bytes, start);
    const second = first && mp3FrameSize(bytes, start + first);
    return second > 0 && start + first + second <= bytes.length;
}

async function database(env, route, options = {}) {
    const url = new URL(env.SUPABASE_URL);
    if (url.protocol !== 'https:' || !env.SUPABASE_SERVER_KEY) throw Error('Supabase is unavailable');
    const headers = new Headers(options.headers);
    headers.set('apikey', env.SUPABASE_SERVER_KEY);
    if (!env.SUPABASE_SERVER_KEY.startsWith('sb_secret_')) {
        headers.set('Authorization', `Bearer ${env.SUPABASE_SERVER_KEY}`);
    }
    const response = await fetch(new URL(`/rest/v1/${route}`, url), {
        ...options, headers, redirect: 'error', signal: AbortSignal.timeout(8000)
    });
    if (!response.ok) throw Error('Supabase request failed');
    return response.json();
}

async function matches(env, params) {
    const sources = [...new Set(params.getAll('source'))];
    if (!sources.length || sources.length > 100 || sources.some(source => !sourcePattern.test(source))) {
        return error('Provide 1 to 100 recording references.', 400);
    }
    const query = new URLSearchParams({select: 'source,hash', source: `in.(${sources.join(',')})`});
    const rows = await database(env, `vibefy_audio_sources?${query}`);
    return json({matches: Object.fromEntries(rows.map(row => [row.source, row.hash]))});
}

function uploadMetadata(request) {
    try {
        const value = JSON.parse(decodeURIComponent(request.headers.get('X-Vibefy-Audio') || ''));
        if (value.authorized !== true || !hashPattern.test(value.hash ?? '')) return null;
        const title = typeof value.title === 'string' ? value.title.trim() : '';
        const artist = typeof value.artist === 'string' ? value.artist.trim() : '';
        const rights = typeof value.rights === 'string' ? value.rights.trim() : '';
        const size = value.size;
        const source = value.source || null;
        if (!title || title.length > 300 || artist.length > 300 || !rights || rights.length > 500
            || !Number.isInteger(size) || size < 1 || size > maxSize || (source && !sourcePattern.test(source))) {
            return null;
        }
        return {hash: value.hash, size, title, artist, rights, source};
    } catch {
        return null;
    }
}

async function upload(request, env) {
    if (!(await canUpload(request, env))) return error('Catalog upload access is required.', 401);
    const info = uploadMetadata(request);
    if (!info) return error('Provide a valid file, title and authorization details.', 400);
    if (info.source) {
        const query = new URLSearchParams({select: 'hash', source: `eq.${info.source}`, limit: '1'});
        const [linked] = await database(env, `vibefy_audio_sources?${query}`);
        if (linked) return json({hash: linked.hash, reused: true});
    }
    const key = objectKey(info.hash);
    const existing = await env.AUDIO.head(key);
    if (existing && existing.size !== info.size) return error('File size mismatch.', 409);
    if (!existing) {
        if (request.method === 'POST') return json({needsUpload: true});
        if (request.headers.get('Content-Type') !== 'audio/mpeg') return error('Use an MP3 file.', 415);
        if (Number(request.headers.get('Content-Length')) !== info.size) {
            return error('The upload length must match the file size.', 400);
        }
        const bytes = new Uint8Array(await request.arrayBuffer());
        const digest = new Uint8Array(await crypto.subtle.digest('SHA-256', bytes));
        const hash = Array.from(digest, byte => byte.toString(16).padStart(2, '0')).join('');
        if (bytes.length !== info.size || hash !== info.hash || !isMp3(bytes)) {
            return error('The file could not be verified as MP3.', 422);
        }
        await env.AUDIO.put(key, bytes, {
            onlyIf: {etagDoesNotMatch: '*'},
            httpMetadata: {contentType: 'audio/mpeg'}
        });
    }
    const linked = await database(env, 'rpc/vibefy_register_audio', {
        method: 'POST',
        headers: {'Content-Type': 'application/json'},
        body: JSON.stringify({p_hash: info.hash, p_size: info.size, p_title: info.title,
            p_artist: info.artist, p_rights: info.rights, p_source: info.source})
    });
    if (!linked) {
        const query = new URLSearchParams({select: 'hash', source: `eq.${info.source}`, limit: '1'});
        const [winner] = await database(env, `vibefy_audio_sources?${query}`);
        if (winner) return json({hash: winner.hash, reused: true});
        return error('That source was registered concurrently. Please try again.', 409);
    }
    return json({hash: info.hash, reused: !!existing});
}

async function stream(request, env, hash) {
    const rows = await database(env, `vibefy_audio?select=size&hash=eq.${hash}&limit=1`);
    const size = rows[0]?.size;
    if (!size) return error('Recording not found.', 404);
    const range = mediaRange(request.headers.get('Range'), size);
    const headers = new Headers({'Content-Type': 'audio/mpeg', 'Accept-Ranges': 'bytes'});
    if (range === false) {
        headers.set('Content-Range', `bytes */${size}`);
        return new Response(null, {status: 416, headers});
    }
    if (range) headers.set('Content-Range', `bytes ${range.offset}-${range.offset + range.length - 1}/${size}`);
    headers.set('Content-Length', String(range?.length ?? size));
    if (request.method === 'HEAD') return new Response(null, {status: range ? 206 : 200, headers});
    const file = await env.AUDIO.get(objectKey(hash), range ? {range} : undefined);
    if (!file) return error('Recording not found.', 404);
    return new Response(file.body, {status: range ? 206 : 200, headers});
}

export default {
    async fetch(request, env) {
        const url = new URL(request.url);
        const origin = request.headers.get('Origin');
        const allowed = (env.ALLOWED_ORIGINS || '').split(',').map(value => value.trim());
        const isUpload = url.pathname === '/upload';
        if (origin && !allowed.includes(origin)) return error('Origin not allowed.', 403);
        const media = /^\/media\/([0-9a-f]{64})$/.exec(url.pathname);
        let response;
        try {
            if (request.method === 'OPTIONS' && origin && (isUpload || media || url.pathname === '/matches')) {
                response = new Response(null, {status: 204, headers: {
                    'Access-Control-Allow-Methods': 'GET, HEAD, POST, PUT, OPTIONS',
                    'Access-Control-Allow-Headers': 'Authorization, Content-Type, X-Vibefy-Audio, Range',
                    'Access-Control-Max-Age': '600'
                }});
            } else if (isUpload && ['POST', 'PUT'].includes(request.method)) {
                response = await upload(request, env);
            } else if (url.pathname === '/matches' && request.method === 'GET') {
                response = await matches(env, url.searchParams);
            } else if (media && ['GET', 'HEAD'].includes(request.method)) {
                response = await stream(request, env, media[1]);
            } else {
                response = error('Not found.', 404);
            }
        } catch {
            response = error('The audio catalog is temporarily unavailable.', 502);
        }
        response.headers.set('X-Content-Type-Options', 'nosniff');
        response.headers.set('Cache-Control', 'no-store');
        response.headers.set('Vary', 'Origin');
        if (origin) response.headers.set('Access-Control-Allow-Origin', origin);
        return response;
    }
};
