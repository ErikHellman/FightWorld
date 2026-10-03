//! One task writes every save, in the order the game asked for them.

use tokio::sync::{mpsc, oneshot};

use crate::store::{Store, StoredProgress};

pub enum SaveJob {
    Save {
        account_id: i64,
        name_key: String,
        progress: StoredProgress,
    },
    /// Answered once every save sent before it is written.
    Flush(oneshot::Sender<()>),
}

/// Starts the saver. It runs until every sender is dropped.
pub fn spawn_saver(store: Store) -> mpsc::Sender<SaveJob> {
    let (tx, mut rx) = mpsc::channel(1024);
    tokio::spawn(async move {
        while let Some(job) = rx.recv().await {
            match job {
                SaveJob::Save { account_id, name_key, progress } => {
                    if let Err(error) = store.save_progress(account_id, &name_key, &progress).await {
                        tracing::error!("saving account {account_id} failed: {error:?}");
                    }
                }
                SaveJob::Flush(done) => {
                    let _ = done.send(());
                }
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use fightworld_game::world::name_key;
    use fightworld_protocol::{Appearance, Character, ClassId, Gender};

    use super::*;

    #[tokio::test]
    async fn saves_are_written_before_a_flush_is_answered() {
        let store = Store::memory();
        let account = store.upsert_account("dev", "s", "Ada").await.unwrap();
        let look = Appearance { class: ClassId::Mage, color_scheme: 0, show_headgear: true, show_back: true };
        let character = Character { name: "Ada".into(), gender: Gender::They, appearance: look };
        store.save_character(account.id, &character).await.unwrap();
        let saver = spawn_saver(store.clone());
        let progress = StoredProgress { level: 4, ..StoredProgress::fresh() };
        let job = SaveJob::Save { account_id: account.id, name_key: name_key("Ada"), progress: progress.clone() };
        saver.send(job).await.unwrap();
        let (done, flushed) = oneshot::channel();
        saver.send(SaveJob::Flush(done)).await.unwrap();
        flushed.await.unwrap();
        assert_eq!(store.progress(account.id).await.unwrap(), Some(progress));
    }
}
