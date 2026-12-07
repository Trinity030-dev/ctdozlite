use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use zalo_rust::account_manager;
use zalo_rust::gui::WorkerCmd;
use zalo_rust::scheduler::{self, ScheduledDispatchScope};
use zalo_rust::session::{LoginInfo, Session};
use zalo_rust::storage_manager::{attachment_download_dir, write_unique_file_atomic};

struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "ctdz-account-download-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).expect("create isolated scratch directory");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn session_for(uin: &str) -> Session {
    let mut session = Session::new(false, false, false).expect("create offline session");
    session.login = Some(LoginInfo {
        uin: uin.into(),
        ..Default::default()
    });
    session
}

#[tokio::test]
async fn switched_session_cannot_dispatch_claims_and_unstarted_messages_remain_pending() {
    let scratch = ScratchDir::new();
    let db = scratch.path().join("account-A.db");
    let db = db.to_str().unwrap();
    account_manager::set_active_uin("account-A");
    let scope = ScheduledDispatchScope::capture();
    let item = scheduler::schedule_message(
        db,
        "recipient-A",
        "Recipient A",
        false,
        "Only account A may send this",
        1001,
        1000,
    )
    .unwrap();
    let due = scheduler::claim_due_scheduled_messages(db, 1002).unwrap();
    assert_eq!(due.len(), 1);
    let shared = std::sync::Arc::new(tokio::sync::Mutex::new(session_for("account-A")));
    let mut switch_guard = shared.lock().await;
    let waiting_session = shared.clone();
    let check = tokio::spawn(async move {
        let session = waiting_session.lock().await.clone();
        scope.matches_session(&session)
    });
    tokio::task::yield_now().await;
    account_manager::set_active_uin("account-B");
    *switch_guard = session_for("account-B");
    drop(switch_guard);
    assert!(
        !check.await.unwrap(),
        "a replacement account must not send account A's claimed text"
    );
    assert!(scheduler::release_claimed_scheduled_message(db, item.id).unwrap());
    let remaining = scheduler::list_pending_scheduled(db, None).unwrap();
    assert_eq!(remaining[0].status, "pending");
    assert_eq!(remaining[0].thread_id, "recipient-A");
    assert_eq!(remaining[0].text, "Only account A may send this");

    let scope_b = ScheduledDispatchScope::capture();
    assert!(scope_b.matches_session(&session_for("account-B")));
    assert!(
        !ScheduledDispatchScope::capture_for_account("account-A")
            .matches_session(&session_for("account-B")),
        "a delayed attachment command must retain its originating account"
    );
    account_manager::set_active_uin("account-A");
    account_manager::set_active_uin("account-B");
    assert!(
        !scope_b.matches_session(&session_for("account-B")),
        "switching away and back invalidates an old batch"
    );
    account_manager::set_active_uin("account-A");
    let batch_scope = ScheduledDispatchScope::capture_for_account("account-A");
    let batch_session = session_for("account-A");
    assert!(batch_scope.matches_session(&batch_session));
    account_manager::set_active_uin("account-B");
    assert!(
        !batch_scope.matches_session(&batch_session),
        "switching after one attachment prevents dispatch of the remaining batch and caption"
    );
    assert!(!batch_scope.matches_session(&session_for("account-B")));
    account_manager::set_active_uin("account-A");

    let (command_tx, mut command_rx) = tokio::sync::mpsc::unbounded_channel();
    assert!(command_tx
        .send(WorkerCmd::SendAttachments {
            scope: ScheduledDispatchScope::capture_for_account("account-A"),
            to_id: "recipient-A".into(),
            is_group: false,
            paths: vec![PathBuf::from("attachment-A.txt")],
            caption: "Account A caption".into(),
            original_hd: false,
        })
        .is_ok());
    account_manager::set_active_uin("account-B");
    account_manager::set_active_uin("account-A");
    let WorkerCmd::SendAttachments { scope, .. } = command_rx.recv().await.unwrap() else {
        panic!("expected queued attachment command");
    };
    assert_eq!(scope.account_uin(), "account-A");
    assert!(
        !scope.matches_session(&session_for("account-A")),
        "a command delayed in the queue must not adopt a later activation of account A"
    );
    assert!(ScheduledDispatchScope::capture_for_account("account-A")
        .matches_session(&session_for("account-A")));

    assert_eq!(
        scheduler::claim_due_scheduled_messages(db, 1003)
            .unwrap()
            .len(),
        1
    );
    scheduler::mark_scheduled_sent(db, item.id).unwrap();
    assert!(!scheduler::release_claimed_scheduled_message(db, item.id).unwrap());
    assert!(scheduler::list_pending_scheduled(db, None)
        .unwrap()
        .is_empty());
    account_manager::set_active_uin("");
}

#[test]
fn configured_download_directory_preserves_account_isolation_names_and_collisions() {
    let scratch = ScratchDir::new();
    let chosen = scratch.path().join("Chosen downloads");
    let chosen_str = chosen.to_str().unwrap();
    let account_a = attachment_download_dir(chosen_str, "account-A").unwrap();
    let account_b = attachment_download_dir(chosen_str, "account-B").unwrap();
    assert_eq!(account_a, chosen.join("account-A"));
    assert_eq!(account_b, chosen.join("account-B"));
    let name = zalo_rust::chat::resolve_attachment_file_name(Some("report.pdf (128 KB)"), "", "");
    let (first_name, first_path) = write_unique_file_atomic(&account_a, &name, b"A first").unwrap();
    let (second_name, second_path) =
        write_unique_file_atomic(&account_a, &name, b"A second").unwrap();
    let (other_name, other_path) = write_unique_file_atomic(&account_b, &name, b"B first").unwrap();
    assert_eq!(first_name, "report.pdf");
    assert_eq!(second_name, "report (1).pdf");
    assert_eq!(other_name, "report.pdf");
    assert_eq!(std::fs::read(&first_path).unwrap(), b"A first");
    assert_eq!(std::fs::read(&second_path).unwrap(), b"A second");
    assert_eq!(std::fs::read(&other_path).unwrap(), b"B first");
    assert_eq!(Path::new(&first_path).parent(), Some(account_a.as_path()));
    let hostile =
        zalo_rust::chat::resolve_attachment_file_name(Some("../outside\\file.pdf"), "", "");
    let (_, hostile_path) = write_unique_file_atomic(&account_a, &hostile, b"safe").unwrap();
    assert_eq!(Path::new(&hostile_path).parent(), Some(account_a.as_path()));
    assert!(attachment_download_dir(chosen_str, "../other-account").is_err());
    assert!(attachment_download_dir(chosen_str, "").is_err());
}
