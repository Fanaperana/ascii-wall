//! Serves the control socket (`ascii_control`): the manager app and scripts send requests,
//! which become engine commands. Answers at once; the engine applies them at its next frame.

use crate::engine::Command;
use crate::sources::Input;
use ascii_control::{Reply, Request, Status, link::SOCKET};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

/// What the engine reports back: the request thread reads it for `Status`.
pub type Shared = Arc<Mutex<Status>>;

pub fn start(commands: Sender<Command>, status: Shared) {
    let served = ascii_control::serve(SOCKET, move |req| handle(&commands, &status, req));
    if let Err(e) = served {
        // Another wallpaper owns the socket: this one still runs, without remote control.
        eprintln!("control socket unavailable: {e}");
    }
}

fn handle(commands: &Sender<Command>, status: &Shared, req: Request) -> Reply {
    let cmd = match req {
        Request::Status => return Reply::Status(status.lock().unwrap_or_else(|e| e.into_inner()).clone()),
        Request::Show { source } => match Input::parse(&source) {
            Ok(input) => Command::Show(input),
            Err(e) => return Reply::Failed { message: format!("{e:#}") },
        },
        Request::Pause { paused } => Command::SetPaused(paused),
        Request::ReloadLook => Command::ReloadLook,
        Request::Quit => Command::Quit,
    };
    match commands.send(cmd) {
        Ok(()) => Reply::Done,
        Err(_) => Reply::Failed { message: "the render thread has stopped".into() },
    }
}
