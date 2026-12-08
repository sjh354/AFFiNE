//! On-disk SQLite archive reading, staging, restore preparation, and path-traversal guards.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    future::Future,
    io::Write as _,
    path::{Path, PathBuf},
    sync::Arc,
    time::UNIX_EPOCH,
};

use affine_client::block_search::{remove_sidecar, sidecar_path};
use affine_desktop::{
    DesktopAppState, LOCAL_REGISTRY_WORKSPACE_ID, StoredDocs, doc_store::ArchivedWorkspace,
};
use affine_store::{
    sqlite::{DocRecord, SetBlob, SqliteDocStorage, millis_to_naive_utc},
    workspace_db::root_doc::WorkspaceRootDoc,
};
use anyhow::{Context as _, Result, anyhow, ensure};
use blocksuite_playground_doc::try_random_client_id;
use futures::channel::oneshot;
use serde::{Deserialize, Serialize};
use ui_tokens::ThemeMode;

use crate::local_host::{PendingWrite, workspace_path, workspace_registry};

pub(super) const ARCHIVE_DIR: &str = "deleted-workspaces";
pub(super) const ARCHIVE_DB_FILE: &str = "storage.db";
pub(super) const ARCHIVE_META_FILE: &str = "archive-meta.json";
pub(super) const RESTORE_INTENT_FILE: &str = ".restore-intent.json";
const MAX_ARCHIVE_ID_BYTES: usize = 256;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct RestoreIntent {
    pub(super) archive_id: String,
    pub(super) target_workspace_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct ArchiveMeta {
    pub(super) original_workspace_id: String,
    pub(super) name: String,
    pub(super) archived_at_ms: i64,
    pub(super) doc_count: usize,
}

pub(super) struct TempDirGuard(pub(super) Option<PathBuf>);
impl Drop for TempDirGuard {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            let _ = fs::remove_dir_all(path);
        }
    }
}

pub(super) struct TempFileGuard(pub(super) Option<PathBuf>);
impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            remove_sqlite_and_sidecars(&path);
        }
    }
}

pub(super) struct PreparedRestore {
    pub(super) orig_id: String,
    pub(super) new_id: String,
    pub(super) name: String,
    pub(super) docs: StoredDocs,
    pub(super) blobs: BTreeMap<String, Arc<Vec<u8>>>,
    pub(super) target_path: PathBuf,
    pub(super) staged_archive_dir: PathBuf,
    pub(super) original_archive_dir: PathBuf,
    pub(super) committed: bool,
}

impl Drop for PreparedRestore {
    fn drop(&mut self) {
        if !self.committed {
            remove_sqlite_and_sidecars(&self.target_path);
            if self.staged_archive_dir.exists()
                && !self.original_archive_dir.exists()
                && fs::rename(&self.staged_archive_dir, &self.original_archive_dir).is_ok()
            {
                let _ = fs::remove_file(self.original_archive_dir.join(RESTORE_INTENT_FILE));
                sync_parent_dir(&self.original_archive_dir);
            }
        }
    }
}

struct TempIntentGuard(Option<PathBuf>);
impl Drop for TempIntentGuard {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            let _ = fs::remove_file(path);
        }
    }
}

pub(super) fn is_regular_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| !m.file_type().is_symlink() && m.is_file())
}

pub(super) fn sync_parent_dir(path: &Path) {
    if let Some(parent) = path.parent()
        && let Ok(dir) = fs::File::open(parent)
    {
        let _ = dir.sync_all();
    }
}

fn cleanup_orphan_restore_temps(data_dir: &Path) {
    let Ok(probe) = workspace_path(data_dir, "probe") else {
        return;
    };
    let Some(local_dir) = probe.parent() else {
        return;
    };
    if !local_dir.is_dir()
        || fs::symlink_metadata(local_dir).is_ok_and(|m| m.file_type().is_symlink())
    {
        return;
    }
    let Ok(entries) = fs::read_dir(local_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() || !ft.is_file() || !name.contains(".db.restore-") {
            continue;
        }
        if name.ends_with("-wal")
            || name.ends_with("-shm")
            || name.ends_with(".memidx")
            || name.ends_with(".memidx.tmp")
        {
            let _ = fs::remove_file(entry.path());
        } else {
            remove_sqlite_and_sidecars(&entry.path());
        }
    }
}

/// Recover interrupted restore operations after a hard exit: remove crash orphans and either
/// drop `.restoring-*` once `target_workspace_id` is registered with its DB file on disk, or
/// remove the orphan DB and move the archive back.
pub(super) fn recover_interrupted_restores(
    root: &Path,
    data_dir: &Path,
    known_ids: &BTreeSet<String>,
) -> Result<()> {
    cleanup_orphan_restore_temps(data_dir);
    if !root.exists() {
        return Ok(());
    }
    let root_meta = fs::symlink_metadata(root)?;
    if root_meta.file_type().is_symlink() || !root_meta.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(root)?.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() || !ft.is_dir() {
            continue;
        }
        let path = entry.path();
        if name.starts_with(".staging-") {
            let _ = clean_dir_sidecars(&path);
            let _ = fs::remove_dir_all(&path);
        } else if name.starts_with(".restoring-") {
            let intent_path = path.join(RESTORE_INTENT_FILE);
            let parsed = fs::read(&intent_path)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<RestoreIntent>(&bytes).ok())
                .filter(|intent| {
                    validate_archive_id(&intent.archive_id).is_ok()
                        && validate_archive_id(&intent.target_workspace_id).is_ok()
                        && intent.target_workspace_id != LOCAL_REGISTRY_WORKSPACE_ID
                });
            if let Some(intent) = &parsed
                && known_ids.contains(&intent.target_workspace_id)
                && workspace_path(data_dir, &intent.target_workspace_id)
                    .is_ok_and(|p| is_regular_file(&p))
            {
                let _ = clean_dir_sidecars(&path);
                let _ = fs::remove_dir_all(&path);
                continue;
            }
            if let Some(intent) = &parsed
                && let Ok(target_db) = workspace_path(data_dir, &intent.target_workspace_id)
            {
                remove_sqlite_and_sidecars(&target_db);
            }
            let db_path = path.join(ARCHIVE_DB_FILE);
            if !is_regular_file(&db_path) {
                let _ = clean_dir_sidecars(&path);
                let _ = fs::remove_dir_all(&path);
                continue;
            }
            let preferred_dir = parsed
                .as_ref()
                .and_then(|intent| resolve_archive_dir(root, &intent.archive_id).ok())
                .filter(|dir| !dir.exists());
            let dest_dir = match preferred_dir {
                Some(dir) => Ok(dir),
                None => {
                    let preferred = fs::read(path.join(ARCHIVE_META_FILE))
                        .ok()
                        .and_then(|bytes| serde_json::from_slice::<ArchiveMeta>(&bytes).ok())
                        .map(|meta| meta.original_workspace_id)
                        .filter(|id| !id.trim().is_empty())
                        .or_else(|| parsed.map(|intent| intent.archive_id));
                    let base = preferred.as_deref().unwrap_or("recovered");
                    let recovered_id = allocate_archive_id(root, base, archive_mtime_ms(&db_path));
                    resolve_archive_dir(root, &recovered_id)
                }
            };
            if let Ok(dest_dir) = dest_dir
                && fs::rename(&path, &dest_dir).is_ok()
            {
                let _ = fs::remove_file(dest_dir.join(RESTORE_INTENT_FILE));
                sync_parent_dir(&dest_dir);
            }
        } else if validate_archive_id(&name).is_ok() {
            let intent_path = path.join(RESTORE_INTENT_FILE);
            if is_regular_file(&intent_path)
                && let Ok(bytes) = fs::read(&intent_path)
                && let Ok(intent) = serde_json::from_slice::<RestoreIntent>(&bytes)
                && validate_archive_id(&intent.target_workspace_id).is_ok()
                && intent.target_workspace_id != LOCAL_REGISTRY_WORKSPACE_ID
            {
                if !known_ids.contains(&intent.target_workspace_id)
                    && let Ok(target_db) = workspace_path(data_dir, &intent.target_workspace_id)
                {
                    remove_sqlite_and_sidecars(&target_db);
                }
                let _ = fs::remove_file(&intent_path);
            }
        }
    }
    Ok(())
}

/// Directory holding archived local workspaces for `data_dir`.
pub fn archive_root(data_dir: &Path) -> PathBuf {
    data_dir.join(ARCHIVE_DIR)
}

/// Reject empty, dot, hidden, control-character, or path-separating archive identifiers.
pub fn validate_archive_id(id: &str) -> Result<()> {
    ensure!(!id.is_empty(), "archive id must not be empty");
    ensure!(
        id.len() <= MAX_ARCHIVE_ID_BYTES,
        "archive id exceeds {MAX_ARCHIVE_ID_BYTES} bytes"
    );
    ensure!(
        id != "." && id != ".." && !id.starts_with('.'),
        "invalid archive id `{id}`"
    );
    ensure!(
        !id.contains('/') && !id.contains('\\') && !id.contains(':'),
        "archive id `{id}` contains path separator"
    );
    ensure!(
        !id.chars().any(char::is_control),
        "archive id `{id}` contains control character"
    );
    Ok(())
}

/// Resolve `<archive_root>/<archive_id>` while rejecting path traversal and symlink escapes.
pub fn resolve_archive_dir(archive_root: &Path, archive_id: &str) -> Result<PathBuf> {
    validate_archive_id(archive_id)?;
    let candidate = archive_root.join(archive_id);
    if let Ok(meta) = fs::symlink_metadata(&candidate) {
        ensure!(
            !meta.file_type().is_symlink(),
            "archive entry `{archive_id}` must not be a symlink"
        );
    }
    if archive_root.exists() {
        let root_meta = fs::symlink_metadata(archive_root)
            .with_context(|| format!("stat {}", archive_root.display()))?;
        ensure!(
            !root_meta.file_type().is_symlink(),
            "archive root must not be a symlink"
        );
        let canon_root = fs::canonicalize(archive_root)
            .with_context(|| format!("canonicalize {}", archive_root.display()))?;
        if candidate.exists() {
            let canon_cand = fs::canonicalize(&candidate)
                .with_context(|| format!("canonicalize {}", candidate.display()))?;
            ensure!(
                canon_cand.parent() == Some(canon_root.as_path())
                    && canon_cand.starts_with(&canon_root),
                "archive path escapes archive root"
            );
        }
    }
    Ok(candidate)
}

pub(super) fn sanitize_archive_id(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .take(128)
        .collect();
    let trimmed = cleaned.trim_matches(['.', '-', '_']);
    if trimmed.is_empty() {
        "workspace".to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub(super) fn allocate_archive_id(
    archive_root: &Path,
    workspace_id: &str,
    archived_at_ms: i64,
) -> String {
    let base = sanitize_archive_id(workspace_id);
    if validate_archive_id(&base).is_ok() && !archive_root.join(&base).exists() {
        return base;
    }
    let stamped = format!("{base}-{archived_at_ms}");
    if validate_archive_id(&stamped).is_ok() && !archive_root.join(&stamped).exists() {
        return stamped;
    }
    for n in 2u64.. {
        let candidate = format!("{base}-{archived_at_ms}-{n}");
        if !archive_root.join(&candidate).exists() {
            return candidate;
        }
    }
    unreachable!()
}

pub(super) fn remove_sqlite_and_sidecars(db_path: &Path) {
    let _ = remove_sidecar(&sidecar_path(db_path));
    for suffix in ["", "-wal", "-shm"] {
        let mut os = db_path.as_os_str().to_owned();
        os.push(suffix);
        let _ = fs::remove_file(Path::new(&os));
    }
}

pub(super) fn clean_dir_sidecars(dir: &Path) -> Result<()> {
    let _ = remove_sidecar(&sidecar_path(&dir.join(ARCHIVE_DB_FILE)));
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.ends_with(".memidx") || name.ends_with(".memidx.tmp") {
            let _ = fs::remove_file(entry.path());
        }
    }
    Ok(())
}

pub(super) fn count_pages_from_docs(space_id: &str, docs: &[(String, Vec<u8>)]) -> usize {
    let Some((_, root_bin)) = docs.iter().find(|(id, _)| id == space_id) else {
        return 0;
    };
    WorkspaceRootDoc::from_update_v1(space_id, 1, root_bin)
        .and_then(|root| root.list_pages())
        .map_or(0, |pages| pages.len())
}

fn archive_mtime_ms(db_path: &Path) -> i64 {
    fs::metadata(db_path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .and_then(|d| i64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

pub(super) async fn run_on_runtime<T: Send + 'static>(
    runtime: tokio::runtime::Handle,
    fut: impl Future<Output = Result<T>> + Send + 'static,
) -> Result<T> {
    let (tx, rx) = oneshot::channel();
    runtime.spawn(async move {
        let _ = tx.send(fut.await);
    });
    rx.await
        .map_err(|_| anyhow!("archive task terminated unexpectedly"))?
}

pub(super) async fn write_sqlite_snapshot(
    dst_path: &Path,
    space_id: &str,
    docs: Vec<(String, Vec<u8>)>,
    pending_writes: Vec<PendingWrite>,
    blobs: Vec<(String, String, Vec<u8>)>,
    timestamp_ms: i64,
) -> Result<usize> {
    let dst = SqliteDocStorage::new(dst_path.to_string_lossy().into_owned());
    dst.connect().await?;
    let timestamp = millis_to_naive_utc(timestamp_ms);
    let write_res = async {
        dst.set_space_id(space_id).await?;
        for (doc_id, bin) in docs {
            dst.set_doc_snapshot(&DocRecord {
                doc_id,
                bin,
                timestamp,
            })
            .await?;
        }
        let mut deleted_docs = BTreeSet::new();
        for write in pending_writes {
            match write {
                PendingWrite::Delete { doc } => {
                    deleted_docs.insert(doc.clone());
                    dst.delete_doc(&doc).await?;
                }
                PendingWrite::Update { doc, update } => {
                    if !deleted_docs.contains(&doc) {
                        dst.push_update(&doc, &update, timestamp_ms).await?;
                    }
                }
                PendingWrite::Blob { .. } => {}
            }
        }
        for (key, mime, data) in blobs {
            dst.set_blob(SetBlob { key, data, mime }).await?;
        }
        let root_docs: Vec<(String, Vec<u8>)> = dst
            .get_doc_readonly(space_id)
            .await?
            .into_iter()
            .map(|rec| (rec.doc_id, rec.bin))
            .collect();
        let doc_count = count_pages_from_docs(space_id, &root_docs);
        dst.checkpoint().await?;
        Ok::<_, anyhow::Error>(doc_count)
    }
    .await;
    dst.close().await;
    write_res
}

pub(super) async fn read_blobs_and_docs(
    storage: &SqliteDocStorage,
    need_docs: bool,
) -> Result<(Vec<(String, String, Vec<u8>)>, Vec<(String, Vec<u8>)>)> {
    let mut blobs = Vec::new();
    for listed in storage.list_blobs().await? {
        if let Some(blob) = storage.get_blob(&listed.key).await? {
            blobs.push((blob.key, blob.mime, blob.data));
        }
    }
    let mut docs = Vec::new();
    if need_docs {
        for doc_id in storage.list_doc_ids().await? {
            if let Some(rec) = storage.get_doc_readonly(&doc_id).await? {
                docs.push((doc_id, rec.bin));
            }
        }
    }
    Ok((blobs, docs))
}

async fn read_storage_payload(
    db_path: &Path,
) -> Result<(Option<String>, StoredDocs, Vec<(String, String, Vec<u8>)>)> {
    let storage = SqliteDocStorage::open_backup_immutable(db_path.to_string_lossy())
        .with_context(|| format!("open archived database {}", db_path.display()))?;
    let read = async {
        ensure!(
            storage.validate_required_tables().await?,
            "archived workspace tables are missing"
        );
        let space_id = storage.get_space_id().await?;
        let (blobs, doc_pairs) = read_blobs_and_docs(&storage, true).await?;
        let docs = doc_pairs
            .into_iter()
            .map(|(doc_id, bin)| (doc_id, vec![bin]))
            .collect();
        Ok::<_, anyhow::Error>((space_id, docs, blobs))
    }
    .await;
    storage.close().await;
    read
}

fn validate_and_inspect_workspace(
    docs: &StoredDocs,
    root_id: &str,
    hint_name: Option<&str>,
    now_ms: i64,
) -> Result<(String, usize)> {
    ensure!(
        docs.contains_key(root_id),
        "archived workspace is missing root document `{root_id}`"
    );
    let fallback_name = hint_name
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or("Local workspace");
    let mut stored = workspace_registry(root_id, fallback_name)?;
    stored.insert(root_id.to_owned(), docs.clone());
    let (state, _) = DesktopAppState::open_local(
        &stored,
        ThemeMode::Light,
        &crate::launch::local_date(now_ms),
        now_ms,
    )
    .with_context(|| format!("decode archived workspace `{root_id}`"))?;
    let decoded_name = state.store.active_workspace().name.trim();
    let name = if !decoded_name.is_empty() && decoded_name != "Local workspace" {
        decoded_name.to_owned()
    } else if let Some(hint) = hint_name.map(str::trim).filter(|s| !s.is_empty()) {
        hint.to_owned()
    } else {
        "Local workspace".to_owned()
    };
    Ok((name, state.store.docs.len()))
}

pub(super) async fn read_archive_summary(
    archive_id: String,
    archive_dir: PathBuf,
    now_ms: i64,
) -> Result<ArchivedWorkspace> {
    let db_path = archive_dir.join(ARCHIVE_DB_FILE);
    let db_meta =
        fs::symlink_metadata(&db_path).with_context(|| format!("stat {}", db_path.display()))?;
    ensure!(
        db_meta.is_file() && !db_meta.file_type().is_symlink(),
        "archived database `{}` is not a regular file",
        db_path.display()
    );
    let file_size_bytes = db_meta.len();
    if let Ok(bytes) = fs::read(archive_dir.join(ARCHIVE_META_FILE))
        && let Ok(meta) = serde_json::from_slice::<ArchiveMeta>(&bytes)
    {
        return Ok(ArchivedWorkspace {
            archive_id,
            original_workspace_id: Some(meta.original_workspace_id),
            name: meta.name,
            archived_at_ms: meta.archived_at_ms,
            doc_count: meta.doc_count,
            file_size_bytes,
        });
    }
    let (space_id, docs, _) = read_storage_payload(&db_path).await?;
    let root_id = space_id.as_deref().unwrap_or(&archive_id);
    let (name, doc_count) = validate_and_inspect_workspace(&docs, root_id, None, now_ms)?;
    Ok(ArchivedWorkspace {
        archive_id,
        original_workspace_id: space_id,
        name,
        archived_at_ms: archive_mtime_ms(&db_path),
        doc_count,
        file_size_bytes,
    })
}

fn allocate_restored_id(
    data_dir: &Path,
    preferred: &str,
    known: &BTreeSet<String>,
    quarantined: &BTreeMap<String, String>,
) -> Result<String> {
    if validate_archive_id(preferred).is_ok()
        && preferred != LOCAL_REGISTRY_WORKSPACE_ID
        && !known.contains(preferred)
        && !quarantined.contains_key(preferred)
        && !workspace_path(data_dir, preferred)?.exists()
    {
        return Ok(preferred.to_owned());
    }
    for _ in 0..64 {
        let candidate = format!("ws-local-{:x}", try_random_client_id()?);
        if !known.contains(&candidate)
            && !quarantined.contains_key(&candidate)
            && !workspace_path(data_dir, &candidate)?.exists()
        {
            return Ok(candidate);
        }
    }
    anyhow::bail!("could not allocate a unique workspace id")
}

pub(super) async fn prepare_restore_on_disk(
    data_dir: PathBuf,
    archive_id: String,
    known: BTreeSet<String>,
    quarantined: BTreeMap<String, String>,
    now_ms: i64,
) -> Result<PreparedRestore> {
    let root = archive_root(&data_dir);
    let archive_dir = resolve_archive_dir(&root, &archive_id)?;
    ensure!(
        archive_dir.is_dir(),
        "archived workspace `{archive_id}` does not exist"
    );
    let db_path = archive_dir.join(ARCHIVE_DB_FILE);
    let db_meta =
        fs::symlink_metadata(&db_path).with_context(|| format!("stat {}", db_path.display()))?;
    ensure!(
        db_meta.is_file() && !db_meta.file_type().is_symlink(),
        "archived database `{archive_id}` is not a regular file"
    );

    let meta = fs::read(archive_dir.join(ARCHIVE_META_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<ArchiveMeta>(&bytes).ok());
    let (space_id, mut docs, raw_blobs) = read_storage_payload(&db_path).await?;
    let old_id = meta
        .as_ref()
        .map(|m| m.original_workspace_id.as_str())
        .filter(|id| docs.contains_key(*id))
        .or_else(|| space_id.as_deref().filter(|id| docs.contains_key(*id)))
        .or_else(|| {
            docs.contains_key(&archive_id)
                .then_some(archive_id.as_str())
        })
        .ok_or_else(|| anyhow!("archived workspace `{archive_id}` has no root document"))?
        .to_owned();

    let (name, _) = validate_and_inspect_workspace(
        &docs,
        &old_id,
        meta.as_ref().map(|m| m.name.as_str()),
        now_ms,
    )?;

    let new_id = allocate_restored_id(&data_dir, &old_id, &known, &quarantined)?;
    if new_id != old_id
        && let Some(root_frames) = docs.remove(&old_id)
    {
        docs.insert(new_id.clone(), root_frames);
    }

    let target_path = workspace_path(&data_dir, &new_id)?;
    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp_path = target_path.with_extension(format!("db.restore-{:x}", try_random_client_id()?));
    let mut temp_guard = TempFileGuard(Some(temp_path.clone()));

    let doc_pairs: Vec<_> = docs
        .iter()
        .filter_map(|(id, frames)| frames.last().map(|bin| (id.clone(), bin.clone())))
        .collect();
    let _ = write_sqlite_snapshot(
        &temp_path,
        &new_id,
        doc_pairs,
        Vec::new(),
        raw_blobs.clone(),
        now_ms,
    )
    .await?;

    let intent_path = archive_dir.join(RESTORE_INTENT_FILE);
    let intent = RestoreIntent {
        archive_id: archive_id.clone(),
        target_workspace_id: new_id.clone(),
    };
    let mut intent_file = fs::File::create(&intent_path)?;
    intent_file.write_all(&serde_json::to_vec(&intent)?)?;
    intent_file.sync_all()?;
    drop(intent_file);
    let mut intent_guard = TempIntentGuard(Some(intent_path));

    fs::OpenOptions::new()
        .write(true)
        .open(&temp_path)?
        .sync_all()?;
    fs::hard_link(&temp_path, &target_path)?;
    sync_parent_dir(&target_path);
    remove_sqlite_and_sidecars(&temp_path);
    temp_guard.0 = None;
    let mut target_guard = TempFileGuard(Some(target_path.clone()));

    let staged_archive_dir = root.join(format!(".restoring-{:x}", try_random_client_id()?));
    fs::rename(&archive_dir, &staged_archive_dir)?;
    sync_parent_dir(&staged_archive_dir);
    intent_guard.0 = None;
    target_guard.0 = None;

    let blobs = raw_blobs
        .into_iter()
        .map(|(k, _, data)| (k, Arc::new(data)))
        .collect();
    Ok(PreparedRestore {
        orig_id: old_id,
        new_id,
        name,
        docs,
        blobs,
        target_path,
        staged_archive_dir,
        original_archive_dir: archive_dir,
        committed: false,
    })
}

pub(super) async fn read_original_id_before_delete(archive_dir: &Path) -> Option<String> {
    if let Ok(bytes) = fs::read(archive_dir.join(ARCHIVE_META_FILE))
        && let Ok(meta) = serde_json::from_slice::<ArchiveMeta>(&bytes)
    {
        return Some(meta.original_workspace_id);
    }
    let db_path = archive_dir.join(ARCHIVE_DB_FILE);
    if !is_regular_file(&db_path) {
        return None;
    }
    let storage = SqliteDocStorage::open_backup_immutable(db_path.to_string_lossy()).ok()?;
    let space_id = storage.get_space_id().await.ok().flatten();
    storage.close().await;
    space_id
}

fn dir_name_matches_original_id(dir_name: &str, orig_id: &str) -> bool {
    let sanitized = sanitize_archive_id(orig_id);
    [orig_id, sanitized.as_str()].into_iter().any(|prefix| {
        dir_name == prefix
            || dir_name
                .strip_prefix(prefix)
                .and_then(|rest| rest.strip_prefix('-'))
                .is_some_and(|tail| {
                    tail.split('-')
                        .next()
                        .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
                })
    })
}

pub(super) async fn other_archive_references_original_id(
    archive_root: &Path,
    orig_id: &str,
) -> bool {
    let Ok(entries) = fs::read_dir(archive_root) else {
        return false;
    };
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if validate_archive_id(&name).is_err() {
            continue;
        }
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() || !ft.is_dir() {
            continue;
        }
        let path = entry.path();
        if let Ok(bytes) = fs::read(path.join(ARCHIVE_META_FILE))
            && let Ok(meta) = serde_json::from_slice::<ArchiveMeta>(&bytes)
        {
            if meta.original_workspace_id == orig_id {
                return true;
            }
            continue;
        }
        if dir_name_matches_original_id(&name, orig_id) {
            return true;
        }
        let db_path = path.join(ARCHIVE_DB_FILE);
        if is_regular_file(&db_path)
            && let Ok(storage) = SqliteDocStorage::open_backup_immutable(db_path.to_string_lossy())
        {
            let matches = storage.get_space_id().await.ok().flatten().as_deref() == Some(orig_id);
            storage.close().await;
            if matches {
                return true;
            }
        }
    }
    false
}
