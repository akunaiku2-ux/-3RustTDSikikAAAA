#![forbid(unsafe_code)]

use std::{collections::VecDeque, error::Error, io, sync::{Arc, Mutex}};

#[cfg(feature = "axum-server")]
use axum::http;
#[cfg(feature = "hyper-server")]
use hyper::http;
use http::{
    Method, Request, Response, StatusCode,
    header::{ACCEPT_RANGES, CONTENT_LENGTH, CONTENT_RANGE, RANGE},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

const DATA: &[u8] = b"0123456789";
// Fixed capability for a synthetic fixture, never used in the app.
const FILE: &str = "/fixture-a/file1";
const BUDGET: usize = 4;

type Range = (usize, usize);
type Shared = Arc<Mutex<Cache>>;

#[derive(Default)]
struct Cache {
    entries: VecDeque<(Range, Vec<u8>)>,
    used: usize,
    hits: usize,
    evictions: usize,
}

impl Cache {
    fn read(&mut self, range: Range) -> Vec<u8> {
        if let Some((_, data)) = self.entries.iter().find(|(key, _)| *key == range) {
            self.hits += 1;
            return data.clone();
        }
        let data = DATA[range.0..range.1].to_vec();
        if data.len() <= BUDGET {
            while self.used + data.len() > BUDGET {
                let Some((_, old)) = self.entries.pop_front() else {
                    break;
                };
                self.used -= old.len();
                self.evictions += 1;
            }
            self.used += data.len();
            self.entries.push_back((range, data.clone()));
        }
        data
    }
}

fn bounds(value: &str, len: usize) -> Option<(usize, usize)> {
    let (first, last) = value.strip_prefix("bytes=")?.split_once('-')?;
    let (start, end) = if first.is_empty() {
        (len.saturating_sub(last.parse::<usize>().ok()?), len)
    } else {
        let end = if last.is_empty() {
            len
        } else {
            last.parse::<usize>().ok()?.saturating_add(1).min(len)
        };
        (first.parse().ok()?, end)
    };
    (start < end).then_some((start, end))
}

fn reply<T>(req: Request<T>, cache: &Shared) -> Result<Response<Vec<u8>>, http::Error> {
    let mut builder = Response::builder().header(ACCEPT_RANGES, "bytes");
    if req.uri().path() != FILE || req.uri().query().is_some() {
        return builder.status(StatusCode::NOT_FOUND).body(Vec::new());
    }
    let head = req.method() == Method::HEAD;
    if req.method() != Method::GET && !head {
        return builder.status(StatusCode::METHOD_NOT_ALLOWED).body(Vec::new());
    }
    if head {
        return builder.header(CONTENT_LENGTH, DATA.len()).body(Vec::new());
    }
    let range = if let Some(value) = req.headers().get(RANGE) {
        let Some((start, end)) = value.to_str().ok().and_then(|v| bounds(v, DATA.len())) else {
            return builder
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(CONTENT_RANGE, format!("bytes */{}", DATA.len()))
                .body(Vec::new());
        };
        builder = builder
            .status(StatusCode::PARTIAL_CONTENT)
            .header(CONTENT_RANGE, format!("bytes {start}-{}/{}", end - 1, DATA.len()));
        (start, end)
    } else {
        (0, DATA.len())
    };
    let Ok(mut cache) = cache.lock() else {
        return builder.status(StatusCode::INTERNAL_SERVER_ERROR).body(Vec::new());
    };
    let body = cache.read(range);
    builder.header(CONTENT_LENGTH, body.len()).body(body)
}

#[cfg(feature = "axum-server")]
async fn serve(listener: TcpListener, cache: Shared) -> io::Result<()> {
    use axum::{Router, body::Body, routing::any};
    let app = Router::new().fallback(any(move |request: Request<Body>| async move {
        reply(request, &cache).map(|response| response.map(Body::from))
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
    }));
    axum::serve(listener, app).await
}

#[cfg(feature = "hyper-server")]
async fn serve(listener: TcpListener, cache: Shared) -> io::Result<()> {
    use http_body_util::Full;
    use hyper::{body::Bytes, server::conn::http1, service::service_fn};
    use hyper_util::rt::TokioIo;
    // The fixture drives requests serially. It is not a production accept loop.
    loop {
        let (stream, _) = listener.accept().await?;
        http1::Builder::new().serve_connection(TokioIo::new(stream), service_fn(|request| async {
            reply(request, &cache).map(|response| response.map(|body| Full::new(Bytes::from(body))))
        })).await.map_err(io::Error::other)?;
    }
}

async fn exchange(addr: std::net::SocketAddr, method: &str, path: &str, range: &str) -> io::Result<String> {
    let mut stream = TcpStream::connect(addr).await?;
    let req = format!("{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n{range}\r\n");
    stream.write_all(req.as_bytes()).await?;
    let mut response = String::new();
    stream.take(4096).read_to_string(&mut response).await?;
    Ok(response)
}

async fn fixture() -> Result<(), Box<dyn Error>> {
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await?;
    let addr = listener.local_addr()?;
    let cache = Shared::default();
    let server = tokio::spawn(serve(listener, Arc::clone(&cache)));
    for (path, method, range, expected, content_range, body) in [
        (FILE, "GET", "", "200", "", "0123456789"),
        (FILE, "GET", "Range: bytes=3-5\r\n", "206", "bytes 3-5/10", "345"),
        (FILE, "GET", "Range: bytes=3-5\r\n", "206", "bytes 3-5/10", "345"),
        (FILE, "GET", "Range: bytes=-2\r\n", "206", "bytes 8-9/10", "89"),
        (FILE, "GET", "Range: bytes=9-\r\n", "206", "bytes 9-9/10", "9"),
        (FILE, "GET", "Range: bytes=10-\r\n", "416", "bytes */10", ""),
        (FILE, "GET", "Range: bytes=1-2,4-6\r\n", "416", "bytes */10", ""),
        (FILE, "HEAD", "Range: bytes=1-2\r\n", "200", "", ""),
        ("/fixture-a/file2", "GET", "", "404", "", ""),
        ("/fixture-b/file1", "GET", "", "404", "", ""),
    ] {
        let response = exchange(addr, method, path, range).await?;
        let (headers, actual) = response.split_once("\r\n\r\n").ok_or(io::ErrorKind::InvalidData)
            .map_err(io::Error::from)?;
        assert_eq!(headers.split_whitespace().nth(1), Some(expected));
        assert_eq!(actual, body);
        if !content_range.is_empty() {
            assert!(headers.lines().any(|line| line.eq_ignore_ascii_case(&format!("content-range: {content_range}"))));
        }
    }
    server.abort();
    assert!(server.await.is_err_and(|err| err.is_cancelled()));
    assert!(TcpStream::connect(addr).await.is_err());
    {
        let cache = cache.lock().map_err(|_| io::Error::other("cache lock"))?;
        assert_eq!((cache.used, cache.hits, cache.evictions), (3, 1, 1));
    }
    cancel_pending_read().await?;
    Ok(())
}

async fn cancel_pending_read() -> Result<(), Box<dyn Error>> {
    // Hold a test lease through a blocked source read; abort must drop that lease.
    let owner = Arc::new(());
    let read_lease = Arc::clone(&owner);
    let (started, ready) = tokio::sync::oneshot::channel();
    let task = tokio::spawn(async move {
        started.send(()).map_err(|_| io::ErrorKind::BrokenPipe)?;
        std::future::pending::<()>().await;
        drop(read_lease);
        Ok::<_, io::ErrorKind>(())
    });
    ready.await?;
    assert_eq!(Arc::strong_count(&owner), 2);
    task.abort();
    assert!(task.await.is_err_and(|err| err.is_cancelled()));
    assert_eq!(Arc::strong_count(&owner), 1);
    Ok(())
}

#[cfg_attr(feature = "multi", tokio::main(flavor = "multi_thread", worker_threads = 2))]
#[cfg_attr(not(feature = "multi"), tokio::main(flavor = "current_thread"))]
async fn main() -> Result<(), Box<dyn Error>> {
    tokio::time::timeout(std::time::Duration::from_secs(5), fixture()).await?
}
