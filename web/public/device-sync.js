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
  const bridge = () => window.vibefyPlayerBridge;

  function position() {
    if (!state) return 0;
    const elapsed = state.playing ? Math.max(0, performance.now() - clockBase) / 1000 : 0;
    return Math.min(state.queue[state.index]?.duration || 86400, state.position + elapsed);
  }

  function command(action, fields = {}) {
    if (!wanted || !state) return false;
    if (socket?.readyState === WebSocket.OPEN) {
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
        ws.send(JSON.stringify({ type: 'hello', id, name: window.vibefyNativeInfo?.platform === 'android' ? 'Android' :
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
          state = packet.state;
          clockBase = performance.now() - Math.max(0, packet.now - state.updatedAt);
          ignoreNativeUntil = performance.now() + 1200;
        }
        if (detach && state.output !== id) { detach.finish(true); return; }
        status.textContent = state.handoff ? 'Waiting for the previous device to stop playback…' :
          state.output === id && state.playing ? 'Playing on this device' : 'Connected to your session';
        outputs.replaceChildren(...packet.devices.map(device => {
          const button = document.createElement('button');
          button.className = 'button small';
          button.type = 'button';
          button.textContent = device.id === id ? 'This device' : device.name;
          button.disabled = state.output === device.id || Boolean(state.handoff);
          button.setAttribute('aria-pressed', String(state.output === device.id));
          button.onclick = () => command('transfer', { device: device.id });
          return button;
        }));
        if (state.handoff && state.output === id) {
          if (previous?.revision === state.revision) return;
          const revision = state.revision;
          window.vibefyPlayerBridge.confirmDeviceOutputStopped().then(position => {
            if (ws === socket && state?.revision === revision) command('release-output', { position });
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
    isOutput: () => !state || state.output === id,
    remoteTransport: () => state && state.output !== id && state.index >= 0 ?
      { paused: !state.playing, position: position() } : null,
    toggle: () => state?.index >= 0 && command(state.playing ? 'pause' : 'play')
  };
  syncAccount();
  document.addEventListener('vibefy-native-state', event => {
    const native = event.detail;
    if (jamPending || state?.output !== id || native.error || native.ended ||
        state.queue[native.index]?.id !== native.id || !Number.isFinite(native.position)) return;
    clearTimeout(nativeUpdateTimer);
    const changedTransport = native.index !== state.index || state.playing === native.paused;
    if (!changedTransport && Math.abs(native.position - position()) < 2) return;
    const revision = state.revision;
    const report = () => {
      if (state?.revision !== revision || state.output !== id) return;
      lastNativeUpdate = performance.now();
      command('output-state', { id: native.id, index: native.index, position: native.position, playing: !native.paused });
    };
    const now = performance.now();
    const wait = Math.max(ignoreNativeUntil - now, lastNativeUpdate + 400 - now);
    if (wait > 0) nativeUpdateTimer = setTimeout(report, wait);
    else report();
  });
})();
