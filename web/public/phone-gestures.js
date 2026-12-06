'use strict';

window.vibefyPhoneGestures = function installPhoneGestures(enabled) {
  const $ = id => document.getElementById(id);
  const player = $('now-dialog'), mini = $('mini-player'), volume = $('volume');
  const cover = player.querySelector('.now-artwork'), header = player.querySelector('.dialog-header');
  const hud = $('phone-seek-preview'), key = 'vibefy-phone-gesture-guide-v2';
  const coverSurface = document.createElement('span');
  coverSurface.className = 'phone-cover-gestures';
  coverSurface.setAttribute('aria-hidden','true');
  cover.append(coverSurface);
  const steps = [
    ['cover','left','Skip a song','Swipe left across the cover. Swiping right goes back.',['next','previous']],
    ['cover','double','Play or pause','Tap the same spot on the cover twice, quickly.',['toggle']],
    ['mini','up','Expand the player','Start on the song title and swipe up.',['open']],
    ['header','down','Minimize the player','Start on the handle and pull down.',['minimize']],
    ['cover','level','Adjust the volume','Start in the highlighted strip and slide up or down.',['volume']],
    ['seek','right','Jump through a song','Drag the dot along the progress bar.',['seek']],
    ['row','hold','Open song options','Hold the song title until the check appears.',['options']],
    ['row','right','Queue a song','Swipe right on the song. Swiping left shows removal options.',['queue','remove']]
  ];
  const guide = document.createElement('dialog');
  guide.id = 'gesture-guide';
  guide.setAttribute('aria-labelledby','gesture-title');
  guide.setAttribute('aria-describedby','gesture-instruction');
  guide.innerHTML = `
    <div class="gesture-lesson">
      <div class="gesture-caption"><span>Gesture practice · <span id="gesture-count"></span></span><button type="button" class="button small">Skip</button></div>
      <div><h2 id="gesture-title"></h2><p id="gesture-instruction"></p></div>
      <div class="gesture-stage"><div class="gesture-target"></div><span class="gesture-trail" aria-hidden="true"></span><span class="gesture-finger" aria-hidden="true">👆</span><span class="gesture-check" aria-hidden="true">✓</span></div>
      <div id="gesture-feedback" role="status"></div>
    </div>`;
  document.body.append(guide);
  const stage = guide.querySelector('.gesture-stage'), target = stage.firstElementChild;
  let step = 0, advanceTimer, seen = false, passed = false;
  let contact, previousTap, blockedClick, holdTimer, hudTimer, brightness = 100;
  try { seen = localStorage.getItem(key) === '1'; } catch {}

  const status = $('gesture-feedback');
  const retryHints = [
    'Slide across the cover in one stroke.',
    'Try two quick taps without moving your finger.',
    'Slide upwards from the mini-player title.',
    'Pull the handle down in one stroke.',
    'Use the right edge. The left edge controls brightness.',
    'Keep your finger down and slide the dot sideways.',
    'Keep your finger still for half a second.',
    'Swipe sideways across the song title.'
  ];
  const confirmations = {
    next:'Next song', previous:'Previous song', toggle:'Playback toggled', open:'Player expanded',
    minimize:'Player minimized', volume:'Volume adjusted', seek:'Position changed',
    options:'Song options opened', queue:'Added to queue', remove:'Removal options shown'
  };
  function practiceMessage(message) {
    if (status.textContent !== message) status.textContent = message;
  }

  function showStep() {
    passed = false; previousTap = null;
    stage.classList.remove('passed','touching');
    practiceMessage(step === 0 ? 'Practice on the cover above.' : 'Try it here.');
    const [surface,motion,title,hint] = steps[step];
    stage.dataset.motion = motion;
    target.dataset.surface = surface;
    target.replaceChildren();
    if (surface === 'seek') {
      const slider = document.createElement('input');
      slider.type = 'range'; slider.value = 25; slider.setAttribute('aria-label','Practice seeking');
      target.append(slider);
    } else if (surface === 'header') {
      target.textContent = 'Now playing';
    } else {
      const img = document.createElement('img');
      img.alt = ''; img.draggable = false; img.src = $('mini-cover').currentSrc || '/assets/icon.png';
      target.append(img);
      if (surface !== 'cover') {
        const name = document.createElement('strong');
        name.textContent = window.vibefyPlayerBridge?.snapshot().track?.title || 'Vibefy';
        target.append(name);
      }
    }
    $('gesture-count').textContent = (step + 1) + ' / ' + steps.length;
    $('gesture-title').textContent = title;
    $('gesture-instruction').textContent = hint;
  }
  function finish() {
    seen = true;
    try { localStorage.setItem(key,'1'); } catch {}
    guide.close();
  }
  function practice() {
    if (guide.open) return;
    cancel(); previousTap = null; step = 0; showStep(); guide.showModal();
  }
  guide.querySelector('button').onclick = finish;
  guide.addEventListener('cancel',e => { e.preventDefault(); finish(); });
  guide.addEventListener('close',() => { clearTimeout(advanceTimer); cancel(); previousTap = null; });
  new MutationObserver(() => {
    if (enabled() && player.open && !seen && !guide.open) practice();
  }).observe(player,{attributes:true,attributeFilter:['open']});

  function findSurface(el) {
    if (guide.open) return target.contains(el) && !passed ? {node:target, kind:target.dataset.surface} : null;
    if (!enabled()) return null;
    if (cover.contains(el)) return {node:cover,kind:'cover'};
    if (header.contains(el) && !el.closest('button')) return {node:header,kind:'header'};
    if (mini.contains(el) && !mini.classList.contains('empty') && !el.closest('input,.mini-transport,button:not(#open-now)')) return {node:mini,kind:'mini'};
    const row = el.closest('.track-play')?.closest('.track-row');
    if (row) return {node:row,kind:'row'};
    return null;
  }
  function cancel() {
    clearTimeout(holdTimer);
    stage.classList.remove('touching');
    if (contact?.kind === 'row') contact.node.removeAttribute('data-swipe');
    contact = null;
  }
  function block(s) { blockedClick = {node:s.node,until:performance.now()+650}; }
  function feedback(label) {
    clearTimeout(hudTimer); hud.textContent = label; hud.hidden = false;
    hudTimer = setTimeout(() => { hud.hidden = true; },650);
  }
  function perform(action,s) {
    block(s);
    if (guide.open) {
      if (!passed && steps[step][4].includes(action)) {
        passed = true;
        practiceMessage('✓ '+confirmations[action]);
        stage.classList.add('passed');
        advanceTimer = setTimeout(() => { if (++step === steps.length) finish(); else showStep(); },850);
      }
      return;
    }
    switch (action) {
      case 'next': case 'previous': $('mini-'+action).click(); break;
      case 'toggle': $('now-play').click(); break;
      case 'open': $('open-now').click(); break;
      case 'minimize': player.close(); break;
      case 'options': s.node.dispatchEvent(new Event('vibefy-hold-options')); break;
      case 'queue': s.node.querySelector('.queue-add')?.click(); break;
      case 'remove': s.node.dispatchEvent(new Event('vibefy-swipe-remove')); break;
    }
  }
  function level(s,dy) {
    const value = Math.max(s.zone==='brightness'?25:0,Math.min(100,Math.round(s.initial - dy*100/Math.max(100,s.height*.8))));
    if (s.last === value) return;
    s.last = value;
    if (guide.open) {
      if (step === 4 && s.zone === 'volume') practiceMessage('Volume '+value+'%');
      return;
    }
    if (s.zone === 'volume') {
      volume.value = value;
      volume.dispatchEvent(new Event('input',{bubbles:true}));
      feedback('Volume '+value+'%');
    } else {
      brightness = value;
      player.style.setProperty('--player-dimming',String((100-value)/100));
      feedback('Brightness '+value+'%');
    }
  }
  function down(e) {
    if(e.target.closest?.(".queue-handle,.phone-preview-lines"))return;
    if (!e.isPrimary) { cancel(); previousTap = null; return; }
    cancel(); blockedClick = null;
    if (e.pointerType === 'mouse' && !guide.open || e.button !== 0) return;
    const surface = findSurface(e.target);
    if (!surface) {
      previousTap = null;
      if (guide.open && !passed && !e.target.closest('button')) practiceMessage('Try the gesture inside the glowing outline.');
      return;
    }
    if (guide.open) stage.classList.add('touching');
    const rect = surface.node.getBoundingClientRect();
    const x = (e.clientX-rect.left)/rect.width;
    const zone = x < 1/3 ? 'brightness' : x > 2/3 ? 'volume' : 'center';
    const s = contact = {...surface,id:e.pointerId,x:e.clientX,y:e.clientY,height:rect.height,zone,
      initial:zone==='brightness'?brightness:Number(volume.value),started:performance.now()};
    if (s.kind === 'row') {
      holdTimer = setTimeout(() => {
        if (contact !== s || !s.node.isConnected) return;
        s.held = true; perform('options',s);
      },480);
    }
  }
  function move(e) {
    const s = contact;
    if (!s || e.pointerId !== s.id || s.held) return;
    const dx=e.clientX-s.x, dy=e.clientY-s.y;
    if (Math.max(Math.abs(dx),Math.abs(dy)) < 10 && !s.axis) return;
    clearTimeout(holdTimer); previousTap = null; s.moved = true;
    if (!s.axis) {
      if (Math.abs(dx) > Math.abs(dy)*1.25) s.axis = 'x';
      else if (Math.abs(dy) > Math.abs(dx)*1.25) s.axis = 'y';
      else return;
    }
    if (s.kind==='cover' && s.axis==='y' && s.zone!=='center') level(s,dy);
    if(s.kind==='row'&&s.axis==='x'&&!guide.open&&s.node.closest('#queue-tracks')&&!window.vibefyJam?.following){if(dx<0)s.node.dataset.swipe='Remove';else s.node.removeAttribute('data-swipe');}
    if (s.kind==='row' && s.axis==='x' && !guide.open && s.node.closest('#collection-tracks') && !window.vibefyJam?.active)
      s.node.dataset.swipe = dx>0?'Queue':'Remove';
  }
  function up(e) {
    const s = contact;
    if (!s || e.pointerId!==s.id) return;
    move(e); cancel();
    if (s.held || !s.node.isConnected) return;
    const dx=e.clientX-s.x, dy=e.clientY-s.y;
    if (s.axis==='x' && Math.abs(dx)>=38) {
      if (s.kind==='cover' || s.kind==='mini') perform(dx<0?'next':'previous',s);
      if (s.kind==='seek') perform('seek',s);
      if(s.kind==='row' && dx<=-60 && !guide.open && s.node.closest('#queue-tracks') && !window.vibefyJam?.following)perform('remove',s);
      if (s.kind==='row' && (guide.open || s.node.closest('#collection-tracks') && !window.vibefyJam?.active)) perform(dx>0?'queue':'remove',s);
    } else if (s.axis==='y') {
      if (s.kind==='cover' && s.zone!=='center') { if (Math.abs(dy)>=18) perform(s.zone,s); }
      else if (dy>=42 && ['header','cover'].includes(s.kind)) perform('minimize',s);
      else if (s.kind==='mini' && dy<=-36) perform('open',s);
    } else if (!s.moved && s.kind==='cover' && performance.now()-s.started<300) {
      const now = performance.now();
      if (previousTap && now-previousTap.time<330 && Math.hypot(s.x-previousTap.x,s.y-previousTap.y)<28) {
        previousTap=null; perform('toggle',s);
      } else previousTap={x:s.x,y:s.y,time:now};
    }
    if (guide.open && !passed) {
      const firstTap = step === 1 && previousTap && !s.moved;
      practiceMessage(firstTap ? 'Tap again in the same spot.' : retryHints[step]);
    }
    if (s.moved) block(s);
  }
  // Some mobile browsers hand a drag to the scroll container before pointermove.
  // Reserve only touches starting on the artwork or its practice copy.
  function keepCoverDrag(e) {
    if (e.touches.length === 1 && e.cancelable) e.preventDefault();
  }
  coverSurface.addEventListener('touchmove',keepCoverDrag,{passive:false});
  target.addEventListener('touchmove',e => {
    if (guide.open && target.dataset.surface === 'cover') keepCoverDrag(e);
  },{passive:false});
  document.addEventListener('pointerdown',down,true);
  document.addEventListener('pointermove',move,true);
  document.addEventListener('pointerup',up,true);
  document.addEventListener('pointercancel',() => {cancel();previousTap=null;},true);
  document.addEventListener('contextmenu',e => {
    if (e.isTrusted && contact && ['row','cover'].includes(contact.kind)) {
      e.preventDefault();e.stopImmediatePropagation();
    }
  },true);
  document.addEventListener('click',e => {
    if (e.detail && blockedClick?.until>performance.now() && blockedClick.node.contains(e.target)) {
      e.preventDefault(); e.stopImmediatePropagation();
    }
  },true);
  window.addEventListener('blur',cancel);
  function refresh() { document.body.classList.toggle('phone-touch-gestures',enabled()); cancel(); }
  matchMedia('(max-width:900px)').addEventListener('change',() => {
    refresh(); if (!enabled() && guide.open) guide.close();
  });
  refresh();
  return {practice,refresh};
};
