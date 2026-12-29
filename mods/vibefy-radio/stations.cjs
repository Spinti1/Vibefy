// Reuse the pinned radio's station and UI templates. Both stations use one
// audio renderer, one radio worker and independent wheel artwork slots.
module.exports = function stations(file, source) {
  function edit(a,b,count=1) {
    if(source.split(a).length !== count+1) throw Error(file+' station template changed: '+a);
    source=source.replaceAll(a,()=>b);
  }
  function duplicate(start,end,rename) {
    const i=source.indexOf(start), j=source.indexOf(end,i);
    if(i<0||j<=i)throw Error(file+' missing station template: '+start);
    source=source.slice(0,j)+rename(source.slice(i,j))+source.slice(j);
  }
  if(file==='setup.rs'){
    edit('pub const TEMPLATE:',`pub const CUT_HASH: u32 = 0xaaf46235;
pub const CUT_NAME: u32 = 0xc07d1e4c;
pub static CUTS: AtomicUsize = AtomicUsize::new(0);
static CUT_ROW: AtomicUsize = AtomicUsize::new(0);
pub static ONLY_CUTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn dual() -> bool { CUTS.load(Ordering::Acquire) != 0 }
pub fn is_cut(s: usize) -> bool { s != 0 && (s == CUTS.load(Ordering::Acquire) || (ONLY_CUTS.load(Ordering::Acquire) && s == CLONE.load(Ordering::Acquire))) }
pub fn ours(s: usize) -> bool { s != 0 && (s == CLONE.load(Ordering::Acquire) || is_cut(s)) }
pub const TEMPLATE:`);
    const i=source.indexOf('pub unsafe fn add_station('), end=source.indexOf('\n}',i);
    if(i<0||end<i)throw Error('Missing station factory');
    const template=source.slice(i,end);
    edit(template,template.replace('    if let Some((i, s))',`    add_named(r, RC_HASH, &CLONE)
}
pub unsafe fn add_cuts(r: usize) -> Result<usize, String> {
    add_named(r, CUT_HASH, &CUTS)
}
unsafe fn add_named(r: usize, hash: u32, slot: &AtomicUsize) -> Result<usize, String> {
    if let Some((i, s))`).replaceAll('find_in_list(r, RC_HASH)','find_in_list(r, hash)').replaceAll('8, RC_HASH);','8, hash);').replaceAll('CLONE.store','slot.store'));
    if(!source.includes('find_in_list(r, hash)') || !source.includes('AS_OFF + 8, hash)')) throw Error('Station lookup and registration must use the same id');
    edit('let ours = ROW.load(Ordering::Acquire);','let ours = if hash == CUT_HASH { &CUT_ROW } else { &ROW }.load(Ordering::Acquire);');
    edit('if hash == RC_HASH && ours != 0','if (hash == RC_HASH || hash == CUT_HASH) && ours != 0');
    edit('            ROW.store(m, Ordering::SeqCst);', `            ROW.store(m, Ordering::SeqCst);
            let mut other = [0u64; 3];
            let j = other.as_mut_ptr() as usize;
            wd(j, CUT_HASH); wd(j+4, CUT_NAME);
            CUT_ROW.store(j, Ordering::Release);
            let second = run(row_scan, tab, 3, CUT_HASH);
            CUT_ROW.store(0, Ordering::Release);
            assert_eq!(rd(second.as_ptr() as usize), CUT_HASH);
            assert_eq!(rd(second.as_ptr() as usize+4), CUT_NAME);`);
    duplicate('    let mut row = ROW.load(Ordering::SeqCst);','    // our name\'s text block:',s=>
      '    if CUTS.load(Ordering::Acquire) != 0 {\n'+s.replaceAll('ROW.', 'CUT_ROW.').replaceAll('RC_HASH','CUT_HASH').replaceAll('NAME_KEY','CUT_NAME').replaceAll('crate::icon::OWN_KEY','crate::icon::cuts::OWN_KEY')+'    }\n');
  }
  if(file==='lib.rs') {
    edit('setup::write_name(clone + setup::NAME_OFF, "Vibefy gta 6 radio");','setup::write_name(clone + setup::NAME_OFF, if cuts_only { "JuiceWrld_Vault gta 6 radio" } else { "Vibefy gta 6 radio" });');
    edit('    // the music guard first:',`    let cuts_enabled = our_dir().join("JuiceVault_Cuts_Radio.asi").is_file();
    let cuts_only = cuts_enabled && !our_dir().join("Vibefy_Radio.asi").is_file();
    setup::ONLY_CUTS.store(cuts_only, Ordering::Release);
    if cuts_enabled && !cuts_only {
        match setup::add_cuts(r) {
            Ok(cuts) => {
                setup::write_name(cuts + setup::NAME_OFF, "JuiceWrld_Vault gta 6 radio");
                log("radio: JuiceWrld_Vault gta 6 radio registered");
            }
            Err(e) => log(&format!("radio: Cuts wheel slot unavailable: {e}")),
        }
    }
    // the music guard first:`);
  }
  if(file==='icon.rs') {
    // Use the same tested cover renderer with its own image state for each station.
    const part=(a,b)=>{ const i=source.indexOf(a), j=source.indexOf(b,i); if(i<0||j<=i)throw Error(a);return source.slice(i,j); };
    const storage=part('pub static TEX:', 'static IMAGE:').replace('static ENTRY:', 'pub(super) static ENTRY:').replace('static ICON_BUF:', 'pub(super) static ICON_BUF:');
    const renderer=part('pub fn show_art(', 'unsafe fn make_entry(');
    const frame=part('pub unsafe fn keep(', '/// A valid legacy/custom');
    const art=part('static ART:', 'const MAX_COVERS:');
    edit('if key == OWN_KEY {','if key == OWN_KEY || key == cuts::OWN_KEY {');
    edit('let e = ENTRY.load(Ordering::Acquire);','let e = if key == cuts::OWN_KEY { &cuts::ENTRY } else { &ENTRY }.load(Ordering::Acquire);');
    edit('&& rq(obj as usize + 8) as u64 == OWN_KEY','&& matches!(rq(obj as usize + 8) as u64, OWN_KEY | cuts::OWN_KEY)');
    edit('    ICON_BUF.store(buf, Ordering::SeqCst);','    if crate::setup::dual() { cuts::ICON_BUF.store(buf, Ordering::SeqCst); }\n    ICON_BUF.store(buf, Ordering::SeqCst);');
    edit('pub unsafe fn keep(image: usize) {','pub unsafe fn keep(image: usize) { if crate::setup::dual() { cuts::keep(image); }');
    edit('const MAX_COVERS: usize = 32;', 'const MAX_COVERS: usize = 16;');
    source+='\npub mod cuts { use super::*; pub const OWN_KEY: u64 = super::OWN_KEY ^ 0x4a564355;\n'+storage+art+renderer+frame+'\n}\n';
  }
  if(file==='songs.rs') {
    edit('static NAME_OBJ:', 'static CUT_NAME_OBJ: AtomicUsize = AtomicUsize::new(0);\nstatic NAME_OBJ:');
    edit('if key == crate::setup::NAME_KEY {','if key == crate::setup::NAME_KEY || key == crate::setup::CUT_NAME {');
    edit('let o = NAME_OBJ.load(Ordering::Relaxed);','let o = if key == crate::setup::CUT_NAME { &CUT_NAME_OBJ } else { &NAME_OBJ }.load(Ordering::Acquire);');
    duplicate('    std::ptr::write_unaligned(nobj as', '    write_buf(tbuf,',s=>
      `    let cut = crate::setup::CUTS.load(Ordering::Acquire);
    if cut != 0 {
        let nobj = data + 0x30;
        let name_buf = cut + crate::setup::NAME_OFF;
`+s+'        CUT_NAME_OBJ.store(nobj, Ordering::Release);\n    }\n');
    edit('current_station(r) == clone','crate::setup::ours(current_station(r))');
    edit('rq(em + EM_STATION) == clone','crate::setup::ours(rq(em + EM_STATION))');
  }
  if(file==='link.rs'){
    edit('cur == clone','crate::setup::ours(cur)',3);
    edit('cur != clone','!crate::setup::ours(cur)',2);
    edit('        let by_radio = clone != 0',`        if crate::setup::ours(cur) {
            self.radio.wheel_cuts = crate::setup::is_cut(cur);
            crate::inject::select_station(cur);
        }
        let by_radio = clone != 0`);
  }
  if(file==='inject.rs'){
    edit('static CLONE: AtomicUsize',`pub fn select_station(station: usize) {
    if installed() && crate::setup::ours(station) { CLONE.store(station, Ordering::Release); }
}
static CLONE: AtomicUsize`);
  }
  return source;
};
