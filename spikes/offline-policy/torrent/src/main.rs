#![forbid(unsafe_code)]

use std::{error::Error, time::Duration};

use librqbit::{AddTorrent, AddTorrentOptions, AddTorrentResponse, Session, SessionOptions};

// Synthetic metadata for a one-byte payload; no network endpoints or real content.
const METADATA: &[u8] = b"d4:infod6:lengthi1e4:name11:fixture.bin12:piece lengthi16384e6:pieces20:01234567890123456789ee";

async fn fixture() -> Result<(), Box<dyn Error>> {
    let temp = tempfile::tempdir()?;
    let session = Session::new_with_opts(
        temp.path().to_owned(),
        SessionOptions {
            dht: None,
            listen: None,
            disable_trackers: true,
            disable_local_service_discovery: true,
            ..SessionOptions::default()
        },
    )
    .await?;
    let list = |index| {
        session.add_torrent(
            AddTorrent::from_bytes(METADATA),
            Some(AddTorrentOptions {
                list_only: true,
                only_files: Some(vec![index]),
                ..AddTorrentOptions::default()
            }),
        )
    };
    let response = list(0).await;
    let rejected = list(1).await;
    session.stop().await;
    assert!(matches!(
        response?,
        AddTorrentResponse::ListOnly(ref files) if files.only_files.as_deref() == Some(&[0])
    ));
    assert!(rejected.is_err());
    assert!(temp.path().read_dir()?.next().is_none());
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    tokio::time::timeout(Duration::from_secs(10), fixture()).await?
}
