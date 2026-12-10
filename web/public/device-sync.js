(() => {
  const connect = document.getElementById('device-sync-connect');
  if (!connect) return;
  const status = document.getElementById('device-sync-status');
  const outputs = document.getElementById('device-sync-outputs');
  const id = crypto.randomUUID();
  const origin = 'https://vibefy-jam.pex-am.workers.dev';
  let socket, wanted = false, retry, state, generation = 0, clockBase = 0;
  let ignoreNativeUntil = 0, lastNativeUpdate = 0, leaving = false, nativeUpdateTimer;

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
    leaving=false;
    generation++;
    clearTimeout(retry);
    clearTimeout(nativeUpdateTimer);
    if(state?.output===id)window.vibefyPlayerBridge?.suspendDeviceOutput();
    socket?.close();
    socket = null;
    state = null;
    outputs.replaceChildren();
    status.textContent = 'Device sync disconnected.';
    connect.textContent = 'Connect my devices';
  }

  async function open(ticket) {
    try {
      const credential = await window.vibefyYouTube.deviceTicket();
      if (!wanted || generation !== ticket) return;
      const ws = new WebSocket(origin.replace('https:', 'wss:') + '/devices/session', ['vibefy-device', credential]);
      socket = ws;
      let firstSnapshot=true;
      ws.onopen = () => {
        ws.send(JSON.stringify({ type: 'hello', id, name: window.vibefyNativeInfo?.platform === 'android' ? 'Android' :
          window.vibefyPhone ? 'Phone browser' : 'Desktop browser' }));
      };
      ws.onmessage = event => {
        if (ws !== socket) return;
        let packet;
        try { packet = JSON.parse(event.data); } catch { return; }
        if(packet.type==='command_rejected'){
          status.textContent=packet.reason==='waiting-for-output'?'The previous device must reconnect and confirm it stopped.':
            packet.reason==='stale'?'The session changed on another device. Try again.':'That action is unavailable.';
          leaving=false;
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
        if(leaving && state.output !== id){disconnect();return;}
        connect.textContent = 'Disconnect device sync';
        status.textContent = state.handoff ? 'Waiting for the previous device to stop playback…' :
          state.output === id && state.playing ? 'Playing on this device' : 'Connected to your session';
        outputs.replaceChildren(...packet.devices.map(device => {
          const button = document.createElement('button');
          button.className = 'button small';
          button.type = 'button';
          button.textContent = device.id === id ? 'This device' : device.name;
          button.disabled = state.output === device.id;
          button.onclick = () => command('transfer', { device: device.id });
          return button;
        }));
        if (state.handoff && state.output === id) {
          if (previous?.revision === state.revision) return;
          const revision = state.revision;
          window.vibefyPlayerBridge.confirmDeviceOutputStopped().then(position => {
            if (ws === socket && state?.revision === revision) command('release-output', { position });
          }).catch(() => { status.textContent = 'Could not confirm playback stopped. Reconnect this device.'; });
        } else window.vibefyPlayerBridge.applyDeviceSession(state, previous, id, packet.now);
      };
      ws.onclose = () => {
        if (!wanted || ws !== socket) return;
        leaving=false;
        clearTimeout(nativeUpdateTimer);
        if(state?.output===id)window.vibefyPlayerBridge?.suspendDeviceOutput();
        status.textContent = 'Reconnecting…';
        retry = setTimeout(() => open(ticket), 2500);
      };
    } catch (error) {
      if (!wanted || generation !== ticket) return;
      disconnect();
      status.textContent = error.message;
    }
  }

  connect.onclick = () => {
    if(leaving)return;
    if(wanted && state?.output===id && socket?.readyState===WebSocket.OPEN){
      leaving=true;
      const ws=socket;
      window.vibefyPlayerBridge.confirmDeviceOutputStopped().then(position=>{
        if(ws===socket)command('detach-output',{position});
      }).catch(()=>{leaving=false;status.textContent='Could not confirm playback stopped.';});
      return;
    }
    if (wanted) return disconnect();
    if (window.vibefyJam?.active) { status.textContent = 'Leave Listen Together to connect your devices.'; return; }
    wanted = true;
    connect.textContent = 'Cancel';
    status.textContent = 'Connecting…';
    void open(++generation);
  };
  window.addEventListener('vibefy-account', () => {
    if (wanted && !window.vibefyYouTube?.connected) disconnect();
  });
  window.vibefyDeviceSync = { command, isOutput: () => !state || state.output === id,
    remoteTransport: () => state && state.output !== id ? { paused: !state.playing, position: position() } : null,
    toggle: () => state && command(state.playing ? 'pause' : 'play') };
  document.addEventListener('vibefy-native-state', event => {
    const native = event.detail;
    if (state?.output !== id || native.error || native.ended ||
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
