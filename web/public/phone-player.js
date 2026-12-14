'use strict';
(() => {
  if (window.vibefyNativeInfo?.platform === 'android' || window.VibefyMobile) {
    document.title = 'Vibefy';
    const edition = document.getElementById('player-edition');
    const version = window.vibefyNativeInfo?.version;
    if (edition) edition.textContent = 'Vibefy for Android' + (version ? ' · ' + version : '');
    const clear = document.querySelector('#clear-data-dialog h2');
    if (clear) clear.textContent = 'Clear app data?';
  }
  // Colour roles follow src/theme.rs and the bundled fastframe-theme palettes.
  const palettes = {
    "Dark": ["dark", "#0f1114", "#15181c", "#1d2127", "#2a3038", "#f2f4f6", "#a9b1bc", "#13f3cf", "#061716"],
    "Light": ["light", "#f8f9fb", "#ffffff", "#eef0f3", "#dde1e6", "#14171a", "#535b66", "#00a59b", "#ffffff"],
    "Catppuccin Latte": ["light", "#eff1f5", "#eaecf1", "#e2e4ea", "#ced1d9", "#4c4f69", "#7d8093", "#1e66f5", "#eff1f5"],
    "Catppuccin": ["dark", "#1e1e2e", "#232434", "#2c2d3e", "#414356", "#cdd6f4", "#999fb9", "#89b4fa", "#1e1e2e"],
    "Nord": ["dark", "#2e3440", "#333945", "#3c424e", "#505662", "#d8dee9", "#a5abb6", "#81a1c1", "#2e3440"],
    "Ristretto": ["dark", "#2c2525", "#322a2a", "#3b3334", "#514949", "#e6d9db", "#aea3a4", "#f38d70", "#2c2525"],
    "Rose Pine Dawn": ["light", "#faf4ed", "#fffaf3", "#f2e9e1", "#dfdad9", "#575279", "#797593", "#907aa9", "#faf4ed"],
    "Rose Pine Moon": ["dark", "#232136", "#2a273f", "#393552", "#44415a", "#e0def4", "#908caa", "#c4a7e7", "#232136"],
    "Rose Pine": ["dark", "#191724", "#1f1d2e", "#26233a", "#403d52", "#e0def4", "#908caa", "#c4a7e7", "#191724"],
    "Tokyo Night": ["dark", "#1a1b26", "#1e202b", "#252734", "#373949", "#a9b1d6", "#7e84a1", "#7aa2f7", "#1a1b26"]
  };
  const $ = id => document.getElementById(id);
  const phone = matchMedia('(max-width:900px)');
  const systemLight = matchMedia('(prefers-color-scheme:light)');
  const reduced = matchMedia('(prefers-reduced-motion:reduce)');
  const settingsKey = 'vibefy-phone-appearance-v1';
  const roles = ['window','panel','surface','line','ink','muted','accent','on-accent'];
  const desktopRoles = ['window','panel','surface','outline','text','secondary','accent','on_accent'];
  const prefs = {theme:'System', layout:'grid', glow:true, gestures:true, customThemes:{}};
  function readPalette(data) {
    if (!data || !['light','dark'].includes(data.base) || !data.colors) return null;
    const defaults = palettes[data.base === 'dark' ? 'Dark' : 'Light'];
    const colors = desktopRoles.map((key,i)=>data.colors[key] ?? defaults[i+1]);
    return colors.every(color=>typeof color==='string' && /^#[0-9a-f]{6}$/i.test(color)) ? [data.base,...colors] : null;
  }
  try {
    const saved = JSON.parse(localStorage.getItem(settingsKey)) || {};
    for (const [label,data] of Object.entries(saved.customThemes || {})) {
      const palette = readPalette(data);
      if (label.startsWith('Custom · ') && label.length<=61 && palette) {
        prefs.customThemes[label]=data;
        palettes[label]=palette;
      }
    }
    if (Object.hasOwn(palettes,saved.theme)) prefs.theme = saved.theme;
    if (saved.layout === 'list') prefs.layout = 'list';
    for (const key of ['glow','gestures']) if (typeof saved[key] === 'boolean') prefs[key] = saved[key];
  } catch {}
  const body = document.body;
  const dialog = $('now-dialog'), mini = $('mini-player'), art = dialog.querySelector('.now-artwork');
  const theme = $('phone-theme'), guideButton = $('phone-guide-replay');
  const settings = $('settings-dialog');
  let initialized = false, previousTrack, themeChange;

  function persist() {
    try { localStorage.setItem(settingsKey,JSON.stringify(prefs)); } catch {}
  }
  function applyTheme() {
    const palette = palettes[prefs.theme] || palettes[systemLight.matches ? 'Light' : 'Dark'];
    roles.forEach((role,i) => body.style.setProperty('--phone-'+role,palette[i+1]));
    body.dataset.phoneScheme = palette[0];
    document.querySelector('meta[name="theme-color"]').content = palette[1];
  }
  function revealTheme() {
    if (!phone.matches) return;
    if (!document.startViewTransition || reduced.matches || window.vibefyPreferences?.reducedMotion) {
      applyTheme();
      return;
    }
    themeChange?.skipTransition();
    document.documentElement.classList.add('phone-theme-reveal');
    const transition = document.startViewTransition(applyTheme);
    themeChange = transition;
    transition.finished.finally(() => {
      if (themeChange === transition) document.documentElement.classList.remove('phone-theme-reveal');
    });
  }
  function trackDetails() {
    if (!phone.matches) return;
    const t = window.vibefyPlayerBridge?.snapshot().track;
    if (t === previousTrack) return;
    previousTrack = t;
    $('phone-track-details').hidden = !t;
    $('phone-record-source').textContent = !t ? '' : t.id.startsWith('jv:') ? 'JuiceVault' :
      t.id.startsWith('sc:') ? 'SoundCloud' : t.id.startsWith('audio:') ? 'Audio catalogue' :
      t.id.startsWith('spotify:') ? 'Spotify import' : 'YouTube Music';
    $('phone-record-album').textContent = t?.album || '';
    const image = t?.image;
    if (image && image !== '/assets/icon.png') dialog.style.setProperty('--record-art','url('+JSON.stringify(image)+')');
    else dialog.style.removeProperty('--record-art');
  }
  function watchSearchKeyboard() {
    let width = innerWidth, restingHeight = innerHeight;
    const viewport = window.visualViewport;
    const touchScreen = matchMedia('(pointer:coarse)');
    function measure() {
      const searching = document.activeElement === $('query') || document.activeElement === $('header-query');
      const visibleHeight = viewport?.height ?? innerHeight;
      if (width !== innerWidth || !searching) {
        width = innerWidth;
        restingHeight = innerHeight;
      }
      const open = phone.matches && touchScreen.matches && searching && Math.max(restingHeight,innerHeight)-visibleHeight > 120;
      body.classList.toggle('phone-search-keyboard',open);
      if (open) body.style.setProperty('--phone-keyboard-inset',Math.max(0,innerHeight-visibleHeight-(viewport?.offsetTop || 0))+'px');
      else body.style.removeProperty('--phone-keyboard-inset');
    }
    window.addEventListener('resize',measure);
    viewport?.addEventListener('resize',measure);
    document.addEventListener('focusin',measure);
    document.addEventListener('focusout',()=>queueMicrotask(measure));
  }
  // Keep platform menus available in the desktop browser as well as on phones.
  {
    const panel = $('account-dialog');
    const list = $('platform-youtube-lists');
    function fillLibrary() {
      if (!panel.open) return;
      const bridge=window.vibefyWebLibrary;
      if (!bridge) return;
      const rows=document.createDocumentFragment();
      function addRow(title, note, open) {
        const button=document.createElement('button');
        button.type='button';button.className='platform-playlist';
        const strong=document.createElement('strong'),small=document.createElement('small');
        strong.textContent=title;small.textContent=note;
        button.append(strong,small);button.onclick=()=>{panel.close();open();};rows.append(button);
      }
      for(const c of bridge.collections()) {
        if(c.hidden || !c.id.startsWith('youtube:'))continue;
        addRow(c.title,c.tracks.length+' songs',()=>bridge.open(c.id));
      }
      {
        const sync=$('youtube-sync-lists'),account=window.vibefyYouTube;
        const copies=bridge.collections().filter(c=>!c.hidden && !c.shared?.follow && !c.id.startsWith('youtube:'));
        $('youtube-sync-options').hidden=!account?.connected || !copies.length;
        sync.replaceChildren();
        if(account?.connected) for(const c of copies){
          const button=document.createElement('button');button.type='button';button.className='platform-playlist';
          const title=document.createElement('strong'),verb=document.createElement('small');
          title.textContent=c.title;verb.textContent=c.youtubeId?'Update copy':'Save copy';button.append(title,verb);
          button.onclick=async()=>{
            if(button.disabled)return;button.disabled=true;
            const feedback=$('youtube-sync-feedback');feedback.textContent='Saving…';
            try{await account.save(c);feedback.textContent='YouTube copy updated.';verb.textContent='Update copy';}
            catch(error){feedback.textContent=error.message;}finally{button.disabled=false;}
          };sync.append(button);
        }
      }
      if(!rows.childNodes.length){
        const hint=document.createElement('p');hint.className='fine-print';
        hint.textContent='Your saved YouTube playlists appear here.';
        rows.append(hint);
      }
      list.replaceChildren(rows);
    }
    window.addEventListener('vibefy-account',fillLibrary);
    const remoteChanges=new MutationObserver(fillLibrary);
    new MutationObserver(()=>{
      remoteChanges.disconnect();
      if(panel.open){fillLibrary();remoteChanges.observe($('youtube-playlists'),{childList:true});}
    }).observe(panel,{attributes:true,attributeFilter:['open']});
    panel.querySelector('[data-platform-import]').addEventListener('click',()=>panel.close(),{capture:true});
  }
  function init() {
    initialized = true;
    for (const label of ['System',...Object.keys(palettes)]) theme.add(new Option(label,label));
    const importOption = new Option('Import desktop theme…','import');
    theme.add(importOption);
    const fileInput = $('phone-theme-file'), themeError = $('phone-theme-error');
    theme.value = prefs.theme;
    theme.onchange = () => {
      themeError.hidden=true;
      if (theme.value==='import') {theme.value=prefs.theme;fileInput.click();return;}
      prefs.theme=theme.value;persist();revealTheme();
    };
    fileInput.onchange = async () => {
      const file=fileInput.files[0];
      if (!file) return;
      try {
        if (file.size>65536) throw new Error();
        const palette=readPalette(JSON.parse(await file.text()));
        if (!palette) throw new Error();
        const label='Custom · '+(file.name.replace(/\.json$/i,'').trim().slice(0,50)||'Theme');
        if (!Object.hasOwn(palettes,label)) theme.add(new Option(label,label),importOption);
        palettes[label]=palette;
        prefs.customThemes[label]={base:palette[0],colors:Object.fromEntries(desktopRoles.map((key,i)=>[key,palette[i+1]]))};
        prefs.theme=theme.value=label;persist();revealTheme();
      } catch {
        themeError.textContent='Choose a Vibefy desktop theme JSON file (up to 64 KB).';themeError.hidden=false;
      }
      fileInput.value='';
    };
    $('phone-library-layout').value=prefs.layout;
    body.dataset.phoneLayout=prefs.layout;
    $('phone-library-layout').onchange=e=>{body.dataset.phoneLayout=prefs.layout=e.target.value;persist();};
    $('phone-art-glow').checked=prefs.glow;
    body.classList.toggle('phone-art-glow',prefs.glow);
    $('phone-art-glow').onchange=e=>{prefs.glow=e.target.checked;body.classList.toggle('phone-art-glow',prefs.glow);persist();};
    $('phone-gestures').checked=prefs.gestures;
    const gestures = window.vibefyPhoneGestures(() => phone.matches && prefs.gestures);
    $('phone-gestures').onchange = e => {
      prefs.gestures = e.target.checked;
      gestures.refresh();
      persist();
    };
    guideButton.onclick = gestures.practice;
    const updateNavigation = () => {
      const current = body.dataset.page === 'search' ? 'search' : 'home';
      for (const button of $('phone-dock').querySelectorAll('button')) {
        if (button.dataset.page === current) button.setAttribute('aria-current','page');
        else button.removeAttribute('aria-current');
      }
    };
    new MutationObserver(updateNavigation).observe(body,{attributes:true,attributeFilter:['data-page']});
    updateNavigation();
    const measure = () => {
      const height = mini.getBoundingClientRect().height;
      body.style.setProperty('--mini-lift',height>0 ? Math.ceil(height+8)+'px' : '0px');
    };
    new ResizeObserver(measure).observe(mini);measure();
    const searchStatus=$('search-status'), results=$('results');
    const searchBusy=()=>results.classList.toggle('phone-search-busy',searchStatus.textContent==='Searching…');
    new MutationObserver(searchBusy).observe(searchStatus,{childList:true,characterData:true,subtree:true});searchBusy();
    const playStatus=$('playback-status');
    const buffering=()=>body.classList.toggle('phone-buffering',/^(Loading|Buffering|Finding this recording)/.test(playStatus.textContent));
    new MutationObserver(buffering).observe(playStatus,{childList:true,subtree:true});buffering();
    watchSearchKeyboard();trackDetails();
    document.addEventListener('vibefy-playback',trackDetails);
    const groups = [...settings.querySelectorAll(':scope > .settings-group')];
    for (const [index,group] of groups.entries()) {
      const heading = group.querySelector('h3');
      if(!heading)continue;
      const caption = document.createElement('span');caption.textContent=heading.textContent;
      caption.className='desktop-setting-title';
      const button = document.createElement('button');button.type='button';button.className='phone-section-toggle';
      button.textContent=heading.textContent;heading.replaceChildren(caption,button);
      const content=document.createElement('div');content.id='phone-settings-group-'+index;
      while(heading.nextSibling)content.append(heading.nextSibling);
      group.append(content);button.setAttribute('aria-controls',content.id);
      function expand(open){group.classList.toggle('phone-folded',!open);button.setAttribute('aria-expanded',String(open));}
      button.onclick=()=>expand(button.getAttribute('aria-expanded')!=='true');
      expand(index===0);
    }
  }
  function layout() {
    if(phone.matches){if(!initialized)init();applyTheme();trackDetails();}
    else document.querySelector('meta[name="theme-color"]').content='#101412';
  }
  layout();phone.addEventListener('change',layout);
  systemLight.addEventListener('change',()=>{if(prefs.theme==='System')revealTheme();});
  $('phone-launch').remove();
})();
