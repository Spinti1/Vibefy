(() => {
  const status = document.getElementById('device-sync-status');
  if (!status) return;
  const outputs = document.getElementById('device-sync-outputs');
  const id = (() => {
    const fresh = crypto.randomUUID();
    try {
      const storage = (window.vibefyNativeInfo?.platform || window.VibefyMobile) ? localStorage : sessionStorage;
      const key = 'vibefy-connect-id';
      const saved = storage.getItem(key);
      if (/^[a-f0-9-]{36}$/.test(saved || '')) return saved;
      storage.setItem(key, fresh);
    } catch {}
    return fresh;
  })();
  const origin = 'https://vibefy-jam.pex-am.workers.dev';
  let socket, wanted = false, retry, state, generation = 0, clockBase = 0;
  let ignoreNativeUntil = 0, lastNativeUpdate = 0, nativeUpdateTimer;
  let accountRevision, jamPending = false, detach, heartbeat, probe, interrupted, nativeOutput = false;
  let lastProbeAt = -Infinity;
  let pendingSeek, lastDevices = '', peers = [], outputSeen;
  const bridge = () => window.vibefyPlayerBridge;
  const outputOnline = () => socket?.readyState === WebSocket.OPEN && peers.some(device => state?.output === device.id);

  const mayResume = () => Boolean(window.vibefyPhone || window.vibefyNativeInfo?.backgroundAudio);
  function keepAndroidController(active) {
    if (nativeOutput === active) return;
    nativeOutput = active;
    if (window.vibefyNativeInfo?.platform === 'android') {
      window.VibefyMobile?.postMessage(JSON.stringify({ action: 'connectPlaybackActive', active }));
    }
  }

  function probeConnection(ws, force = false) {
    if (ws?.readyState !== WebSocket.OPEN || probe != null ||
        (!force && performance.now() - lastProbeAt < 8000)) return;
    try {
      ws.send(JSON.stringify({ type: 'ping' }));
      lastProbeAt = performance.now();
      // A timer that wakes up late must still give the connection a fresh round trip.
      probe = setTimeout(() => {
        probe = null;
        if (ws === socket) ws.close();
      }, 7000);
    } catch { ws.close(); }
  }

  function refreshConnection() {
    if (!wanted || document.hidden) return;
    if (socket?.readyState === WebSocket.OPEN) {
      clearTimeout(probe);
      probe = null;
      probeConnection(socket, true);
    } else if (retry != null) {
      clearTimeout(retry);
      retry = null;
      void open(generation);
    }
    if (state?.output === id) window.vibefyNativePlayback?.refresh?.();
  }

  function position(at = performance.now()) {
    if (!state) return 0;
    const elapsed = state.playing ? Math.max(0, at - clockBase) / 1000 : 0;
    return Math.min(state.queue[state.index]?.duration || 86400, state.position + elapsed);
  }

  function command(action, fields = {}) {
    if (!wanted || !state) return false;
    if (socket?.readyState === WebSocket.OPEN) {
      if (action === 'seek') {
        const track = state.queue[state.index];
        if (!track || !Number.isFinite(fields.position)) return false;
        const position = Math.max(0, Math.min(track.duration || 86400, fields.position));
        fields = { position, track: track.id, index: state.index };
        pendingSeek = { position, track: track.id, index: state.index,
          version: state.seekVersion ?? 0, at: performance.now() };
      }
      socket.send(JSON.stringify({ ...fields, action, revision: state.revision }));
    } else status.textContent = 'Reconnecting…';
    return true;
  }

  const phoneOutput = document.getElementById('phone-output');
  const toggle = document.getElementById('phone-output-switch');
  const detail = document.getElementById('phone-output-detail');
  const choices = document.getElementById('phone-output-choices');
  let lastRemote, requested, transferTimer;
  function clearTransfer() {
    clearTimeout(transferTimer);
    requested = transferTimer = undefined;
  }
  function transferTo(target) {
    if (!target || requested || !wanted || !outputOnline() || state.handoff ||
        !peers.some(p => p.id === target) || target === state.output) return;
    requested = target;
    transferTimer = setTimeout(() => { clearTransfer(); renderOutput(); }, 8000);
    renderOutput();
    command('transfer', {device: target});
  }
  function renderOutput() {
    if (!phoneOutput || !toggle) return;
    choices.hidden = true;
    phoneOutput.hidden = !wanted || !state?.output || state.index < 0;
    if (phoneOutput.hidden) return;
    const here = state.output === id;
    const active = peers.find(p => p.id === state.output);
    if (!here && active) lastRemote = active.id;
    const others = peers.filter(p => p.id !== id);
    const back = others.find(p => p.id === lastRemote) || (others.length === 1 ? others[0] : null);
    const busy = Boolean(state.handoff || requested);
    toggle.setAttribute('aria-checked', String(here));
    toggle.disabled = busy || !outputOnline() || (here && !others.length);
    const label = !outputOnline() ? 'Waiting for connection' : busy ? 'Switching devices…' :
      !here ? 'Audio on ' + active.name : back ? 'Off · Move to ' + back.name :
      others.length ? 'Off · Choose a device' : 'Only this phone is connected';
    if (detail.textContent !== label) detail.textContent = label;
    toggle.onclick = () => {
      if (toggle.disabled) return;
      if (!here || back) return transferTo(here ? back.id : id);
      choices.replaceChildren(...others.map(peer => {
        const button = document.createElement('button');
        button.type = 'button'; button.className = 'button small';
        button.textContent = peer.name;
        button.onclick = () => transferTo(peer.id);
        return button;
      }));
      choices.hidden = !choices.hidden;
    };
  }

  const mobile = () => Boolean(window.vibefyPhone || window.vibefyNativeInfo?.platform || window.VibefyMobile);
  let recoveryTimer, recoveryKey;
  function cancelRecovery() {
    clearTimeout(recoveryTimer);
    recoveryTimer = recoveryKey = undefined;
  }
  function watchOfflineOutput(ws, offline) {
    // Let brief Wi-Fi drops heal. The relay checks membership and revision again
    // and only releases a paused output. Never issue play or transfer here.
    if (!mobile() || !offline || state.output === id || state.playing ||
        state.handoff?.device !== null || !peers.some(p => p.id === id)) return cancelRecovery();
    const key = state.output + ':' + state.revision;
    if (recoveryKey === key) return;
    cancelRecovery();
    recoveryKey = key;
    recoveryTimer = setTimeout(() => {
      if (ws !== socket || ws.readyState !== WebSocket.OPEN || recoveryKey !== key ||
          !state || state.playing || state.handoff?.device !== null || outputOnline() ||
          state.output + ':' + state.revision !== key || jamPending || detach) return;
      command('recover-output', { confirmedStopped: true });
    }, 15000);
  }

  function disconnect() {
    cancelRecovery();
    wanted = false;
    generation++;
    clearTimeout(retry);
    clearTimeout(nativeUpdateTimer);
    clearInterval(heartbeat);
    clearTimeout(probe);
    probe = retry = null;
    interrupted = null;
    keepAndroidController(false);
    if (state?.output === id) bridge()?.suspendDeviceOutput();
    socket?.close();
    socket = null;
    state = null;
    pendingSeek = null;
    lastDevices = '';
    peers = [];
    lastRemote = undefined;
    clearTransfer();
    renderOutput();
    outputSeen = undefined;
    outputs.replaceChildren();
    status.textContent = window.vibefyYouTube?.connected ? 'Vibefy Connect is paused during Jam.' :
      'Sign in with the same Google account on your devices.';
  }

  async function open(ticket) {
    try {
      const credential = await window.vibefyYouTube.deviceTicket();
      if (!wanted || generation !== ticket) return;
      const ws = new WebSocket(origin.replace('https:', 'wss:') + '/devices/session', ['vibefy-device', credential]);
      socket = ws;
      let firstSnapshot = true, firstOutput = true, shownOutput;
      ws.onopen = () => {
        if (ws !== socket) return;
        heartbeat = setInterval(() => probeConnection(ws), 10000);
        ws.send(JSON.stringify({ type: 'hello', id, compact: true, resumeOutput: mayResume(), name: (window.vibefyNativeInfo?.platform === 'android' || window.VibefyMobile) ? 'Vibefy Android' :
          window.vibefyPhone ? 'Phone browser' : 'Desktop browser' }));
      };
      ws.onmessage = event => {
        if (ws !== socket) return;
        clearTimeout(probe); probe = null;
        let packet;
        try { packet = JSON.parse(event.data); } catch { return; }
        if (packet.type === 'taste-changed') {
          window.vibefyTaste?.changed();
          return;
        }
        if (packet.type === 'pong') return;
        if(packet.type==='command_rejected'){
          clearTransfer();
          renderOutput();
          status.textContent=packet.reason==='waiting-for-output'?'The previous device must reconnect and confirm it stopped.':
            packet.reason==='stale'?'The session changed on another device. Try again.':'That action is unavailable.';
          if (detach) detach.finish(false);
          return;
        }
        if (packet.type !== 'session') return;
        const previous = firstSnapshot?null:state;
        firstSnapshot=false;
        if (previous?.revision !== packet.state.revision) {
          if (!Array.isArray(packet.state.queue)) {
            if (!previous || previous.queueVersion !== packet.state.queueVersion) { ws.close(); return; }
            packet.state.queue = previous.queue;
          }
          state = packet.state;
          const now = performance.now();
          clockBase = now - Math.max(0, packet.now - state.updatedAt);
          if (!previous || previous.seekVersion !== state.seekVersion || previous.index !== state.index ||
              previous.output !== state.output || previous.playing !== state.playing) {
            ignoreNativeUntil = now + 850;
          }
          if (pendingSeek && (state.index !== pendingSeek.index || state.queue[state.index]?.id !== pendingSeek.track ||
              (state.seekVersion ?? 0) > pendingSeek.version && Math.abs(state.position - pendingSeek.position) < 1.2)) {
            pendingSeek = null;
          }
        }
        if (detach && state.output !== id) { detach.finish(true); return; }
        peers = packet.devices;
        outputSeen = Number.isFinite(packet.outputSeenAt) ? performance.now() - Math.max(0, packet.now - packet.outputSeenAt) : undefined;
        keepAndroidController(state.output === id && state.playing && !state.handoff);
        const activeDevice = peers.find(device => device.id === state.output);
        const offlineOutput = Boolean(state.output && !activeDevice);
        watchOfflineOutput(ws, offlineOutput);
        const destination = peers.find(device => device.id === state.handoff?.device);
        const activeName = activeDevice?.id === id ? 'this device' : activeDevice?.name || 'another device';
        status.textContent = offlineOutput ? 'The last playback device went offline.' :
          state.handoff ? (destination ? 'Moving playback to ' + (destination.id === id ? 'this device' : destination.name) + '…' : 'Waiting for the active device to stop…') :
          activeDevice ? (state.playing ? 'Playing on ' : 'Playback set to ') + activeName :
          'Choose where to play.';
        const devices = JSON.stringify([packet.devices, state.output, Boolean(state.handoff)]);
        if (devices !== lastDevices) {
          lastDevices = devices;
          const buttons = peers.filter(device => device.id !== state.output).map(device => {
            const button = document.createElement('button');
            button.className = 'button small';
            button.type = 'button';
            if (device.id === id && toggle) button.className += ' switch-local';
            button.textContent = device.id === id ? 'Switch to this device' : 'Switch to ' + device.name;
            button.disabled = offlineOutput || Boolean(state.handoff);
            button.onclick = () => command('transfer', { device: device.id });
            return button;
          });
          if (!mobile() && offlineOutput && state.handoff?.device === null) {
            const recover = document.createElement('button');
            recover.type = 'button';
            recover.className = 'button small';
            recover.textContent = 'Release offline device';
            recover.onclick = () => {
              if (window.confirm('Has music stopped on the previous device? Your queue and position will be kept.')) {
                command('recover-output', { confirmedStopped: true });
              }
            };
            buttons.push(recover);
          }
          outputs.replaceChildren(...buttons);
        }
        if (requested && (state.handoff || state.output === requested || !peers.some(p => p.id === requested))) clearTransfer();
        const outputKey = JSON.stringify([devices,state.index >= 0,requested]);
        if (firstOutput || outputKey !== shownOutput) {
          firstOutput = false;
          shownOutput = outputKey;
          renderOutput();
        }
        if (state.handoff && state.output === id) {
          if (previous?.revision === state.revision) return;
          if (state.handoff.interrupted && interrupted) {
            const checkpoint = interrupted;
            const valid = state.queue[checkpoint.index]?.id === checkpoint.id;
            const index = valid ? checkpoint.index : state.index;
            command('resume-output', { id: state.queue[index]?.id, index,
              position: valid ? checkpoint.position : state.position, playing: checkpoint.playing });
            return;
          }
          const target = state.handoff.device;
          window.vibefyPlayerBridge.confirmDeviceOutputStopped().then(position => {
            if (ws === socket && state?.output === id && state.handoff?.device === target) {
              command('release-output', { position });
            }
          }).catch(() => { status.textContent = 'Could not confirm playback stopped. Reconnect this device.'; });
        } else if (state.index >= 0 || previous?.index >= 0) {
          interrupted = null;
          bridge().applyDeviceSession(state, previous, id, packet.now);
        } else if (!previous && !state.output) {
          const local = bridge().deviceQueue();
          if (local && !local.paused) command('start', local);
        }
      };
      ws.onclose = () => {
        if (!wanted || ws !== socket) return;
        clearInterval(heartbeat);
        clearTimeout(nativeUpdateTimer);
        clearTimeout(probe);
        probe = null;
        socket = null;
        clearTransfer();
        renderOutput();
        keepAndroidController(false);
        if (state?.output === id) {
          if (mayResume() && !detach && !jamPending && (!state.handoff || state.handoff.interrupted)) {
            const local = bridge()?.deviceOutputCheckpoint?.() || {
              id: state.queue[state.index]?.id, index: state.index, position: position(), paused: !state.playing
            };
            interrupted ??= { ...local, playing: state.playing && !local.paused };
          }
          bridge()?.suspendDeviceOutput();
        }
        if (detach) { detach.finish(true); return; }
        status.textContent = 'Reconnecting…';
        retry = setTimeout(() => { retry = null; void open(ticket); }, 2500);
      };
    } catch (error) {
      if (!wanted || generation !== ticket) return;
      status.textContent = error.message || 'Vibefy Connect is temporarily unavailable.';
      retry = setTimeout(() => { retry = null; void open(ticket); }, 15000);
    }
  }

  function syncAccount() {
    const account = window.vibefyYouTube;
    if (accountRevision !== account?.sessionRevision) {
      accountRevision = account?.sessionRevision;
      if (detach) detach.finish(false);
      disconnect();
    }
    if (!account?.connected || jamPending || window.vibefyJam?.active) {
      if (wanted && !detach) disconnect();
      if (!account?.connected) status.textContent = 'Sign in with the same Google account on your devices.';
      return;
    }
    if (wanted) return;
    wanted = true;
    status.textContent = 'Connecting to your devices…';
    void open(++generation);
  }

  async function pauseForJam() {
    if (jamPending) return false;
    jamPending = true;
    if (!state || state.output !== id || socket?.readyState !== WebSocket.OPEN) {
      disconnect();
      return true;
    }
    const ws = socket;
    return new Promise(resolve => {
      const timeout = setTimeout(() => detach?.finish(false), 8000);
      detach = { finish(ok) {
        clearTimeout(timeout);
        detach = null;
        if (ok) disconnect();
        else jamPending = false;
        resolve(ok);
      }};
      bridge().confirmDeviceOutputStopped().then(position => {
        if (ws === socket && detach) command('detach-output', { position });
      }).catch(() => detach?.finish(false));
    });
  }

  window.addEventListener('vibefy-account', syncAccount);
  window.addEventListener('online', refreshConnection);
  window.addEventListener('pageshow', refreshConnection);
  window.addEventListener('vibefy-android-resumed', refreshConnection);
  document.addEventListener('visibilitychange', refreshConnection);
  window.vibefyDeviceSync = { command, pauseForJam, resumeAfterJam() {
      jamPending = false;
      syncAccount();
    },
    leaveAndroidApp() {
      if (window.vibefyNativeInfo?.platform !== 'android' || jamPending || state?.output !== id ||
          state.handoff || state.index < 0 || peers.length !== 2 || socket?.readyState !== WebSocket.OPEN) return;
      command('leave-output');
    },
    notifyTaste() {
      if (peers.length > 1 && socket?.readyState === WebSocket.OPEN) {
        try { socket.send('{"type":"taste-changed"}'); } catch { /* reconnect will refresh */ }
      }
    },
    active: () => wanted && Boolean(state),
    isOutput: () => !state || state.output === id,
    seekPreview() {
      if (!pendingSeek || !state) return null;
      const elapsed = performance.now() - pendingSeek.at;
      if (elapsed >= 2000) return null;
      return pendingSeek.position + (state.playing ? elapsed / 1000 : 0);
    },
    remoteTransport() {
      if (!state || state.output === id || state.index < 0) return null;
      const connected = outputOnline();
      const responsive = outputSeen === undefined || performance.now() - outputSeen < 25000;
      return { paused: !state.playing || !connected || !responsive,
        position: connected ? position(responsive ? performance.now() : outputSeen + 25000) : state.position };
    },
    toggle: () => state?.index >= 0 && command(state.playing && outputOnline() ? 'pause' : 'play')
  };
  syncAccount();
  function outputUpdate(native) {
    if (!native || jamPending || state?.output !== id || state.handoff ||
        (!native.ready && !native.ended) || native.error || !Number.isFinite(native.position)) return null;
    const track = state.queue[native.index];
    const logicalId = track?.id === native.id ? native.id : bridge()?.deviceTrackId?.(native.index, native.id);
    if (!track || track.id !== logicalId) return null;
    const playing = !native.paused && !native.ended;
    const changedTransport = native.index !== state.index || state.playing !== playing;
    const measuredDuration = !track.duration && Number.isFinite(native.duration) && native.duration > 0;
    if (!changedTransport && !measuredDuration && Math.abs(native.position - position()) < 2) return null;
    return { id: logicalId, index: native.index, position: native.position, playing, duration: native.duration };
  }
  document.addEventListener('vibefy-native-state', event => {
    if (nativeOutput && document.hidden) probeConnection(socket);
    clearTimeout(nativeUpdateTimer);
    const update = outputUpdate(event.detail);
    if (!update) return;
    const revision = state.revision;
    const report = () => {
      if (state?.revision !== revision) return;
      const latest = window.vibefyNativePlayback?.snapshot?.();
      const checkpoint = latest ? outputUpdate(latest) : update;
      if (!checkpoint) return;
      lastNativeUpdate = performance.now();
      command('output-state', checkpoint);
    };
    const now = performance.now();
    const wait = Math.max(ignoreNativeUntil - now, lastNativeUpdate + 400 - now);
    if (wait > 0) nativeUpdateTimer = setTimeout(report, wait);
    else report();
  });
})();
