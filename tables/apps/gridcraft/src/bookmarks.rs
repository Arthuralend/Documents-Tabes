//! Table in the Mac App Store's sandbox: the workbooks the user chose stay reachable.
//!
//! Each workbook Table opens or saves gets a security-scoped bookmark (`lexicon-sandbox`, as Write
//! keeps them), stored in `bookmarks.json` in the settings folder. At start they are resolved and
//! access is kept for the run, so recent workbooks open after a restart. Outside the sandbox and
//! off macOS this does nothing.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use gridcraft_engine::io::{base64_decode, base64_encode};

/// Most workbooks remembered; the oldest go first.
const MAX_BOOKMARKS: usize = 64;

/// Path → bookmark (base64), and the order they were remembered in (oldest first).
#[derive(Default)]
struct Store {
    marks: BTreeMap<String, String>,
    order: Vec<String>,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

fn file() -> Option<PathBuf> {
    super::config_dir().map(|d| d.join("bookmarks.json"))
}

fn read() -> Store {
    let Some(bytes) = file().and_then(|f| std::fs::read(f).ok()) else { return Store::default() };
    let Ok(list) = serde_json::from_slice::<Vec<(String, String)>>(&bytes) else { return Store::default() };
    let mut store = Store::default();
    for (path, mark) in list.into_iter().take(MAX_BOOKMARKS) {
        if !path.is_empty() && !store.marks.contains_key(&path) {
            store.order.push(path.clone());
            store.marks.insert(path, mark);
        }
    }
    store
}

fn write(store: &Store) {
    let list: Vec<(&String, &String)> = store.order.iter().filter_map(|p| store.marks.get(p).map(|m| (p, m))).collect();
    if let (Some(f), Ok(bytes)) = (file(), serde_json::to_vec(&list)) {
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = std::fs::write(&f, bytes) {
            log::warn!("bookmarks: cannot save {}: {e}", f.display());
        }
    }
}

/// Inside the App Store's sandbox (macOS sets this for every sandboxed process).
fn sandboxed() -> bool {
    cfg!(target_os = "macos") && std::env::var_os("APP_SANDBOX_CONTAINER_ID").is_some()
}

/// At start: regain access to every remembered workbook; stale bookmarks are made afresh.
pub fn restore_all() {
    if !sandboxed() {
        return;
    }
    let mut store = read();
    let mut changed = false;
    let paths: Vec<String> = store.order.clone();
    for path in paths {
        let Some(bytes) = store.marks.get(&path).and_then(|m| base64_decode(m)) else { continue };
        if let Some((now, stale)) = lexicon_sandbox::access(&bytes)
            && (stale || now != path)
            && let Some(fresh) = lexicon_sandbox::bookmark(&now)
        {
            store.marks.remove(&path);
            store.order.retain(|p| p != &path);
            store.order.push(now.clone());
            store.marks.insert(now, base64_encode(&fresh));
            changed = true;
        }
    }
    if changed {
        write(&store);
    }
    *STORE.lock().unwrap_or_else(|e| e.into_inner()) = Some(store);
}

/// Remember `path` (Table has access to it now: just opened or saved).
pub fn remember(path: &str) {
    if !sandboxed() || path.is_empty() {
        return;
    }
    let mut guard = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let store = guard.get_or_insert_with(read);
    if store.marks.contains_key(path) {
        return;
    }
    let Some(bytes) = lexicon_sandbox::bookmark(path) else { return };
    store.order.retain(|p| p != path);
    store.order.push(path.to_string());
    store.marks.insert(path.to_string(), base64_encode(&bytes));
    while store.order.len() > MAX_BOOKMARKS {
        let old = store.order.remove(0);
        store.marks.remove(&old);
    }
    write(store);
}

/// Remember every open workbook's file that is new since the last call.
pub fn remember_open(session: &gridcraft_engine::Session) {
    if !sandboxed() {
        return;
    }
    for path in session.documents().iter().filter_map(|d| d.path.as_deref()) {
        remember(path);
    }
}
