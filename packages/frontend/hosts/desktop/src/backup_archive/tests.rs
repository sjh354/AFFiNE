use std::{fs, future::Future, path::PathBuf, rc::Rc};

use affine_client::block_search::sidecar_path;
use affine_desktop::doc_store::WorkspaceArchivePort as _;
use affine_store::directory::DocMode;
use blocksuite_playground_doc::{read::BlockContent, try_random_client_id};
use futures::{channel::oneshot, executor::block_on};
use ui::{AppContext as _, Application, HeadlessPlatform};
use ui_tokens::ThemeMode;

use super::{
    DesktopWorkspaceArchive, archive_root,
    disk::{ARCHIVE_DB_FILE, other_archive_references_original_id, prepare_restore_on_disk},
};
use crate::{local_host::workspace_path, search::local_db, session_pool::WorkspaceSessionPool};

const NOW_MS: i64 = 1_764_400_000_000;

fn fresh_dir(name: &str) -> PathBuf {
    let nonce = try_random_client_id().unwrap();
    let dir = std::env::temp_dir().join(format!(
        "affine-host-backup-{name}-{}-{nonce:x}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn archive_and_delete_active(
    pool: &Rc<WorkspaceSessionPool>,
    app: &ui::ApplicationHandle,
    shell: &ui::Entity<affine_desktop::DesktopShellView>,
) -> String {
    let (ws_id, snapshot, port) = app.update(|cx| {
        shell.update(cx, |shell, cx| {
            shell
                .start_async_local_workspace_delete(cx)
                .expect("archive port")
                .expect("snapshot export")
        })
    });
    block_on(port.archive_local_workspace(snapshot)).unwrap();
    app.update(|cx| {
        shell.update(cx, |shell, cx| {
            assert!(shell.finish_delete_workspace_by_id(&ws_id, cx));
        });
    });
    pool.flush_local_workspaces().unwrap();
    ws_id
}

#[test]
fn archive_restore_permanent_delete_and_traversal_guards_end_to_end() {
    let dir = fresh_dir("e2e");
    let outside = dir.join("outside-secret");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("keep.txt"), b"must stay").unwrap();
    let data_dir = dir.join("native");

    let now = Rc::new(std::cell::Cell::new(NOW_MS));
    let clock_now = Rc::clone(&now);
    let pool =
        WorkspaceSessionPool::open(&data_dir, &[], Rc::new(move || clock_now.get())).unwrap();
    let app = Application::with_platform(HeadlessPlatform::new(900, 600, 1.0)).run_embedded(|_| {});
    let boot = pool.boot(None, ThemeMode::Light).unwrap();
    let shell = app.update(|cx| cx.new(|cx| boot.mount(cx).0));
    app.update(|cx| pool.deliver(cx));

    let doc_id = app.update(|cx| {
        shell.update(cx, |shell, cx| {
            assert!(shell.state.store.archive_port().is_some());
            assert!(shell.state.store.rename_workspace("Archived Alpha"));
            let doc_id = shell.state.create_new_doc(DocMode::Page);
            let t = shell.state.logical_clock_ms;
            shell
                .state
                .store
                .append_paragraph(&doc_id, "Preserved archive paragraph", t)
                .unwrap();
            assert!(shell.state.store.rename_doc(&doc_id, "Alpha Doc", t + 1));
            shell.sync_editors(cx);
            assert!(shell.state.store.workspaces.len() >= 2);
            doc_id
        })
    });
    let deleted_id = archive_and_delete_active(&pool, &app, &shell);

    let port = pool.archive_port();
    let listed = block_on(port.list_archived_workspaces()).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(
        listed[0].original_workspace_id.as_deref(),
        Some(deleted_id.as_str())
    );
    assert_eq!(listed[0].name, "Archived Alpha");
    assert!(listed[0].doc_count >= 1);
    assert!(listed[0].file_size_bytes > 0);
    let first_archive_id = listed[0].archive_id.clone();

    // Create a second archived workspace at a newer timestamp to check descending sort order.
    now.set(NOW_MS + 10_000);
    app.update(|cx| {
        shell.update(cx, |shell, cx| {
            assert!(shell.state.store.rename_workspace("Archived Beta"));
            shell.sync_editors(cx);
        })
    });
    let second_deleted_id = archive_and_delete_active(&pool, &app, &shell);

    let listed = block_on(port.list_archived_workspaces()).unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].name, "Archived Beta");
    assert_eq!(listed[1].name, "Archived Alpha");
    assert!(listed[0].archived_at_ms >= listed[1].archived_at_ms);

    // Restore the first archive: gets conflict-free ID, updates LocalIndex, cleans archive dir.
    let restored = block_on(port.restore_archived_workspace(&first_archive_id)).unwrap();
    assert_ne!(restored.workspace.id, deleted_id);
    assert_eq!(restored.workspace.name, "Archived Alpha");
    assert!(pool.store.allows(&restored.workspace.id));
    assert!(!pool.store.is_deleted(&restored.workspace.id));
    assert!(!archive_root(&data_dir).join(&first_archive_id).exists());

    // Deliver registry update into live shell and switch to restored workspace.
    app.update(|cx| pool.deliver(cx));
    app.update(|cx| {
        shell.update(cx, |shell, _| {
            let idx = shell
                .state
                .store
                .workspaces
                .iter()
                .position(|w| w.id == restored.workspace.id)
                .expect("restored workspace visible in shell");
            shell.state.switch_workspace(idx);
            shell
                .state
                .store
                .ensure_doc_hydrated(&doc_id)
                .expect("hydrate restored doc");
            let entry = shell.state.store.get_doc(&doc_id).expect("restored doc");
            assert_eq!(entry.meta.title, "Alpha Doc");
            let root = entry.snapshot.root.as_ref().unwrap();
            assert!(root.walk().any(|n| matches!(
                &n.content,
                BlockContent::Paragraph { text, .. } if text.plain == "Preserved archive paragraph"
            )));
        })
    });

    let restored_id = restored.workspace.id.clone();
    pool.close().unwrap();
    drop(shell);
    drop(pool);

    // Cold reopen verifies restored workspace survives restart with full content.
    let reopened_pool =
        WorkspaceSessionPool::open(&data_dir, &[], Rc::new(|| NOW_MS + 20_000)).unwrap();
    let reopened_boot = reopened_pool.boot(None, ThemeMode::Light).unwrap();
    let reopened_docs = reopened_pool.store.read_workspace(&restored_id).unwrap();
    assert!(reopened_docs.contains_key(&restored_id));
    assert!(reopened_docs.contains_key(&doc_id));
    drop(reopened_boot);

    // Place .memidx sidecars inside the remaining archive dir and beside the tombstoned db.
    let remaining = block_on(reopened_pool.archive_port().list_archived_workspaces()).unwrap();
    assert_eq!(remaining.len(), 1);
    let beta_archive_id = remaining[0].archive_id.clone();
    let beta_dir = archive_root(&data_dir).join(&beta_archive_id);
    let beta_sidecar = sidecar_path(&beta_dir.join(ARCHIVE_DB_FILE));
    let beta_sidecar_tmp = beta_dir.join("storage.memidx.tmp");
    fs::write(&beta_sidecar, b"sidecar").unwrap();
    fs::write(&beta_sidecar_tmp, b"tmp").unwrap();

    let orig_beta_db = local_db(&data_dir, &second_deleted_id).unwrap();
    let orig_beta_sidecar = sidecar_path(&orig_beta_db);
    fs::write(&orig_beta_sidecar, b"orig-sidecar").unwrap();

    // Path traversal attacks must be rejected without touching outside files.
    for bad_id in [
        "",
        ".",
        "..",
        "../outside-secret",
        "..\\outside-secret",
        "/etc/passwd",
        "a/b",
        ".hidden",
        "foo\0bar",
    ] {
        assert!(
            block_on(
                reopened_pool
                    .archive_port()
                    .delete_archived_workspace_permanently(bad_id)
            )
            .is_err(),
            "expected rejection for {bad_id:?}"
        );
        assert!(
            block_on(
                reopened_pool
                    .archive_port()
                    .restore_archived_workspace(bad_id)
            )
            .is_err(),
            "expected restore rejection for {bad_id:?}"
        );
    }
    assert!(outside.join("keep.txt").is_file());

    // Symlink inside archive_root must also be rejected.
    #[cfg(unix)]
    {
        let link_path = archive_root(&data_dir).join("evil-link");
        std::os::unix::fs::symlink(&outside, &link_path).unwrap();
        assert!(
            block_on(
                reopened_pool
                    .archive_port()
                    .delete_archived_workspace_permanently("evil-link")
            )
            .is_err()
        );
        assert!(outside.join("keep.txt").is_file());
        fs::remove_file(&link_path).unwrap();
    }

    // Permanent delete removes archive directory, sidecar files, and tombstoned leftover.
    block_on(
        reopened_pool
            .archive_port()
            .delete_archived_workspace_permanently(&beta_archive_id),
    )
    .unwrap();
    assert!(!beta_dir.exists());
    assert!(!beta_sidecar.exists());
    assert!(!beta_sidecar_tmp.exists());
    assert!(!orig_beta_db.exists());
    assert!(!orig_beta_sidecar.exists());
    assert!(
        block_on(reopened_pool.archive_port().list_archived_workspaces())
            .unwrap()
            .is_empty()
    );

    reopened_pool.close().unwrap();
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn restore_cancelled_receiver_cleans_up_target_db_without_orphan() {
    let dir = fresh_dir("cancel");
    let data_dir = dir.join("native");
    let pool = WorkspaceSessionPool::open(&data_dir, &[], Rc::new(|| NOW_MS)).unwrap();
    let app = Application::with_platform(HeadlessPlatform::new(900, 600, 1.0)).run_embedded(|_| {});
    let boot = pool.boot(None, ThemeMode::Light).unwrap();
    let shell = app.update(|cx| cx.new(|cx| boot.mount(cx).0));
    app.update(|cx| pool.deliver(cx));

    app.update(|cx| {
        shell.update(cx, |shell, cx| {
            assert!(shell.state.store.rename_workspace("Cancel Recovery"));
            shell.sync_editors(cx);
        })
    });
    archive_and_delete_active(&pool, &app, &shell);

    let archive = DesktopWorkspaceArchive::new(Rc::downgrade(&pool));
    let listed = block_on(archive.list_archived_workspaces()).unwrap();
    assert_eq!(listed.len(), 1);
    let archive_id = listed[0].archive_id.clone();

    let (prep_tx, prep_rx) = oneshot::channel();
    let (go_tx, go_rx) = oneshot::channel();
    archive.test_hooks.borrow_mut().pause_after_prepare = Some((prep_tx, go_rx));

    let target_path = {
        let mut restore_fut = archive.restore_archived_workspace(&archive_id);
        let mut prep_rx = prep_rx;
        let picked = block_on(futures::future::poll_fn(|cx| {
            let _ = restore_fut.as_mut().poll(cx);
            std::pin::Pin::new(&mut prep_rx).poll(cx)
        }))
        .unwrap();
        assert!(picked.exists());
        drop(restore_fut);
        picked
    };
    let _ = go_tx.send(());
    for _ in 0..1_000 {
        if !target_path.exists() {
            break;
        }
        let _ = block_on(archive.list_archived_workspaces());
        std::thread::yield_now();
    }
    assert!(
        !target_path.exists(),
        "orphan database must be cleaned up on receiver drop: {}",
        target_path.display()
    );
    assert!(pool.in_flight_archives.borrow().is_empty());
    assert_eq!(
        block_on(archive.list_archived_workspaces()).unwrap().len(),
        1
    );

    let restored = block_on(archive.restore_archived_workspace(&archive_id)).unwrap();
    assert_eq!(restored.workspace.name, "Cancel Recovery");
    pool.close().unwrap();
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn restore_archive_cleanup_failure_does_not_leave_restorable_entry_or_ignore_error() {
    let dir = fresh_dir("cleanup-err");
    let data_dir = dir.join("native");
    let pool = WorkspaceSessionPool::open(&data_dir, &[], Rc::new(|| NOW_MS)).unwrap();
    let app = Application::with_platform(HeadlessPlatform::new(900, 600, 1.0)).run_embedded(|_| {});
    let boot = pool.boot(None, ThemeMode::Light).unwrap();
    let shell = app.update(|cx| cx.new(|cx| boot.mount(cx).0));
    app.update(|cx| pool.deliver(cx));

    archive_and_delete_active(&pool, &app, &shell);

    let archive = DesktopWorkspaceArchive::new(Rc::downgrade(&pool));
    let listed = block_on(archive.list_archived_workspaces()).unwrap();
    let archive_id = listed[0].archive_id.clone();

    archive.test_hooks.borrow_mut().fail_staged_cleanup = true;
    let err = block_on(archive.restore_archived_workspace(&archive_id));
    assert!(err.is_err(), "cleanup failure must be propagated");
    assert!(
        block_on(archive.list_archived_workspaces())
            .unwrap()
            .is_empty(),
        "failed post-commit cleanup must not leave a re-restorable archive entry"
    );
    assert!(block_on(archive.restore_archived_workspace(&archive_id)).is_err());

    pool.close().unwrap();
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn concurrent_restore_and_delete_same_archive_are_rejected() {
    let dir = fresh_dir("mutex");
    let data_dir = dir.join("native");
    let pool = WorkspaceSessionPool::open(&data_dir, &[], Rc::new(|| NOW_MS)).unwrap();
    let app = Application::with_platform(HeadlessPlatform::new(900, 600, 1.0)).run_embedded(|_| {});
    let boot = pool.boot(None, ThemeMode::Light).unwrap();
    let shell = app.update(|cx| cx.new(|cx| boot.mount(cx).0));
    app.update(|cx| pool.deliver(cx));

    archive_and_delete_active(&pool, &app, &shell);

    let archive_a = DesktopWorkspaceArchive::new(Rc::downgrade(&pool));
    let port_b = pool.archive_port();
    let listed = block_on(archive_a.list_archived_workspaces()).unwrap();
    let archive_id = listed[0].archive_id.clone();

    let (prep_tx, prep_rx) = oneshot::channel();
    let (go_tx, go_rx) = oneshot::channel();
    archive_a.test_hooks.borrow_mut().pause_after_prepare = Some((prep_tx, go_rx));

    let mut fut_a = archive_a.restore_archived_workspace(&archive_id);
    let mut prep_rx = prep_rx;
    let _ = block_on(futures::future::poll_fn(|cx| {
        let _ = fut_a.as_mut().poll(cx);
        std::pin::Pin::new(&mut prep_rx).poll(cx)
    }))
    .unwrap();

    assert!(block_on(port_b.restore_archived_workspace(&archive_id)).is_err());
    assert!(block_on(port_b.delete_archived_workspace_permanently(&archive_id)).is_err());

    let _ = go_tx.send(());
    let restored = block_on(fut_a).unwrap();
    assert!(pool.store.allows(&restored.workspace.id));
    assert!(pool.in_flight_archives.borrow().is_empty());

    pool.close().unwrap();
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn two_window_restore_syncs_after_draining_prior_delete_and_allows_reading_doc() {
    let dir = fresh_dir("two-window");
    let data_dir = dir.join("native");
    let pool = WorkspaceSessionPool::open(&data_dir, &[], Rc::new(|| NOW_MS)).unwrap();
    let app = Application::with_platform(HeadlessPlatform::new(900, 600, 1.0)).run_embedded(|_| {});
    let boot_a = pool.boot(None, ThemeMode::Light).unwrap();
    let boot_b = pool.boot(None, ThemeMode::Light).unwrap();
    let shell_a = app.update(|cx| cx.new(|cx| boot_a.mount(cx).0));
    let shell_b = app.update(|cx| cx.new(|cx| boot_b.mount(cx).0));
    app.update(|cx| pool.deliver(cx));

    let doc_id = app.update(|cx| {
        shell_a.update(cx, |shell, cx| {
            assert!(shell.state.store.rename_workspace("Shared Backup"));
            let doc_id = shell.state.create_new_doc(DocMode::Page);
            let t = shell.state.logical_clock_ms;
            shell
                .state
                .store
                .append_paragraph(&doc_id, "Two-window restored content", t)
                .unwrap();
            assert!(shell.state.store.rename_doc(&doc_id, "Shared Doc", t + 1));
            shell.sync_editors(cx);
            doc_id
        })
    });
    let deleted_id = archive_and_delete_active(&pool, &app, &shell_a);

    // Drain the deletion event first so window B drops `deleted_id` before window A restores.
    app.update(|cx| pool.deliver(cx));
    app.update(|cx| {
        shell_b.read_with(cx, |shell, _| {
            assert!(
                !shell
                    .state
                    .store
                    .workspaces
                    .iter()
                    .any(|w| w.id == deleted_id)
            );
        });
    });

    let port_a = pool.archive_port();
    let listed = block_on(port_a.list_archived_workspaces()).unwrap();
    assert_eq!(listed.len(), 1);
    let restored = block_on(port_a.restore_archived_workspace(&listed[0].archive_id)).unwrap();
    app.update(|cx| {
        shell_a.update(cx, |shell, cx| {
            shell
                .append_local_workspace(
                    restored.workspace.clone(),
                    &restored.docs,
                    &restored.blobs,
                    restored.restored_at_ms,
                    cx,
                )
                .unwrap();
        });
        pool.deliver(cx);
    });

    app.update(|cx| {
        shell_b.update(cx, |shell, _| {
            let idx = shell
                .state
                .store
                .workspaces
                .iter()
                .position(|w| w.id == restored.workspace.id)
                .expect("window B must see restored workspace immediately after deliver");
            shell.state.switch_workspace(idx);
            shell
                .state
                .store
                .ensure_doc_hydrated(&doc_id)
                .expect("hydrate restored doc in window B");
            let entry = shell.state.store.get_doc(&doc_id).unwrap();
            assert_eq!(entry.meta.title, "Shared Doc");
            let root = entry.snapshot.root.as_ref().unwrap();
            assert!(root.walk().any(|n| matches!(
                &n.content,
                BlockContent::Paragraph { text, .. } if text.plain == "Two-window restored content"
            )));
        });
    });

    pool.close().unwrap();
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn fallback_original_id_protection_prevents_removing_shared_db_without_meta() {
    let dir = fresh_dir("fallback-meta");
    let root = archive_root(&dir);
    let sibling_without_meta = root.join("ws-shared-1700000000");
    fs::create_dir_all(&sibling_without_meta).unwrap();
    assert!(block_on(other_archive_references_original_id(
        &root,
        "ws-shared"
    )));
    assert!(!block_on(other_archive_references_original_id(
        &root, "ws-other"
    )));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn restore_interrupted_before_register_recovers_on_reopen_without_duplicate() {
    let dir = fresh_dir("crash-before-reg");
    let data_dir = dir.join("native");
    let pool = WorkspaceSessionPool::open(&data_dir, &[], Rc::new(|| NOW_MS)).unwrap();
    let app = Application::with_platform(HeadlessPlatform::new(900, 600, 1.0)).run_embedded(|_| {});
    let boot = pool.boot(None, ThemeMode::Light).unwrap();
    let shell = app.update(|cx| cx.new(|cx| boot.mount(cx).0));
    app.update(|cx| pool.deliver(cx));

    app.update(|cx| {
        shell.update(cx, |shell, cx| {
            assert!(shell.state.store.rename_workspace("Crash Before Reg"));
            shell.sync_editors(cx);
        });
    });
    archive_and_delete_active(&pool, &app, &shell);

    let archive = pool.archive_port();
    let listed = block_on(archive.list_archived_workspaces()).unwrap();
    assert_eq!(listed.len(), 1);
    let archive_id = listed[0].archive_id.clone();

    let prepared = pool
        .store
        .runtime_handle()
        .block_on(prepare_restore_on_disk(
            data_dir.clone(),
            archive_id.clone(),
            pool.store.known_workspaces(),
            pool.store.quarantined_workspaces(),
            std::collections::BTreeSet::new(),
            NOW_MS,
        ))
        .unwrap();
    let orphan_id = prepared.new_id.clone();
    let target_path = prepared.target_path.clone();
    let staged_dir = prepared.staged_archive_dir.clone();
    assert!(target_path.exists());
    assert!(staged_dir.exists());
    assert!(!archive_root(&data_dir).join(&archive_id).exists());
    // Simulate hard process exit after staging rename and before register_import.
    std::mem::forget(prepared);

    pool.close().unwrap();
    drop(shell);
    drop(pool);

    let reopened = WorkspaceSessionPool::open(&data_dir, &[], Rc::new(|| NOW_MS + 10_000)).unwrap();
    let recovered = block_on(reopened.archive_port().list_archived_workspaces()).unwrap();
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].archive_id, archive_id);
    assert_eq!(recovered[0].name, "Crash Before Reg");
    assert!(!staged_dir.exists());
    assert!(!target_path.exists());
    assert!(!reopened.store.allows(&orphan_id));

    let restored = block_on(
        reopened
            .archive_port()
            .restore_archived_workspace(&archive_id),
    )
    .unwrap();
    assert_eq!(restored.workspace.name, "Crash Before Reg");
    assert!(
        block_on(reopened.archive_port().list_archived_workspaces())
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        reopened
            .store
            .known_workspaces()
            .iter()
            .filter(|id| *id == &restored.workspace.id)
            .count(),
        1
    );

    reopened.close().unwrap();
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn restore_interrupted_after_register_cleans_staged_on_reopen_without_duplicate() {
    let dir = fresh_dir("crash-after-reg");
    let data_dir = dir.join("native");
    let pool = WorkspaceSessionPool::open(&data_dir, &[], Rc::new(|| NOW_MS)).unwrap();
    let app = Application::with_platform(HeadlessPlatform::new(900, 600, 1.0)).run_embedded(|_| {});
    let boot = pool.boot(None, ThemeMode::Light).unwrap();
    let shell = app.update(|cx| cx.new(|cx| boot.mount(cx).0));
    app.update(|cx| pool.deliver(cx));

    app.update(|cx| {
        shell.update(cx, |shell, cx| {
            assert!(shell.state.store.rename_workspace("Crash After Reg"));
            shell.sync_editors(cx);
        });
    });
    archive_and_delete_active(&pool, &app, &shell);

    let archive = pool.archive_port();
    let listed = block_on(archive.list_archived_workspaces()).unwrap();
    assert_eq!(listed.len(), 1);
    let archive_id = listed[0].archive_id.clone();

    let prepared = pool
        .store
        .runtime_handle()
        .block_on(prepare_restore_on_disk(
            data_dir.clone(),
            archive_id.clone(),
            pool.store.known_workspaces(),
            pool.store.quarantined_workspaces(),
            std::collections::BTreeSet::new(),
            NOW_MS,
        ))
        .unwrap();
    let restored_id = prepared.new_id.clone();
    let staged_dir = prepared.staged_archive_dir.clone();
    pool.store
        .register_import(&restored_id, &prepared.name)
        .unwrap();
    assert!(staged_dir.exists());
    // Simulate hard process exit after register_import and before removing `.restoring-*`.
    std::mem::forget(prepared);

    pool.close().unwrap();
    drop(shell);
    drop(pool);

    let reopened = WorkspaceSessionPool::open(&data_dir, &[], Rc::new(|| NOW_MS + 10_000)).unwrap();
    assert!(reopened.store.allows(&restored_id));
    assert!(workspace_path(&data_dir, &restored_id).unwrap().is_file());
    let listed_after = block_on(reopened.archive_port().list_archived_workspaces()).unwrap();
    assert!(listed_after.is_empty());
    assert!(!staged_dir.exists());

    reopened.close().unwrap();
    fs::remove_dir_all(&dir).unwrap();
}
