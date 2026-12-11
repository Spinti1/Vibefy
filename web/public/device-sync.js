(() => {
  const status = document.getElementById('device-sync-status');
  if (!status) return;
  const outputs = document.getElementById('device-sync-outputs');
  const id = (() => {
    const fresh = crypto.randomUUID();
    try {
      const storage = window.vibefyNativeInfo?.platform ? localStorage : sessionStorage;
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
  let accountRevision, jamPending = false, detach, heartbeat;
  let pendingSeek, lastDevices = '', peers = [];
  const bridge = () => window.vibefyPlayerBridge;

  function position() {
    if (!state) return 0;
    const elapsed = state.playing ? Math.max(0, performance.now() - clockBase) / 1000 : 0;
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

  function disconnect() {
    wanted = false;
    generation++;
    clearTimeout(retry);
    clearTimeout(nativeUpdateTimer);
    clearInterval(heartbeat);
    if (state?.output === id) bridge()?.suspendDeviceOutput();
    socket?.close();
    socket = null;
    state = null;
    pendingSeek = null;
    lastDevices = '';
    peers = [];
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
      let firstSnapshot = true, lastResponse = performance.now();
      ws.onopen = () => {
        if (ws !== socket) return;
        heartbeat = setInterval(() => {
          if (ws !== socket) return;
          if (performance.now() - lastResponse > 25000) ws.close();
          else ws.send(JSON.stringify({ type: 'ping' }));
        }, 10000);
        ws.send(JSON.stringify({ type: 'hello', id, compact: true, name: window.vibefyNativeInfo?.platform === 'android' ? 'Android' :
          window.vibefyPhone ? 'Phone browser' : 'Desktop browser' }));
      };
      ws.onmessage = event => {
        if (ws !== socket) return;
        lastResponse = performance.now();
        let packet;
        try { packet = JSON.parse(event.data); } catch { return; }
        if (packet.type === 'pong') return;
        if(packet.type==='command_rejected'){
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
        const offlineOutput = state.handoff?.device === null && state.output &&
          !packet.devices.some(device => device.id === state.output);
        const activeDevice = peers.find(device => device.id === state.output);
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
            button.textContent = device.id === id ? 'Switch to this device' : 'Switch to ' + device.name;
            button.disabled = Boolean(state.handoff);
            button.onclick = () => command('transfer', { device: device.id });
            return button;
          });
          if (offlineOutput) {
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
        if (state.handoff && state.output === id) {
          if (previous?.revision === state.revision) return;
          const target = state.handoff.device;
          window.vibefyPlayerBridge.confirmDeviceOutputStopped().then(position => {
            if (ws === socket && state?.output === id && state.handoff?.device === target) {
              command('release-output', { position });
            }
          }).catch(() => { status.textContent = 'Could not confirm playback stopped. Reconnect this device.'; });
        } else if (state.index >= 0 || previous?.index >= 0) {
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
        if (state?.output === id) bridge()?.suspendDeviceOutput();
        if (detach) { detach.finish(true); return; }
        status.textContent = 'Reconnecting…';
        retry = setTimeout(() => open(ticket), 2500);
      };
    } catch (error) {
      if (!wanted || generation !== ticket) return;
      status.textContent = error.message || 'Vibefy Connect is temporarily unavailable.';
      retry = setTimeout(() => open(ticket), 15000);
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
  window.vibefyDeviceSync = { command, pauseForJam, resumeAfterJam() {
      jamPending = false;
      syncAccount();
    },
    leaveAndroidApp() {
      if (window.vibefyNativeInfo?.platform !== 'android' || jamPending || state?.output !== id ||
          state.handoff || state.index < 0 || peers.length !== 2 || socket?.readyState !== WebSocket.OPEN) return;
      command('leave-output');
    },
    active: () => wanted && Boolean(state),
    isOutput: () => !state || state.output === id,
    seekPreview() {
      if (!pendingSeek || !state) return null;
      const elapsed = performance.now() - pendingSeek.at;
      if (elapsed >= 2000) return null;
      return pendingSeek.position + (state.playing ? elapsed / 1000 : 0);
    },
    remoteTransport: () => state && state.output !== id && state.index >= 0 ?
      { paused: !state.playing, position: position() } : null,
    toggle: () => state?.index >= 0 && command(state.playing ? 'pause' : 'play')
  };
  syncAccount();
  document.addEventListener('vibefy-native-state', event => {
    const native = event.detail;
    const track = state?.queue[native.index];
    const logicalId = track?.id === native.id ? native.id :
      bridge()?.deviceTrackId?.(native.index, native.id);
    if (jamPending || state?.output !== id || !native.ready || native.error || native.ended ||
        track?.id !== logicalId || !Number.isFinite(native.position)) return;
    const changedTransport = native.index !== state.index || state.playing === native.paused;
    const measuredDuration = !track.duration && Number.isFinite(native.duration) && native.duration > 0;
    if (!changedTransport && !measuredDuration && Math.abs(native.position - position()) < 2) return;
    clearTimeout(nativeUpdateTimer);
    const revision = state.revision;
    const report = () => {
      if (state?.revision !== revision || state.output !== id) return;
      lastNativeUpdate = performance.now();
      command('output-state', { id: logicalId, index: native.index, position: native.position, playing: !native.paused, duration: native.duration });
    };
    const now = performance.now();
    const wait = Math.max(ignoreNativeUntil - now, lastNativeUpdate + 400 - now);
    if (wait > 0) nativeUpdateTimer = setTimeout(report, wait);
    else report();
  });
})();
