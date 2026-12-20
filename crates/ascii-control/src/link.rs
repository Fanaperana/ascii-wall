//! The local socket: a named pipe on Windows, a Unix socket elsewhere. The wallpaper
//! serves it; a client connects, writes one request line and reads one reply line.

use crate::protocol::{Reply, Request};
use interprocess::local_socket::{GenericFilePath, GenericNamespaced, ListenerOptions, Name, Stream, prelude::*};
use std::io::{BufRead, BufReader, Read, Write};

/// The socket a running wallpaper serves.
pub const SOCKET: &str = "ascii-wall.sock";
/// A connection is closed after this many bytes: requests are small, and the socket is
/// open to every program of the user.
const MAX_BYTES: u64 = 64 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum LinkError {
    #[error("the wallpaper is not running")]
    NotRunning,
    #[error("socket error: {0}")]
    Io(#[from] std::io::Error),
    #[error("bad message: {0}")]
    Json(#[from] serde_json::Error),
    #[error("the wallpaper closed the connection without a reply")]
    NoReply,
}

fn name(socket: &str) -> std::io::Result<Name<'static>> {
    if GenericNamespaced::is_supported() {
        socket.to_string().to_ns_name::<GenericNamespaced>()
    } else {
        std::env::temp_dir().join(socket).to_fs_name::<GenericFilePath>().map(|n| n.into_owned())
    }
}

/// Sends one request to the wallpaper on `socket` and waits for the reply.
pub fn request(socket: &str, req: &Request) -> Result<Reply, LinkError> {
    let conn = Stream::connect(name(socket)?).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused => LinkError::NotRunning,
        _ => LinkError::Io(e),
    })?;
    let mut line = serde_json::to_string(req)?;
    line.push('\n');
    let mut conn = BufReader::new(conn);
    conn.get_mut().write_all(line.as_bytes())?;
    let mut reply = String::new();
    if conn.read_line(&mut reply)? == 0 {
        return Err(LinkError::NoReply);
    }
    Ok(serde_json::from_str(&reply)?)
}

/// Serves `socket` on a background thread: each request line goes to `handle`, its reply
/// goes back. Fails at once if the socket cannot be created (another wallpaper owns it).
pub fn serve(socket: &str, handle: impl Fn(Request) -> Reply + Send + 'static) -> Result<(), LinkError> {
    let listener = ListenerOptions::new().name(name(socket)?).create_sync()?;
    std::thread::Builder::new().name("control".into()).spawn(move || {
        for conn in listener.incoming() {
            let Ok(conn) = conn else { continue };
            // One client at a time: every request is answered without waiting on a frame.
            let mut reader = BufReader::new(conn.take(MAX_BYTES));
            let mut line = String::new();
            while matches!(reader.read_line(&mut line), Ok(n) if n > 0) {
                let reply = match serde_json::from_str::<Request>(&line) {
                    Ok(req) => handle(req),
                    Err(e) => Reply::Failed { message: format!("bad request: {e}") },
                };
                line.clear();
                let Ok(mut out) = serde_json::to_string(&reply) else { break };
                out.push('\n');
                if reader.get_mut().get_mut().write_all(out.as_bytes()).is_err() {
                    break;
                }
            }
        }
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Status;

    #[test]
    fn a_request_gets_the_handlers_reply() {
        let socket = format!("ascii-wall-test-{}.sock", std::process::id());
        serve(&socket, |req| match req {
            Request::Status => Reply::Status(Status { source: "plasma".into(), ..Default::default() }),
            Request::Show { source } if source == "missing" => Reply::Failed { message: "not found".into() },
            _ => Reply::Done,
        })
        .unwrap();
        let status = request(&socket, &Request::Status).unwrap();
        assert!(matches!(status, Reply::Status(s) if s.source == "plasma"));
        assert_eq!(request(&socket, &Request::Pause { paused: true }).unwrap(), Reply::Done);
        let failed = request(&socket, &Request::Show { source: "missing".into() }).unwrap();
        assert_eq!(failed, Reply::Failed { message: "not found".into() });
    }

    #[test]
    fn no_server_means_not_running() {
        let err = request("ascii-wall-nobody-serves-this.sock", &Request::Status).unwrap_err();
        assert!(matches!(err, LinkError::NotRunning), "{err}");
    }
}
