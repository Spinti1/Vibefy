// Generate a separate build tree from the immutable upstream release.
const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');
const commit = '17096259ac697cc7c70a593338808de05835f330';
const [checkout, output] = process.argv.slice(2);
if (!checkout || !output) throw Error('Usage: node prepare.cjs <upstream> <new directory>');
const git = (...args) => execFileSync('git', ['-C', checkout, ...args], {encoding:'utf8'});
if (git('rev-parse','HEAD').trim() !== commit) throw Error('Expected vi_radio v0.3.3-rc.1');
fs.mkdirSync(output);
function write(name, contents) {
  const file = path.join(output,name);
  fs.mkdirSync(path.dirname(file),{recursive:true});
  fs.writeFileSync(file,contents);
}
const read = file => git('show', commit + ':' + file);
write('LICENSE-vi_radio.txt',read('LICENSE'));
write('assets/icon.png',fs.readFileSync(path.join(__dirname,'../../web/public/assets/icon.png')));
write('asi/src/player.rs',fs.readFileSync(path.join(__dirname,'player.rs')));
for (const name of ['controller.rs','protocol.rs','keys.rs','tablet_bus.rs','tablet_overlay.rs','tablet_camera.rs','radio_job.rs']) {
  write('asi/src/'+name,fs.readFileSync(path.join(__dirname,name)));
}

// Vibefy provides media metadata directly. Never query Spotify's UI, files,
// preferences or mixer diagnostics. Don't install upstream Spotify updates.
const replacements = {
  'update.rs': `pub fn on_boot()->bool { true }
pub fn on_start()->bool { true }
pub fn on_unsupported() {}
pub fn launch() {}
pub fn start() {}
pub fn stop()->bool { true }`,
  'diag.rs': `pub struct Diag;
impl Diag {
    pub fn new() -> Self { Self }
    pub fn tick(&mut self, _: &mut crate::artists::Artists) {}
}`,
  'files.rs': `pub fn start(_: std::collections::HashSet<String>) {}
pub fn want(_: &str) {}
pub fn take_done() -> Vec<(String, f64, f64)> { Vec::new() }
pub fn stop() -> bool { true }`,
  'artists.rs': `pub struct Artists;
impl Artists {
    pub fn new() -> Self { Self }
    pub fn available(&self) -> bool { false }
    pub fn read(&mut self, _: &str, _: &str, _: &str) -> Option<Vec<String>> { None }
    pub fn local_bar(&mut self, _: &str) -> Option<bool> { None }
}
pub fn join(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} & {last}", rest.join(", ")),
    }
}`
};
for (const file of git('ls-tree','-r','--name-only',commit,'asi').trim().split('\n')) {
  const name = path.basename(file);
  let source = replacements[name] ?? read(file);
  function change(before, after, count=1) {
    if (source.split(before).length !== count+1) throw Error(file+' unexpected source near '+before);
    source = source.replaceAll(before,after);
  }
  if (name === 'lib.rs') {
    change('use windows_sys::Win32::System::SystemServices::{DLL_PROCESS_ATTACH, DLL_PROCESS_DETACH};','mod tablet_overlay; mod tablet_bus; mod tablet_camera; mod radio_job;\nuse windows_sys::Win32::System::SystemServices::{DLL_PROCESS_ATTACH, DLL_PROCESS_DETACH};');
    change('if !RUNNING.swap(true, Ordering::SeqCst) {','if !RUNNING.swap(true, Ordering::SeqCst) {');
    change('} else if reason == DLL_PROCESS_DETACH {','} else if reason == DLL_PROCESS_DETACH { if reserved.is_null() && ACTIVE.load(Ordering::SeqCst){tablet_overlay::register(hinst,false);}');
    change('INSTANCE = h; ACTIVE.store(true, Ordering::SeqCst);','INSTANCE = h; ACTIVE.store(true, Ordering::SeqCst); tablet_overlay::register(OUR_MODULE,true);');
    source += '\nmod player;\nmod protocol;\nmod controller;\nmod keys;\n';
    change('"Spotify"', '"Vibefy gta 6 radio"');
    change('"vi_radio.log"', '"vibefy_radio.log"');
    change('pub fn log(msg: &str) {', 'pub fn log(msg: &str) {\n    if !["radio:", "pad:", "beat:", "inject:", "guard:"].iter().any(|prefix| msg.starts_with(prefix)) { return; }\n    let cleaned = msg.replace("Spotify", "Vibefy"); let msg = &cleaned;');
  }
  if (name === 'songs.rs') change('"Spotify"', '"Vibefy gta 6 radio"');
  if (name === 'icon.rs') {
    // The pinned decoder now receives the Vibefy artwork in place of the upstream logo.
    change('b019615b7fd3b1c23531c7cfd9be1d501642f887399d83e9c39d7dc759f34e97',
           '16834ef20d553cfcf01af3fa9a72aa1adc1d150035300567291202883657a672');
    change('embedded decoder must preserve the working legacy icon byte for byte', 'Vibefy icon pixels changed');
  }
  if (name === 'Cargo.toml') change('"Win32_UI_WindowsAndMessaging"', '"Win32_UI_WindowsAndMessaging", "Win32_UI_Input_KeyboardAndMouse", "Win32_System_JobObjects"');
  if (name === 'hidpad.rs') {
    change('if b & 0x40 != 0 { x |= B; }','if report.get(at+1).is_some_and(|buttons| buttons & 1 != 0) { x |= 0x0100; }\n    if b & 0x40 != 0 { x |= B; }');
    change('if b & 0x40 != 0', 'if b & 0x20 != 0 { x |= 0x1000; }\n    if b & 0x80 != 0 { x |= 0x8000; }\n    if b & 0x40 != 0');
    change('Some(0));         // Cross and Triangle are not used','Some(0x9000)); // Cross and Triangle');
  }
  if (name === 'pad.rs') {
    change('fn game_in_front()', 'pub fn game_in_front()');
    change('enum Skip { Next, Previous }','enum Skip { Next, Previous, Channel, Toggle, Help, Softer, Louder, Suspend, Menu }');
    source = source.replace(/    let xi = xinput\(\);[\s\S]*?(?=#\[cfg\(test\)\])/, [
'    let mut keys = crate::keys::Keys::default();',
'    while !STOP.load(Ordering::SeqCst) {',
'        if let Some(key) = keys.poll(game_in_front(),Instant::now()) {',
'            let mut queue=presses(); queue.retain(|(t,_)|fresh(*t)); queue.push((Instant::now(),key));',
'        }',
'        std::thread::sleep(POLL);',
'    }',
'}',''
    ].join('\n'));
  }
  if (name === 'link.rs') {
    change('self.read_since = Some(Instant::now());','self.read_since = None;');
    change('id.to_string().to_lowercase().contains("spotify")','crate::player::is_vibefy(&id.to_string())',2);
    change('"vi_radio.toml"', '"vibefy_radio.toml"');
    change('toml_bool(&toml, "normalize_local_files").unwrap_or(true)', 'false');
    change('toml_bool(&toml, "album_art").unwrap_or(false)', 'toml_bool(&toml, "album_art").unwrap_or(true)');
    source = source.replaceAll('spotify=', 'vibefy=');
    // Transport is owned by Vibefy. Windows media sessions only supply artwork
    // and metadata. Never replay Play while a decoder is buffering.
    function replaceBlock(from, until, text) {
      const start = source.indexOf(from), end = source.indexOf(until,start);
      if (start < 0 || end < 0) throw Error('Expected upstream block: '+from);
      source = source.slice(0,start)+text+'\n'+source.slice(end);
    }

    change('by_radio || game_counts(plays, own, WORLD_RADIOS.load(Ordering::Relaxed))', 'crate::controller::audible(by_radio, plays, WORLD_RADIOS.load(Ordering::Relaxed))');
    change('let want = by_radio || by_game;', 'let want = crate::controller::audible(by_radio, plays, WORLD_RADIOS.load(Ordering::Relaxed));');
    change('            std::thread::sleep(Duration::from_millis(50));','            std::thread::sleep(Duration::from_millis(if l.radio.fast_poll() { 12 } else { 50 }));');
    change('if want_now() != l.last_want', 'if l.radio.fast_poll() || want_now() != l.last_want');
    change('struct Link {','struct Link {\n    radio: crate::controller::Controller,');
    change('let mut l = Link {','let mut l = Link { radio: crate::controller::Controller::new(),');
    change('let song = song_text(title, artist, self.all.as_deref());','let song = self.radio.display(song_text(title, artist, self.all.as_deref()));');
    replaceBlock('    fn pause_spotify(', '    fn state(', '');
    replaceBlock('    // unload: Spotify playing', '    #[cfg(feature = "dev")] crate::rec::shutdown();','    l.radio.shutdown();');
    replaceBlock('        let skips = crate::pad::take()', '        self.loud.file_measured', [
      '        let ready = crate::inject::installed() && crate::beat::available();\n        self.radio.poll(r != 0 && unsafe { rq(r + O_PLAYER_VEH) != 0 }, by_radio && ready, clone != 0 && cur == clone, want && ready, crate::pad::take());',
      '        self.last_want = want;',
      '        let routed = self.radio.connected && self.radio.routing() && ready;',
      '        self.vol.tick(routed);',
      '        if !self.radio.connected { self.publish_song("", ""); return Ok(()); }',
    ].join('\n'));
    replaceBlock('            if !skips.is_empty()', '        let props = s.TryGetMediaPropertiesAsync()', [
      '            self.publish_song("", "");',
      '            return Ok(());',
      '        };',
      '        let status = s.GetPlaybackInfo()?.PlaybackStatus()?;',
      '        let playing = status == Status::Playing;'
    ].join('\n'));
    replaceBlock('        // the station takes Spotify:', '        if !title.is_empty()', '        if title.is_empty() { self.publish_song("", ""); }');
    replaceBlock('        let via = if by_radio', '        Ok(())','');
    change('crate::inject::SpotifyVolume', 'crate::inject::RadioOutput', 2);
    change('if self.mgr.is_none() {','if self.radio.connected { self.publish_song("", ""); return Ok(()); }\n        if self.mgr.is_none() {');
    if (/Try(?:Play|Pause|SkipNext|SkipPrevious)Async/.test(source)) throw Error('Unexpected second transport');
  }
  if (name === 'beat.rs' || name === 'inject.rs') change('"Spotify.exe"', 'crate::player::PROCESS');
  if (name === 'inject.rs') {
    change('pub fn feeding() -> bool', [
      'pub fn radio_ready() -> bool {',
      '    feeding() && crate::beat::now_s() >= f64::from_bits(HOLD_UNTIL.load(Ordering::Acquire))',
      '}',
      'pub fn feeding() -> bool'
    ].join('\n'));
    change('let g = f(&GAIN);', 'let g = f(&GAIN) * crate::controller::gain();');
    // Keep the mixer and its overlap tests, replace the upstream desktop
    // session restoration and its exit guard with a radio-only output route.
    const fileHelper = source.indexOf('fn vol_file()');
    const processes = source.indexOf('pub(crate) fn spotify_pids()', fileHelper);
    const volume = source.indexOf('pub struct SpotifyVolume', processes);
    const tests = source.indexOf('    #[test]\n    fn overlap_episodes_are_logged',volume);
    const legacy = source.indexOf('    #[test]\n    fn saved_volume_legacy_and_muted',tests);
    if ([fileHelper,processes,volume,tests,legacy].includes(-1)) throw Error('Unexpected radio output structure');
    source = source.slice(0,fileHelper) + source.slice(processes,volume).replace(/\/\/\/ Spotify's volume while[^\n]*\n$/, '')
      + fs.readFileSync(path.join(__dirname,'radio_output.rs'),'utf8')
      + '\n#[cfg(test)]\nmod tests {\n' + source.slice(tests,legacy) + '}\n';
    if (/spawn_guard|vi_guard|restore_now|put_back|SetMute\(/.test(source)
        || (source.match(/\.SetMasterVolume\(/g)||[]).length !== 1
        || !source.includes('.SetMasterVolume(V_LOW,')) throw Error('Unsafe radio output path');
  }
  if (name === 'loud.rs') {
    const start = source.indexOf('pub(crate) fn spotify_prefs()');
    const end = source.indexOf('#[cfg(test)]',start);
    if (start<0 || end<0) throw Error('Expected preferences block');
    source = source.slice(0,start)+'pub(crate) fn spotify_prefs() -> Option<String> { None }\n'+source.slice(end);
  }
  write(file,require('./stations.cjs')(name,source));
}
write('asi/examples/check.rs',fs.readFileSync(path.join(__dirname,'check.rs')));
