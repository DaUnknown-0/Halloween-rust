//! Corrections of a map without a release: `live/<key>.json` in the asset repository changes, adds and removes fields of the map file and brings
//! pictures of its own. The host loads the newest state and names it in his greeting; everybody else loads exactly that one, and only if it is
//! really part of the repository. The countdown waits for all of them (`peers`).
use crate::map::Def;
use crate::{art, choice, peers, VERSION};
use common::atlas::{self, Correction};
use common::now;
use game::*;
use il2::host::{self, Dir};
use il2::prelude::*;
use il2::task;
use kit::http::Request;
use kit::Json;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

crate::shared! {
    ENABLED: bool = ("LiveMaps", "Enabled", true, "Load map corrections from the asset repository (live/<map>.json). The host decides; everybody plays the host's state.");
    BRANCH: String = ("LiveMaps", "Branch", "main", "Branch the host reads the corrections from.");
    EXPORT: String = ("LiveMaps", "ExportFolder", "", "Developer: folder that receives <map>.base.json (the built map before corrections) at every map build. Empty = off.");
    LOCAL: String = ("LiveMaps", "LocalFolder", "", "Developer, Freeplay only: read live/<map>.json and live/files/<map>/ from this folder instead of the repository.");
}
/// What a map without corrections says in place of a checksum.
pub const NONE: &str = "none";
const OWN: &str = "DaUnknown-0/UnknownsAtlas-Assets";
const MAX_JSON: usize = 4 << 20;
const MAX_FILE: usize = 8 << 20;
const MAX_FILES: usize = 32;
type Res<T> = Result<T, String>;

struct Patch { sha: String, hash: String, raw: Vec<u8>, json: Json, files: Vec<(String, Rc<Vec<u8>>)> }
/// The same on its way from another thread.
struct Loaded { sha: String, hash: String, raw: Vec<u8>, files: Vec<(String, Vec<u8>)> }
impl Loaded { fn none(sha: &str) -> Loaded { Loaded { sha: sha.into(), hash: NONE.into(), raw: Vec::new(), files: Vec::new() } } }
struct State {
    repos: RefCell<Vec<(String, String)>>, have: RefCell<Vec<(String, Patch)>>,
    /// Maps with a download under way; one that began before the lobby changed counts no longer.
    jobs: RefCell<Vec<String>>, lobby: Cell<u32>,
    asked: RefCell<Vec<(String, f32)>>, tried: RefCell<Vec<String>>, warned: RefCell<Vec<String>>,
    /// Map, commit and checksum of the host.
    host: RefCell<Option<[String; 3]>>, next: Cell<f32>,
}
static S: MainCell<State> = MainCell::new(State {
    repos: RefCell::new(Vec::new()), have: RefCell::new(Vec::new()), jobs: RefCell::new(Vec::new()), lobby: Cell::new(0), asked: RefCell::new(Vec::new()), tried: RefCell::new(Vec::new()), warned: RefCell::new(Vec::new()),
    host: RefCell::new(None), next: Cell::new(0.0),
});
fn same(a: &str, b: &str) -> bool { a.eq_ignore_ascii_case(b) }
fn known(l: &RefCell<Vec<String>>, key: &str) -> bool { l.borrow().iter().any(|k| same(k, key)) }
fn note(l: &RefCell<Vec<String>>, key: &str) -> bool { let new = !known(l, key); if new { l.borrow_mut().push(key.into()); } new }
fn plain(s: &str, also: &str) -> bool { !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || also.contains(c)) }
fn hex(s: &str, n: usize) -> bool { s.len() == n && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)) }
fn short(s: &str) -> &str { if s.is_empty() { "-" } else { s.get(..8).unwrap_or(s) } }
fn setting(c: &'static crate::lead::Shared<String>) -> Option<String> { Some(c.get().trim().to_string()).filter(|s| !s.is_empty()) }
fn branch() -> String { setting(&BRANCH).unwrap_or_else(|| "main".into()) }

pub(crate) fn start() { if !crate::lead::here() { return; } for k in ["museum", "wald", "park", "amberhive", "train"] { S.repos.borrow_mut().push((k.into(), OWN.into())); } }
/// Where the corrections of a map come from.
pub fn source(key: &str) -> Option<String> { repo(key) }
fn repo(key: &str) -> Option<String> { S.repos.borrow().iter().find(|r| same(&r.0, key)).map(|r| r.1.clone()) }
/// Corrections for the map of another mod, from one of our repositories.
pub fn set_source(key: &str, from: &str) -> bool {
    if !plain(key, "_-") || !from.strip_prefix("DaUnknown-0/").is_some_and(|r| plain(r, "_.-")) { warning!("[Atlas/Live] live source for '{key}' refused ({from})"); return false; }
    S.repos.borrow_mut().retain(|r| !same(&r.0, key));
    S.repos.borrow_mut().push((key.into(), from.into()));
    true
}
/// What is loaded for the map of a guest.
pub(crate) fn hand_out(key: &str) -> Option<Correction> {
    let l = S.have.borrow();
    let p = &l.iter().find(|p| same(&p.0, key))?.1;
    Some(Correction { sha: p.sha.clone(), hash: p.hash.clone(), json: p.raw.clone(), files: p.files.iter().map(|f| (f.0.clone(), f.1.to_vec())).collect() })
}
/// The guest takes it.
pub(crate) fn fetch(key: &str) {
    let Some(c) = atlas::correction(key).filter(|c| hash_of(key).as_ref() != Some(&c.hash)) else { return };
    let mut touched: Vec<String> = c.files.iter().map(|f| f.0.clone()).collect();
    put(key, Loaded { sha: c.sha, hash: c.hash, raw: c.json, files: c.files }, &mut touched);
    touched.iter().for_each(|f| art::forget(f));
    choice::corrected();
}
/// Checksum of what is loaded; None while we do not know.
pub fn hash_of(key: &str) -> Option<String> { S.have.borrow().iter().find(|p| same(&p.0, key)).map(|p| p.1.hash.clone()).or_else(|| repo(key).is_none().then(|| NONE.into())) }
pub fn sha_of(key: &str) -> String { S.have.borrow().iter().find(|p| same(&p.0, key)).map(|p| p.1.sha.clone()).unwrap_or_default() }
/// The host is still looking for corrections.
pub fn host_pending(key: &str) -> bool { ENABLED.get() && repo(key).is_some() && !S.have.borrow().iter().any(|p| same(&p.0, key)) && !known(&S.tried, key) }
pub fn from_host(key: &str, sha: &str, hash: &str) {
    if key.is_empty() || hash.is_empty() || (hash != NONE && !(hex(sha, 40) && hex(hash, 64))) { return; }
    *S.host.borrow_mut() = Some([key, sha, hash].map(String::from));
}
/// A picture that came with the corrections of the chosen map, by its name without the ending.
pub fn image(name: &str) -> Option<Rc<Vec<u8>>> {
    let key = choice::key()?;
    S.have.borrow().iter().find(|p| same(&p.0, key))?.1.files.iter().find(|f| f.0.rsplit_once('.').is_some_and(|n| n.0 == name)).map(|f| f.1.clone())
}

patch! { LOBBY = GameStartManager::M_Start, (this: GameStartManager); when { crate::lead::here() } postfix { S.asked.borrow_mut().clear(); } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); when { crate::lead::here() } postfix {
    *S.host.borrow_mut() = None;
    S.lobby.set(S.lobby.get() + 1);
    S.jobs.borrow_mut().clear();
    S.asked.borrow_mut().clear();
    if !now::am_host() { S.tried.borrow_mut().clear(); }
} }
/// Was this asked less than `pause` seconds ago? If not, it is now.
fn asked(what: &str, pause: f32) -> bool {
    let (t, mut l) = (engine::real_time(), S.asked.borrow_mut());
    if let Some(a) = l.iter_mut().find(|a| same(&a.0, what)) { if t - a.1 < pause { return true; } a.1 = t; return false; }
    l.push((what.into(), t));
    false
}
every_frame! { TICK @8; while { crate::lead::here() && now::lobby_screen().is_some() } {
    let t = engine::real_time();
    if t < S.next.get() { return; }
    S.next.set(t + 0.2);
    if now::lobby_screen().is_some_and(|g| g.startState() == GameStartManager_StartingStates::Countdown) || (now::ship() && !now::free_play()) { return; }
    if let Err(e) = guard(look) { warning!("[Atlas/Live] tick: {e}"); }
} }
fn look() -> Option<()> {
    let key = choice::key().filter(|k| !known(&S.jobs, k))?;
    let repo = repo(key)?;
    if now::am_host() || now::free_play() {
        if !ENABLED.get() { if hash_of(key).as_deref() != Some(NONE) { store(key, Loaded::none("")); } return None; }
        if asked(key, 90.0) { return None; }
        let (branch, have) = (branch(), sha_of(key));
        load(key, None, move || newest(key, &repo, &branch, &have));
        return None;
    }
    let [of, sha, hash] = S.host.borrow().clone()?;
    if !same(&of, key) || hash_of(key).as_ref() == Some(&hash) { return None; }
    if hash == NONE { store(key, Loaded::none("")); return None; }
    if asked(&format!("{key}@{hash}"), 5.0) { return None; }
    let (branch, want) = (branch(), hash.clone());
    load(key, Some(hash), move || trusted(key, &repo, &sha, &want, &branch).map(Some));
    None
}
/// `want`: the checksum the host named.
fn load(key: &'static str, want: Option<String>, work: impl FnOnce() -> Res<Option<Loaded>> + Send + 'static) {
    note(&S.jobs, key);
    let lobby = S.lobby.get();
    task::spawn(async move {
        let r = kit::work(work).await.and_then(|r| r);
        if lobby != S.lobby.get() { return; }
        S.jobs.borrow_mut().retain(|k| k != key);
        note(&S.tried, key);
        match r {
            Ok(None) => (),
            Ok(Some(p)) if want.as_ref().is_some_and(|w| *w != p.hash) => warning!("[Atlas/Live] {key}: download does not match the host's state"),
            Ok(Some(p)) => store(key, p),
            Err(e) => {
                warning!("[Atlas/Live] {key}: {e}");
                if want.is_some() || S.have.borrow().iter().any(|p| same(&p.0, key)) { return; }
                let kept = kept(key);
                let line = if kept.is_some() { "Map corrections could not be checked, using the last known ones." } else { "Map corrections could not be loaded, this map is played without them." };
                store(key, kept.unwrap_or_else(|| Loaded::none("")));
                if !now::free_play() && note(&S.warned, key) { peers::notify(line); }
            }
        }
    });
}
fn store(key: &str, p: Loaded) {
    let old = hash_of(key);
    if !p.raw.is_empty() && hex(&p.sha, 40) {
        let (dir, sha, raw, files) = (folder(key), p.sha.clone(), p.raw.clone(), p.files.clone());
        std::thread::spawn(move || keep_files(&dir, &sha, &raw, &files));
    }
    let new = old.as_ref() != Some(&p.hash);
    let mut touched: Vec<String> = p.files.iter().map(|f| f.0.clone()).collect();
    put(key, p, &mut touched);
    if !new { return; }
    let l = S.have.borrow();
    if let Some((_, p)) = l.iter().find(|p| same(&p.0, key)) {
        if p.hash == NONE { info!("[Atlas/Live] {key}: no corrections (built-in map)"); } else { info!("[Atlas/Live] {key}: corrections {} loaded (commit {}, {} file(s))", short(&p.hash), short(&p.sha), p.files.len()); }
    }
    drop(l);
    touched.iter().for_each(|f| art::forget(f));
    choice::corrected();
    if let Some(g) = crate::maps::find(key).and_then(|e| e.of) { g.corrected(key); }
}
fn put(key: &str, p: Loaded, touched: &mut Vec<String>) {
    let json = tidy(&String::from_utf8_lossy(&p.raw));
    let json = if p.raw.is_empty() { Json::Null } else { Json::parse(&json).unwrap_or_else(|e| { error!("[Atlas/Live] {key}: {e}"); Json::Null }) };
    let mut l = S.have.borrow_mut();
    if let Some(i) = l.iter().position(|p| same(&p.0, key)) { touched.extend(l.remove(i).1.files.into_iter().map(|f| f.0)); }
    l.push((key.into(), Patch { sha: p.sha, hash: p.hash, raw: p.raw, json, files: p.files.into_iter().map(|(n, d)| (n, Rc::new(d))).collect() }));
}

// ---------------------------------------------------------------------------------------------- the repository, on another thread

static ASKED: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());
static TRUSTED: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// The interface of GitHub counts every question.
fn may_ask(what: String, pause: u64) -> bool {
    let mut l = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    if l.iter().any(|a| a.0 == what && a.1.elapsed() < Duration::from_secs(pause)) { return false; }
    l.retain(|a| a.0 != what);
    l.push((what, Instant::now()));
    true
}
fn ask(url: &str, limit: usize, accept: &str) -> Res<Option<Vec<u8>>> {
    let accept = [("Accept", accept)];
    let r = Request { url, agent: &format!("UnknownsAtlas/{}", VERSION.name()), headers: if accept[0].1.is_empty() { &[] } else { &accept }, silence: 15, limit, ..Default::default() }.send()?;
    match r.status { 404 => Ok(None), 200..300 => Ok(Some(r.body)), s => Err(format!("HTTP {s} for {url}")) }
}
fn get(url: &str, limit: usize) -> Res<Vec<u8>> { ask(url, limit, "")?.ok_or_else(|| format!("HTTP 404 for {url}")) }
fn raw(repo: &str, at: &str) -> String { format!("https://raw.githubusercontent.com/{repo}/{at}/live/") }
fn text(d: Vec<u8>) -> String { String::from_utf8_lossy(&d).into_owned() }
/// The line of a branch in what git answers: `003f<commit> refs/heads/main`.
fn head_in(refs: &str, branch: &str) -> Option<String> {
    let name = format!(" refs/heads/{branch}");
    refs.split('\n').filter_map(|l| { let l = l.split('\0').next()?.strip_suffix(&name)?; l.get(l.len().checked_sub(40)?..) }).find(|s| hex(s, 40)).map(String::from)
}
fn head(repo: &str, branch: &str) -> Res<String> { head_in(&text(get(&format!("https://github.com/{repo}.git/info/refs?service=git-upload-pack"), 4 << 20)?), branch).ok_or_else(|| format!("branch {branch} not found")) }
fn newest(key: &str, repo: &str, branch: &str, have: &str) -> Res<Option<Loaded>> {
    let sha = match head(repo, branch) {
        Ok(s) => s,
        Err(e) if !may_ask(format!("{repo}@{branch}"), 300) => return Err(format!("branch lookup failed: {e}")),
        Err(_) => text(ask(&format!("https://api.github.com/repos/{repo}/commits/{branch}"), 1024, "application/vnd.github.sha")?.unwrap_or_default()).trim().into(),
    };
    if !hex(&sha, 40) { return Err("commit lookup returned no commit".into()); }
    if sha == have { return Ok(None); }
    let Some(json) = ask(&format!("{}{key}.json", raw(repo, &sha)), MAX_JSON, "")? else { return Ok(Some(Loaded::none(&sha))) };
    read(&sha, json, |f| get(&format!("{}files/{key}/{f}", raw(repo, &sha)), MAX_FILE)).map(Some)
}
/// The state the host named, if it is one of ours.
fn trusted(key: &str, repo: &str, sha: &str, want: &str, branch: &str) -> Res<Loaded> {
    let id = format!("{repo}@{sha}");
    let mut json = None;
    if !TRUSTED.lock().unwrap_or_else(|e| e.into_inner()).contains(&id) {
        json = ask(&format!("{}{key}.json", raw(repo, "main")), MAX_JSON, "")?.filter(|j| kit::hex(&kit::sha256(j)) == want);
        if json.is_none() && !(on_branch(repo, sha, "main") || (branch != "main" && on_branch(repo, sha, branch))) { return Err(format!("the host names commit {}, which is not part of the official corrections", short(sha))); }
        TRUSTED.lock().unwrap_or_else(|e| e.into_inner()).push(id);
    }
    let json = match json { Some(j) => j, None => match ask(&format!("{}{key}.json", raw(repo, sha)), MAX_JSON, "")? { Some(j) => j, None => return Ok(Loaded::none(sha)) } };
    if kit::hex(&kit::sha256(&json)) != want { return Err("corrections differ from the host's".into()); }
    read(sha, json, |f| get(&format!("{}files/{key}/{f}", raw(repo, sha)), MAX_FILE))
}
fn on_branch(repo: &str, sha: &str, branch: &str) -> bool {
    head(repo, branch).is_ok_and(|h| h == sha)
        || get(&format!("https://github.com/{repo}/commits/{branch}.atom"), 2 << 20).is_ok_and(|f| text(f).contains(&format!("Commit/{sha}<")))
        || (may_ask(format!("{repo}@{sha}@{branch}"), 60)
            && get(&format!("https://api.github.com/repos/{repo}/compare/{sha}...{branch}?per_page=1"), MAX_JSON).ok().and_then(|d| Json::parse(&text(d)).ok()).is_some_and(|j| matches!(j["status"].str(), "ahead" | "identical")))
}
/// Checks everything the file promises.
fn read(sha: &str, raw: Vec<u8>, file: impl Fn(&str) -> Res<Vec<u8>>) -> Res<Loaded> {
    if raw.len() > MAX_JSON { return Err("corrections file too large".into()); }
    let j = Json::parse(&tidy(&String::from_utf8_lossy(&raw)))?;
    if j["format"].int() > 1 { return Err(format!("corrections format {} is newer than this Atlas", j["format"].int())); }
    let list = j["files"].map();
    if list.len() > MAX_FILES { return Err("too many files".into()); }
    let mut files = Vec::new();
    for (name, sum) in list {
        if !name.rsplit_once('.').is_some_and(|(n, x)| plain(n, "_.-") && (same(x, "png") || same(x, "jpg"))) { return Err(format!("file name not allowed: {name}")); }
        let d = file(name)?;
        if !same(&kit::hex(&kit::sha256(&d)), sum.str()) { return Err(format!("file {name} does not match its checksum")); }
        files.push((name.clone(), d));
    }
    Ok(Loaded { sha: sha.into(), hash: kit::hex(&kit::sha256(&raw)), raw, files })
}

// ---------------------------------------------------------------------------------------------- kept on the disk for when GitHub is silent

fn folder(key: &str) -> PathBuf { host::path(Dir::BepInEx).join("cache").join("UnknownsAtlas").join("live").join(key) }
fn keep_files(dir: &Path, sha: &str, raw: &[u8], files: &[(String, Vec<u8>)]) {
    let r = (|| {
        std::fs::create_dir_all(dir)?;
        let mark = dir.join("commit.txt");
        if mark.exists() { std::fs::remove_file(&mark)?; }
        for f in std::fs::read_dir(dir)?.flatten().filter(|f| f.path().is_file()) { std::fs::remove_file(f.path())?; }
        std::fs::write(dir.join("map.json"), raw)?;
        for (n, d) in files { std::fs::write(dir.join(n), d)?; }
        std::fs::write(mark, sha)
    })();
    if let Err(e) = r { warning!("[Atlas/Live] could not keep the corrections on disk: {e}"); }
}
fn kept(key: &str) -> Option<Loaded> {
    let dir = folder(key);
    let sha = std::fs::read_to_string(dir.join("commit.txt")).ok().map(|s| s.trim().to_string()).filter(|s| hex(s, 40))?;
    let file = |n: &str| std::fs::read(dir.join(n)).map_err(|e| e.to_string());
    file("map.json").and_then(|j| read(&sha, j, file)).map_err(|e| warning!("[Atlas/Live] {key}: kept corrections unreadable: {e}")).ok()
}

// ---------------------------------------------------------------------------------------------- into the map

/// The map file with its corrections.
pub fn apply(key: &str, map: Json) -> Res<Def> {
    if let Some(dir) = setting(&EXPORT) {
        let r = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(Path::new(&dir).join(format!("{key}.base.json")), map.write(true)));
        if let Err(e) = r { warning!("[Atlas/Live] export failed: {e}"); }
    }
    if let Some(dir) = setting(&LOCAL).filter(|_| ENABLED.get() && now::free_play()) {
        let dir = Path::new(&dir).join("live");
        let p = match std::fs::read(dir.join(format!("{key}.json"))) { Ok(j) => read("local", j, |f| std::fs::read(dir.join("files").join(key).join(f)).map_err(|e| e.to_string())), Err(_) => Ok(Loaded::none("local")) };
        match p { Ok(p) => put(key, p, &mut Vec::new()), Err(e) => warning!("[Atlas/Live] {key}: local corrections unreadable: {e}") }
    }
    let mut l = S.have.borrow_mut();
    let Some((_, p)) = l.iter_mut().find(|p| same(&p.0, key) && !p.1.json.is_null()) else { return Def::read(&map) };
    match correct(&map, &p.json).and_then(|(m, n)| Ok((Def::read(&m)?, n))) {
        Ok((d, n)) => { info!("[Atlas/Live] {key}: corrections {} applied ({n} field(s), {} file(s))", short(&p.hash), p.files.len()); Ok(d) }
        Err(e) => { error!("[Atlas/Live] {key}: corrections {} could not be applied, the map stays as built: {e}", short(&p.hash)); p.files.clear(); Def::read(&map) }
    }
}
/// `set` replaces fields, `add` appends to lists and objects, `remove` takes the last equal entry out of a list, or a member out of an object.
fn correct(map: &Json, patch: &Json) -> Res<(Json, usize)> {
    let mut m = map.clone();
    let mut touched: Vec<&str> = Vec::new();
    for (how, k, v) in ["set", "add", "remove"].into_iter().flat_map(|how| patch[how].map().iter().map(move |(k, v)| (how, k, v))) {
        if ["key", "format", "world", "resourceprefix"].iter().any(|f| same(f, k)) { continue; }
        if !touched.contains(&k.as_str()) { touched.push(k); }
        let mut to = m[k.as_str()].clone();
        match (how, v) {
            ("set", _) => to = v.clone(),
            ("add", Json::List(items)) => { if !matches!(to, Json::List(_)) { to = Json::List(Vec::new()); } if let Json::List(l) = &mut to { l.extend(items.iter().cloned()); } }
            ("add", Json::Map(items)) => for (k, v) in items { to.set(k, v.clone()); },
            ("remove", Json::List(items)) => for w in items { match &mut to {
                Json::List(l) => if let Some(i) = l.iter().rposition(|x| equal(x, w)) { l.remove(i); },
                Json::Map(o) => o.retain(|e| w.text() != Some(&e.0)),
                _ => (),
            } },
            _ => (),
        }
        m.set(k, to);
    }
    Ok((m, touched.len()))
}
/// Numbers may differ by the rounding of the editor.
fn equal(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Num(a), Json::Num(b)) => (a - b).abs() <= 0.01,
        (Json::List(a), Json::List(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| equal(a, b)),
        (Json::Map(a), Json::Map(o)) => a.len() == o.len() && a.iter().all(|(k, v)| b.has(k) && equal(v, &b[k.as_str()])),
        _ => a == b,
    }
}
/// These files are written by hand: comments and a comma behind the last entry are fine.
fn tidy(text: &str) -> String {
    let c: Vec<char> = text.chars().collect();
    let (mut out, mut i, mut quoted) = (String::with_capacity(text.len()), 0, false);
    while i < c.len() {
        let next = c.get(i + 1).copied().unwrap_or(' ');
        match c[i] {
            '\\' if quoted => { out.push(c[i]); out.push(next); i += 2; continue; }
            '"' => quoted = !quoted,
            '/' if !quoted && next == '/' => { while i < c.len() && c[i] != '\n' { i += 1; } continue; }
            '/' if !quoted && next == '*' => { i += 2; while i < c.len() && !(c[i] == '*' && c.get(i + 1) == Some(&'/')) { i += 1; } i += 2; continue; }
            ']' | '}' if !quoted => { let n = out.trim_end().len(); if out[..n].ends_with(',') { out.truncate(n - 1); } }
            _ => (),
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn j(s: &str) -> Json { Json::parse(&tidy(s)).unwrap() }
    #[test]
    fn corrections() {
        let map = j(r#"{"key":"museum","walls":[[0,0,1,1],[2,2,3,3],[0,0,1,1]],"props":{"a":1,"b":2},"spawn":[1,2]}"#);
        let patch = j(r#"{ // by hand
            "format": 1, "set": {"spawn": [3, 4.5], "key": "other"}, "add": {"walls": [[5,5,6,6]], "props": {"c": {"at": [1, 2]}, "a": 9}, "new": [1]}, /* two */
            "remove": {"walls": [[0.005,0,1,1], [9,9,9,9]], "props": ["b"]}, }"#);
        let (m, n) = correct(&map, &patch).unwrap();
        assert_eq!(n, 4);
        assert_eq!(m.write(false), r#"{"key":"museum","walls":[[0,0,1,1],[2,2,3,3],[5,5,6,6]],"props":{"a":9,"c":{"at":[1,2]}},"spawn":[3,4.5],"new":[1]}"#);
    }
    #[test]
    fn what_git_answers() {
        let (a, b) = ("a".repeat(40), "b".repeat(40));
        let refs = format!("001e# service=git-upload-pack\n0000015a{b} HEAD\0multi_ack symref=HEAD:refs/heads/main\n003f{b} refs/heads/main-old\n003d{a} refs/heads/main\n0000");
        assert_eq!(head_in(&refs, "main"), Some(a));
        assert_eq!(head_in(&refs, "live"), None);
    }
    #[test]
    fn only_what_was_promised() {
        let sum = kit::hex(&kit::sha256(b"x"));
        let file = |_: &str| Ok(b"x".to_vec());
        assert_eq!(read("s", format!(r#"{{"files":{{"museum_floor_1.png":"{}"}}}}"#, sum.to_uppercase()).into_bytes(), file).unwrap().files.len(), 1);
        for bad in [format!(r#"{{"files":{{"../x.png":"{sum}"}}}}"#), format!(r#"{{"files":{{"x.dll":"{sum}"}}}}"#), r#"{"files":{"x.png":"00"}}"#.into(), r#"{"format":2}"#.into()] { assert!(read("s", bad.into_bytes(), file).is_err()); }
    }
}
