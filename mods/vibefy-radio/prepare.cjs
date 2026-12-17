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
    source += '\nmod player;\n';
    change('"Spotify"', '"Vibefy"');
    change('"vi_radio.log"', '"vibefy_radio.log"');
    change('pub fn log(msg: &str) {', 'pub fn log(msg: &str) {\n    if msg.starts_with("link:") || msg.starts_with("song") { return; }');
  }
  if (name === 'songs.rs') change('"Spotify"', '"Vibefy"');
  if (name === 'icon.rs') {
    // The pinned decoder now receives the Vibefy artwork in place of the upstream logo.
    change('b019615b7fd3b1c23531c7cfd9be1d501642f887399d83e9c39d7dc759f34e97',
           '16834ef20d553cfcf01af3fa9a72aa1adc1d150035300567291202883657a672');
    change('embedded decoder must preserve the working legacy icon byte for byte', 'Vibefy icon pixels changed');
  }
  if (name === 'link.rs') {
    change('self.read_since = Some(Instant::now());','self.read_since = None;');
    change('id.to_string().to_lowercase().contains("spotify")','crate::player::is_vibefy(&id.to_string())',2);
    change('"vi_radio.toml"', '"vibefy_radio.toml"');
    change('toml_bool(&toml, "normalize_local_files").unwrap_or(true)', 'false');
    change('toml_bool(&toml, "album_art").unwrap_or(false)', 'toml_bool(&toml, "album_art").unwrap_or(true)');
    source = source.replaceAll('spotify=', 'vibefy=');
  }
  if (name === 'beat.rs' || name === 'inject.rs') change('"Spotify.exe"', 'crate::player::PROCESS');
  if (name === 'inject.rs') change('"vi_radio_spotify_volume.txt"','"vi_radio_vibefy_volume.txt"');
  if (name === 'loud.rs') {
    const start = source.indexOf('pub(crate) fn spotify_prefs()');
    const end = source.indexOf('#[cfg(test)]',start);
    if (start<0 || end<0) throw Error('Expected preferences block');
    source = source.slice(0,start)+'pub(crate) fn spotify_prefs() -> Option<String> { None }\n'+source.slice(end);
  }
  write(file,source);
}
write('asi/examples/check.rs',fs.readFileSync(path.join(__dirname,'check.rs')));
