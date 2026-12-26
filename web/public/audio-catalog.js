'use strict';
(() => {
    const byId = id => document.getElementById(id);
    const videoId = /^[A-Za-z0-9_-]{11}$/;
    const spotifyId = /^[A-Za-z0-9]{22}$/;
    const hashPattern = /^[0-9a-f]{64}$/;
    const maxSize = 24 * 1024 * 1024;
    const references = track => [
        videoId.test(track.id) ? 'youtube:' + track.id : '',
        track.id.startsWith('spotify:') ? track.id : spotifyId.test(track.spotifyId || '')
            ? 'spotify:' + track.spotifyId : ''
    ].filter(Boolean);
    let origin = '';
    function youtubeReference(input) {
        const url = new URL(input);
        if (url.protocol !== 'https:' || url.username || url.password || url.port) throw Error('Enter a YouTube video link.');
        let id = '';
        if (url.hostname === 'youtu.be') id = url.pathname.split('/')[1];
        if (['youtube.com','www.youtube.com','m.youtube.com','music.youtube.com'].includes(url.hostname)) {
            id = url.pathname === '/watch' ? url.searchParams.get('v')
                : /^\/(?:shorts|live|embed)\//.test(url.pathname) ? url.pathname.split('/')[2] : '';
        }
        if (!videoId.test(id ?? '')) throw Error('Enter a YouTube video link.');
        return 'youtube:' + id;
    }

    window.vibefyAudioCatalog = {
        mediaUrl: track => origin && hashPattern.test(track?.audioId || '') ? origin + '/media/' + track.audioId : ''
    };
    if (window.vibefyNativePlayback && !window.vibefyNativeInfo?.offlineAudio) return;

    const dialog = byId('audio-upload-dialog');
    const form = byId('audio-upload-form');
    const status = byId('audio-upload-status');
    const trackSelect = byId('audio-upload-track');
    const prepare = byId('prepare-catalog-audio');
    const openUpload = byId('open-catalog-upload');
    const bridge = window.vibefyWebLibrary;
    const checked = new Map();
    const pending = new Map();

    async function request(path, options = {}) {
        const response = await fetch(origin + path, {
            ...options, credentials: 'omit', signal: AbortSignal.timeout(options.method === 'PUT' ? 90000 : 15000)
        });
        const data = await response.json().catch(() => ({}));
        if (!response.ok) throw Error(data.error || 'The audio catalog is temporarily unavailable.');
        return data;
    }

    const ready=fetch('/api/audio-catalog-config', {signal: AbortSignal.timeout(5000)})
        .then(response => response.ok ? response.json() : {})
        .then(data => {
            if (!/^https:\/\/[a-z0-9-]+\.[a-z0-9-]+\.workers\.dev$/.test(data.origin || '')) return;
            origin = data.origin;
            for (const button of [prepare, openUpload]) button.hidden = false;
            preparePlaylist(bridge.selected());
        }).catch(() => {});

    window.vibefyAudioCatalog.prepare=async playlist=>{
        await ready;
        if(!origin)return;
        if(pending.has(playlist.id))await pending.get(playlist.id);
        else await preparePlaylist(playlist);
    };
    async function preparePlaylist(playlist, announce = false) {
        if (!origin || !playlist || pending.has(playlist.id)) return;
        const sources = [...new Set(playlist.tracks.flatMap(references))];
        const signature = sources.join(',');
        const last = checked.get(playlist.id);
        if (!announce && last?.signature === signature && Date.now() - last.at < 60000) return;
        let finish;pending.set(playlist.id,new Promise(resolve=>{finish=resolve;}));
        if (announce) {
            prepare.disabled = true;
            prepare.textContent = 'Preparing audio…';
        }
        try {
            const matches = {};
            for (let i = 0; i < sources.length; i += 100) {
                const query = new URLSearchParams();
                for (const source of sources.slice(i, i + 100)) query.append('source', source);
                const data = await request('/matches?' + query);
                Object.assign(matches, data.matches);
            }
            const latest = bridge.collections().find(item => item.id === playlist.id);
            if (!latest) return;
            const tracks = latest.tracks.map(track => {
                const audioId = references(track).map(source => matches[source]).find(hash => hashPattern.test(hash || ''));
                return audioId ? {...track, audioId} : track;
            });
            const count = tracks.filter(track => hashPattern.test(track.audioId || '')).length;
            if (tracks.some((track, index) => track !== latest.tracks[index])) bridge.save({...latest, tracks});
            if (checked.size >= 100) checked.delete(checked.keys().next().value);
            checked.set(playlist.id, {signature, at: Date.now()});
            if (announce) bridge.toast(count + ' of ' + tracks.length + ' songs have catalog audio.');
        } catch (error) {
            if (announce) bridge.toast(error.message);
        } finally {
            pending.delete(playlist.id);finish();
            if (announce) {
                prepare.disabled = false;
                prepare.textContent = 'Prepare audio';
            }
        }
    }

    prepare.addEventListener('click', () => preparePlaylist(bridge.selected(), true));
    document.addEventListener('vibefy-collection-open', () => preparePlaylist(bridge.selected()));

    let uploadPlaylist;
    openUpload.addEventListener('click', () => {
        uploadPlaylist = bridge.selected();
        if (!uploadPlaylist) return;
        form.reset();
        trackSelect.replaceChildren(new Option('Add as a new song', ''));
        uploadPlaylist.tracks.forEach((track, index) => {
            trackSelect.add(new Option([track.title, track.artist].filter(Boolean).join(' · '), String(index)));
        });
        status.textContent = '';
        dialog.showModal();
    });

    trackSelect.addEventListener('change', () => {
        const track = trackSelect.value === '' ? null : uploadPlaylist?.tracks[Number(trackSelect.value)];
        form.elements.title.value = track?.title || '';
        form.elements.artist.value = track?.artist || '';
        form.elements.youtube.value = track && videoId.test(track.id)
            ? 'https://www.youtube.com/watch?v=' + track.id : '';
    });

    form.addEventListener('submit', async event => {
        event.preventDefault();
        const playlist = uploadPlaylist;
        const original = trackSelect.value === '' ? null : playlist?.tracks[Number(trackSelect.value)];
        const file = form.elements.file.files[0];
        if (!playlist || !file || file.size < 1 || file.size > maxSize) {
            status.textContent = 'Choose an MP3 file up to 24 MiB.';
            return;
        }
        const submit = event.submitter;
        submit.disabled = true;
        try {
            const link = form.elements.youtube.value.trim();
            const source = link ? youtubeReference(link) : references(original || {id: ''})[0];
            status.textContent = 'Checking for an existing copy…';
            const digest = new Uint8Array(await crypto.subtle.digest('SHA-256', await file.arrayBuffer()));
            const hash = Array.from(digest, byte => byte.toString(16).padStart(2, '0')).join('');
            const title = form.elements.title.value.trim();
            const artist = form.elements.artist.value.trim();
            const info = {hash, size: file.size, source, title, artist,
                rights: form.elements.rights.value.trim(), authorized: form.elements.authorized.checked};
            const headers = {'X-Vibefy-Audio': encodeURIComponent(JSON.stringify(info)),
                Authorization: 'Bearer ' + form.elements.token.value.trim()};
            let result = await request('/upload', {method: 'POST', headers});
            if (result.needsUpload) {
                status.textContent = 'Uploading audio…';
                result = await request('/upload', {method: 'PUT', headers: {...headers, 'Content-Type': 'audio/mpeg'}, body: file});
            }
            const audioId = result.hash;
            if (!hashPattern.test(audioId || '') || (audioId !== hash && !(source && result.reused))) {
                throw Error('The audio upload could not be confirmed.');
            }
            const latest = bridge.collections().find(item => item.id === playlist.id);
            if (!latest) throw Error('Audio saved to the catalog. The playlist was removed.');
            let tracks;
            if (original) {
                if (!latest.tracks.some(track => track.id === original.id)) {
                    throw Error('Audio saved to the catalog. The song was removed from this playlist.');
                }
                tracks = latest.tracks.map(track => track.id === original.id ? {...track, audioId} : track);
            } else if (latest.tracks.some(track => track.audioId === audioId)) {
                tracks = latest.tracks;
            } else {
                tracks = [...latest.tracks, {id: 'audio:' + audioId, audioId, title, artist}];
            }
            if (tracks !== latest.tracks) bridge.save({...latest, tracks});
            dialog.close();
            bridge.toast(result.reused ? 'Existing audio reused.' : 'Audio saved to the catalog.');
        } catch (error) {
            status.textContent = error.message;
        } finally {
            form.elements.token.value = '';
            submit.disabled = false;
        }
    });
})();
