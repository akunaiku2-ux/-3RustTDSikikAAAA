#![forbid(unsafe_code)]

use std::sync::Arc;
use std::time::Duration;

use grammers_client::session::storages::MemorySession;
use grammers_client::tl::{enums, functions, types};
use grammers_client::{Client, InvocationError, SenderPool, sender::RpcError};

async fn closed_transport() {
    let pool = SenderPool::new(Arc::new(MemorySession::default()), 0);
    // No runner ever starts: the API calls can only reach a closed channel.
    drop(pool.runner);
    let client = Client::new(pool.handle);
    let first = functions::upload::SaveBigFilePart {
        file_id: 1,
        file_part: 0,
        file_total_parts: 2,
        bytes: vec![1],
    };
    let second = functions::upload::SaveBigFilePart { file_part: 1, ..first.clone() };
    let read = functions::upload::GetFile {
        precise: true,
        cdn_supported: false,
        location: enums::InputFileLocation::InputDocumentFileLocation(types::InputDocumentFileLocation {
            id: 1,
            access_hash: 0,
            file_reference: Vec::new(),
            thumb_size: String::new(),
        }),
        offset: 2_147_483_648,
        limit: 524_288,
    };
    let (first, second, read, login, bot) = tokio::join!(
        client.invoke(&first), client.invoke(&second), client.invoke(&read),
        client.request_login_code("", ""), client.bot_sign_in("", ""),
    );
    assert!(matches!(first, Err(InvocationError::Dropped(_))));
    assert!(matches!(second, Err(InvocationError::Dropped(_))));
    assert!(matches!(read, Err(InvocationError::Dropped(_))));
    assert!(matches!(login, Err(InvocationError::Dropped(_))));
    assert!(matches!(bot, Err(InvocationError::Dropped(_))));
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), tokio::time::error::Elapsed> {
    let err = RpcError::from(types::RpcError {
        error_code: 420,
        error_message: "FLOOD_WAIT_901".into(),
    });
    assert_eq!(err.name, "FLOOD_WAIT");
    assert_eq!(err.value, Some(901));
    tokio::time::timeout(Duration::from_secs(3), closed_transport()).await
}
