//! Sends one JSON request to the running wallpaper and prints the reply:
//! `cargo run -p ascii-control --example ctl -- '{"cmd":"status"}'`

use ascii_control::{Request, link::SOCKET, request};

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_else(|| r#"{"cmd":"status"}"#.into());
    let req: Request = match serde_json::from_str(&arg) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("bad request {arg}: {e}");
            std::process::exit(2);
        }
    };
    match request(SOCKET, &req) {
        Ok(reply) => println!("{}", serde_json::to_string(&reply).unwrap_or_default()),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
