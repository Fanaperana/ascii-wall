//! Requests to a running wallpaper and its replies. The wire form is one JSON object per
//! line, tagged by `cmd` / `reply`, so a script can talk to it with any JSON tool.

use serde::{Deserialize, Serialize};

/// Bumped when a request or reply changes shape; `Status` reports it.
pub const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Request {
    Status,
    /// Show an effect name, a mod name, or a file path (image, GIF, video, mod script).
    Show {
        source: String,
    },
    Pause {
        paused: bool,
    },
    /// Re-read `look.toml` now instead of at the next file check.
    ReloadLook,
    Quit,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "reply", rename_all = "snake_case")]
pub enum Reply {
    Status(Status),
    Done,
    Failed { message: String },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub version: u32,
    pub pid: u32,
    /// What is shown, as `Show` takes it.
    pub source: String,
    pub paused: bool,
    /// The `look.toml` the wallpaper watches, if any.
    pub look_file: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_form_is_tagged_json() {
        let r = Request::Show { source: "plasma".into() };
        assert_eq!(serde_json::to_string(&r).unwrap(), r#"{"cmd":"show","source":"plasma"}"#);
        let back: Request = serde_json::from_str(r#"{"cmd":"pause","paused":true}"#).unwrap();
        assert_eq!(back, Request::Pause { paused: true });
        let f = Reply::Failed { message: "no".into() };
        assert_eq!(serde_json::to_string(&f).unwrap(), r#"{"reply":"failed","message":"no"}"#);
    }
}
