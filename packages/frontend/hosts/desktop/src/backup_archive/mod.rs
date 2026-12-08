//! Local workspace archive, restore, and permanent deletion under `<data_dir>/deleted-workspaces`.

mod disk;
#[cfg(test)]
mod tests;

use std::{
    cell::RefCell,
    fs,
    io::Write as _,
    rc::{Rc, Weak},
};

use affine_desktop::{
    DesktopWorkspace, WorkspaceKind,
    doc_store::{
        ArchiveFuture, ArchivedWorkspace, RestoredWorkspace, WorkspaceArchivePort,
        WorkspaceArchiveSnapshot,
    },
};
use affine_store::sqlite::SqliteDocStorage;
use anyhow::{Result, ensure};
use blocksuite_playground_doc::try_random_client_id;
#[cfg(test)]
use futures::channel::oneshot;
#[cfg(test)]
use std::path::PathBuf;

use self::disk::{
    ARCHIVE_DB_FILE, ARCHIVE_META_FILE, ArchiveMeta, TempDirGuard, allocate_archive_id,
    clean_dir_sidecars, count_pages_from_docs, other_archive_references_original_id,
    prepare_restore_on_disk, read_archive_summary, read_original_id_before_delete,
    recover_interrupted_restores, remove_sqlite_and_sidecars, run_on_runtime,
    write_sqlite_snapshot,
};
pub use self::disk::{archive_root, resolve_archive_dir, validate_archive_id};
use crate::{local_host::workspace_path, search::local_db, session_pool::WorkspaceSessionPool};

struct ArchiveLockGuard {
    pool: Weak<WorkspaceSessionPool>,
    lock_key: String,
}

impl ArchiveLockGuard {
    fn acquire_archive(pool: &Rc<WorkspaceSessionPool>, archive_id: &str) -> Result<Self> {
        validate_archive_id(archive_id)?;
        Self::acquire_key(
            pool,
            archive_id.to_owned(),
            format!("archive operation already in progress for `{archive_id}`"),
        )
    }

    fn acquire_workspace(pool: &Rc<WorkspaceSessionPool>, workspace_id: &str) -> Result<Self> {
        Self::acquire_key(
            pool,
            format!("ws:{workspace_id}"),
            format!("workspace archive already in progress for `{workspace_id}`"),
        )
    }

    fn acquire_key(
        pool: &Rc<WorkspaceSessionPool>,
        lock_key: String,
        message: String,
    ) -> Result<Self> {
        ensure!(
            pool.in_flight_archives
                .borrow_mut()
                .insert(lock_key.clone()),
            "{message}"
        );
        Ok(Self {
            pool: Rc::downgrade(pool),
            lock_key,
        })
    }
}

impl Drop for ArchiveLockGuard {
    fn drop(&mut self) {
        if let Some(pool) = self.pool.upgrade() {
            pool.in_flight_archives.borrow_mut().remove(&self.lock_key);
        }
    }
}

/// Host [`WorkspaceArchivePort`] backed by `<data_dir>/deleted-workspaces` and [`WorkspaceSessionPool`].
pub(crate) struct DesktopWorkspaceArchive {
    pool: Weak<WorkspaceSessionPool>,
    last_error: RefCell<Option<String>>,
    #[cfg(test)]
    test_hooks: RefCell<RestoreTestHooks>,
}

#[cfg(test)]
#[derive(Default)]
struct RestoreTestHooks {
    pause_after_prepare: Option<(oneshot::Sender<PathBuf>, oneshot::Receiver<()>)>,
    fail_staged_cleanup: bool,
}

impl DesktopWorkspaceArchive {
    pub(crate) fn new(pool: Weak<WorkspaceSessionPool>) -> Rc<Self> {
        Rc::new(Self {
            pool,
            last_error: RefCell::new(None),
            #[cfg(test)]
            test_hooks: RefCell::default(),
        })
    }
}

impl WorkspaceArchivePort for DesktopWorkspaceArchive {
    fn archive_revision(&self) -> u64 {
        self.pool
            .upgrade()
            .map_or(0, |pool| pool.archive_revision.get())
    }

    fn set_last_archive_error(&self, error: Option<String>) {
        *self.last_error.borrow_mut() = error;
    }

    fn last_archive_error(&self) -> Option<String> {
        self.last_error.borrow().clone()
    }

    fn list_archived_workspaces(&self) -> ArchiveFuture<'_, Vec<ArchivedWorkspace>> {
        let pool = self.pool.clone();
        Box::pin(async move {
            let Some(pool) = pool.upgrade() else {
                anyhow::bail!("desktop session pool closed");
            };
            let data_dir = pool.store.data_dir().to_path_buf();
            let root = archive_root(&data_dir);
            let known = pool.store.known_workspaces();
            let in_flight = pool.in_flight_archives.borrow().clone();
            let now_ms = (pool.clock)();
            let runtime = pool.store.runtime_handle();
            drop(pool);
            run_on_runtime(runtime, async move {
                let _ = recover_interrupted_restores(&root, &data_dir, &known, &in_flight);
                if !root.exists() {
                    return Ok(Vec::new());
                }
                let root_meta = fs::symlink_metadata(&root)?;
                ensure!(
                    !root_meta.file_type().is_symlink() && root_meta.is_dir(),
                    "archive root is not a valid directory"
                );
                let mut items = Vec::new();
                for entry in fs::read_dir(&root)? {
                    let entry = entry?;
                    let Ok(archive_id) = entry.file_name().into_string() else {
                        continue;
                    };
                    if validate_archive_id(&archive_id).is_err() {
                        continue;
                    }
                    let Ok(ft) = entry.file_type() else {
                        continue;
                    };
                    if ft.is_symlink() || !ft.is_dir() {
                        continue;
                    }
                    let Ok(dir) = resolve_archive_dir(&root, &archive_id) else {
                        continue;
                    };
                    if !dir.join(ARCHIVE_DB_FILE).is_file() {
                        continue;
                    }
                    if let Ok(item) = read_archive_summary(archive_id, dir, now_ms).await {
                        items.push(item);
                    }
                }
                items.sort_by(|a, b| {
                    b.archived_at_ms
                        .cmp(&a.archived_at_ms)
                        .then_with(|| a.archive_id.cmp(&b.archive_id))
                });
                Ok(items)
            })
            .await
        })
    }

    fn restore_archived_workspace<'a>(
        &'a self,
        archive_id: &'a str,
    ) -> ArchiveFuture<'a, RestoredWorkspace> {
        let pool = self.pool.clone();
        let archive_id = archive_id.to_owned();
        let lock = self
            .pool
            .upgrade()
            .map(|owner| ArchiveLockGuard::acquire_archive(&owner, &archive_id));
        #[cfg(test)]
        let (pause_hook, fail_cleanup) = {
            let mut hooks = self.test_hooks.borrow_mut();
            (hooks.pause_after_prepare.take(), hooks.fail_staged_cleanup)
        };
        Box::pin(async move {
            let _lock = match lock {
                Some(res) => res?,
                None => anyhow::bail!("desktop session pool closed"),
            };
            let Some(owner) = pool.upgrade() else {
                anyhow::bail!("desktop session pool closed");
            };
            let data_dir = owner.store.data_dir().to_path_buf();
            let known = owner.store.known_workspaces();
            let quarantined = owner.store.quarantined_workspaces();
            let mut other_in_flight = owner.in_flight_archives.borrow().clone();
            other_in_flight.remove(&archive_id);
            let now_ms = (owner.clock)();
            let runtime = owner.store.runtime_handle();
            drop(owner);

            let mut prepared = run_on_runtime(runtime.clone(), async move {
                let prepared = prepare_restore_on_disk(
                    data_dir,
                    archive_id,
                    known,
                    quarantined,
                    other_in_flight,
                    now_ms,
                )
                .await?;
                #[cfg(test)]
                if let Some((tx, rx)) = pause_hook {
                    let _ = tx.send(prepared.target_path.clone());
                    let _ = rx.await;
                }
                Ok(prepared)
            })
            .await?;

            let Some(owner) = pool.upgrade() else {
                anyhow::bail!("desktop session pool closed");
            };
            owner
                .store
                .register_import(&prepared.new_id, &prepared.name)?;
            prepared.committed = true;
            owner.remember_registry_baseline(&prepared.new_id, &prepared.name);
            owner.bump_archive_revision();
            owner.notify_registry_changed();
            let restored_at_ms = (owner.clock)();
            drop(owner);

            let staged_dir = prepared.staged_archive_dir.clone();
            run_on_runtime(runtime, async move {
                clean_dir_sidecars(&staged_dir)?;
                #[cfg(test)]
                anyhow::ensure!(!fail_cleanup, "injected staged archive cleanup failure");
                fs::remove_dir_all(&staged_dir)?;
                Ok(())
            })
            .await?;

            let docs = std::mem::take(&mut prepared.docs);
            let blobs = std::mem::take(&mut prepared.blobs);
            let id = std::mem::take(&mut prepared.new_id);
            let name = std::mem::take(&mut prepared.name);
            Ok(RestoredWorkspace {
                workspace: DesktopWorkspace {
                    id,
                    name,
                    kind: WorkspaceKind::Local,
                },
                docs,
                blobs,
                restored_at_ms,
            })
        })
    }

    fn delete_archived_workspace_permanently<'a>(
        &'a self,
        archive_id: &'a str,
    ) -> ArchiveFuture<'a, ()> {
        let pool = self.pool.clone();
        let archive_id = archive_id.to_owned();
        let lock = self
            .pool
            .upgrade()
            .map(|owner| ArchiveLockGuard::acquire_archive(&owner, &archive_id));
        Box::pin(async move {
            let _lock = match lock {
                Some(res) => res?,
                None => anyhow::bail!("desktop session pool closed"),
            };
            let Some(owner) = pool.upgrade() else {
                anyhow::bail!("desktop session pool closed");
            };
            let data_dir = owner.store.data_dir().to_path_buf();
            let root = archive_root(&data_dir);
            let known = owner.store.known_workspaces();
            let mut other_in_flight = owner.in_flight_archives.borrow().clone();
            other_in_flight.remove(&archive_id);
            let runtime = owner.store.runtime_handle();
            drop(owner);

            let runtime_task = runtime.clone();
            let root_for_task = root.clone();
            let (orig_id, other_refs) = run_on_runtime(runtime_task, async move {
                let _ = recover_interrupted_restores(
                    &root_for_task,
                    &data_dir,
                    &known,
                    &other_in_flight,
                );
                let target = resolve_archive_dir(&root_for_task, &archive_id)?;
                ensure!(
                    target.is_dir(),
                    "archived workspace `{archive_id}` not found"
                );
                let orig_id = read_original_id_before_delete(&target).await;
                clean_dir_sidecars(&target)?;
                fs::remove_dir_all(&target)?;
                let other_refs = if let Some(orig) = orig_id.as_deref() {
                    other_archive_references_original_id(&root_for_task, orig).await
                } else {
                    false
                };
                Ok((orig_id, other_refs))
            })
            .await?;

            let cleanup_db = if let Some(owner) = pool.upgrade() {
                owner.bump_archive_revision();
                owner.notify_registry_changed();
                if let Some(orig_id) = orig_id
                    && !other_refs
                    && owner.store.is_deleted(&orig_id)
                    && !owner.store.allows(&orig_id)
                {
                    local_db(owner.store.data_dir(), &orig_id).inspect(|orig_db| {
                        owner.search.discard(orig_db);
                    })
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(orig_db) = cleanup_db {
                run_on_runtime(runtime, async move {
                    remove_sqlite_and_sidecars(&orig_db);
                    Ok(())
                })
                .await?;
            }
            Ok(())
        })
    }

    fn archive_local_workspace(&self, snapshot: WorkspaceArchiveSnapshot) -> ArchiveFuture<'_, ()> {
        let pool = self.pool.clone();
        let ws_id = snapshot.workspace_id.clone();
        let lock = self
            .pool
            .upgrade()
            .map(|owner| ArchiveLockGuard::acquire_workspace(&owner, &ws_id));
        Box::pin(async move {
            let _lock = match lock {
                Some(res) => res?,
                None => anyhow::bail!("desktop session pool closed"),
            };
            let Some(owner) = pool.upgrade() else {
                anyhow::bail!("desktop session pool closed");
            };
            owner.flush_local_workspaces()?;
            let data_dir = owner.store.data_dir().to_path_buf();
            let archived_at_ms = (owner.clock)();
            let source_db = workspace_path(&data_dir, &snapshot.workspace_id)
                .ok()
                .filter(|path| path.is_file() && owner.store.allows(&snapshot.workspace_id));
            let runtime = owner.store.runtime_handle();
            drop(owner);

            run_on_runtime(runtime, async move {
                let root = archive_root(&data_dir);
                fs::create_dir_all(&root)?;
                let archive_id = allocate_archive_id(&root, &snapshot.workspace_id, archived_at_ms);
                let final_dir = resolve_archive_dir(&root, &archive_id)?;
                let staging_dir = root.join(format!(".staging-{:x}", try_random_client_id()?));
                fs::create_dir_all(&staging_dir)?;
                let mut guard = TempDirGuard(Some(staging_dir.clone()));

                let staging_db = staging_dir.join(ARCHIVE_DB_FILE);
                let space_id = snapshot.workspace_id.clone();
                let mut docs = snapshot.docs;
                let doc_count = count_pages_from_docs(&space_id, &docs);

                let mut blobs = Vec::new();
                if let Some(src_path) = source_db {
                    let src = SqliteDocStorage::open_read_only(src_path.to_string_lossy());
                    let read = async {
                        for listed in src.list_blobs().await? {
                            if let Some(blob) = src.get_blob(&listed.key).await? {
                                blobs.push((blob.key, blob.mime, blob.data));
                            }
                        }
                        if docs.is_empty() {
                            for doc_id in src.list_doc_ids().await? {
                                if let Some(rec) = src.get_doc_readonly(&doc_id).await? {
                                    docs.push((doc_id, rec.bin));
                                }
                            }
                        }
                        Ok::<_, anyhow::Error>(())
                    }
                    .await;
                    src.close().await;
                    read?;
                }
                write_sqlite_snapshot(&staging_db, &space_id, docs, blobs, archived_at_ms).await?;

                let meta = ArchiveMeta {
                    original_workspace_id: snapshot.workspace_id,
                    name: snapshot.name,
                    archived_at_ms,
                    doc_count,
                };
                let mut meta_file = fs::File::create(staging_dir.join(ARCHIVE_META_FILE))?;
                meta_file.write_all(&serde_json::to_vec_pretty(&meta)?)?;
                meta_file.sync_all()?;
                drop(meta_file);

                fs::rename(&staging_dir, &final_dir)?;
                guard.0 = None;
                Ok(())
            })
            .await?;

            if let Some(owner) = pool.upgrade() {
                owner.bump_archive_revision();
                owner.notify_registry_changed();
            }
            Ok(())
        })
    }
}
