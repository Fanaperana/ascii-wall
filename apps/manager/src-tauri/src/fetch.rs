//! Image URLs: download once into the library folder and keep the copy. A later add of the
//! same URL uses the copy when the network fails. A web page instead of a picture is read
//! for its `og:image`, so a photo page link works too.

use crate::error::{AppError, AppResult};
use crate::paths;
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::time::Duration;

/// Larger downloads stop: a wallpaper photo is a few MB.
const MAX_BYTES: usize = 40 * 1024 * 1024;

pub struct Fetched {
    pub path: PathBuf,
    /// True when the network failed and an earlier copy was used.
    pub cached: bool,
}

fn key(url: &str) -> String {
    Sha256::digest(url.as_bytes())[..8].iter().map(|b| format!("{b:02x}")).collect()
}

/// An earlier download of `url`, whatever its extension.
fn cached(url: &str) -> AppResult<Option<PathBuf>> {
    let prefix = format!("url-{}.", key(url));
    Ok(std::fs::read_dir(paths::library()?)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&prefix))))
}

pub async fn image(url: &str) -> AppResult<Fetched> {
    let parsed = url.trim();
    if !(parsed.starts_with("https://") || parsed.starts_with("http://")) {
        return Err(AppError::msg("an image URL starts with http:// or https://"));
    }
    match download(parsed, true).await {
        Ok(path) => Ok(Fetched { path, cached: false }),
        Err(e) => match cached(parsed)? {
            Some(path) => Ok(Fetched { path, cached: true }),
            None => Err(e),
        },
    }
}

fn client() -> AppResult<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent("ascii-wall-manager/0.1")
        .build()
        .map_err(|e| AppError::msg(format!("cannot start the downloader: {e}")))
}

async fn download(url: &str, follow_page: bool) -> AppResult<PathBuf> {
    let net = |e: reqwest::Error| AppError::msg(format!("cannot download {url}: {e}"));
    let res = client()?.get(url).send().await.map_err(net)?;
    if !res.status().is_success() {
        return Err(AppError::msg(format!("{url} answered {}", res.status())));
    }
    let kind = res.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    let mut body = Vec::new();
    let mut stream = res.bytes_stream();
    while let Some(chunk) = stream.next().await {
        body.extend_from_slice(&chunk.map_err(net)?);
        if body.len() > MAX_BYTES {
            return Err(AppError::msg(format!("{url} is over 40 MB")));
        }
    }
    if kind.starts_with("text/html") {
        let found = og_image(&String::from_utf8_lossy(&body)).filter(|_| follow_page);
        return match found {
            Some(img) => Box::pin(download(&absolute(url, &img), false)).await.map(|p| {
                // Keep the copy under the page URL as well, so the page link works offline.
                let alias = p.with_file_name(format!(
                    "url-{}.{}",
                    key(url),
                    p.extension().unwrap_or_default().to_string_lossy()
                ));
                std::fs::copy(&p, &alias).map(|_| alias).unwrap_or(p)
            }),
            None => Err(AppError::msg(format!("{url} is a web page with no picture in it"))),
        };
    }
    let format = image::guess_format(&body).map_err(|_| unsupported(url, &kind))?;
    if !matches!(
        format,
        image::ImageFormat::Png
            | image::ImageFormat::Jpeg
            | image::ImageFormat::Gif
            | image::ImageFormat::WebP
            | image::ImageFormat::Bmp
    ) {
        return Err(unsupported(url, &kind));
    }
    // A full decode, so a truncated file is refused now rather than on the desktop.
    image::load_from_memory_with_format(&body, format)
        .map_err(|e| AppError::msg(format!("{url} is a broken picture: {e}")))?;
    let ext = format.extensions_str().first().copied().unwrap_or("png");
    let path = paths::library()?.join(format!("url-{}.{ext}", key(url)));
    std::fs::write(&path, &body)?;
    Ok(path)
}

fn unsupported(url: &str, kind: &str) -> AppError {
    let what = match kind.split(';').next().unwrap_or("").trim() {
        "" => "an unknown kind of file".to_string(),
        k => k.to_string(),
    };
    AppError::msg(format!("{url} is {what}; ascii-wall reads PNG, JPEG, GIF, WebP and BMP"))
}

/// The `og:image` (or `twitter:image`) of an HTML page.
fn og_image(html: &str) -> Option<String> {
    for tag in html.split('<').filter(|t| t.starts_with("meta")) {
        let lower = tag.to_ascii_lowercase();
        let names = ["og:image", "og:image:url", "og:image:secure_url", "twitter:image"];
        // The name must end at its quote: og:image:width is not the picture.
        let named = names.iter().any(|n| lower.contains(&format!("\"{n}\"")) || lower.contains(&format!("'{n}'")));
        if !named {
            continue;
        }
        let start = lower.find("content=")? + "content=".len();
        let quote = tag[start..].chars().next()?;
        let rest = &tag[start + 1..];
        let end = rest.find(quote)?;
        return Some(rest[..end].replace("&amp;", "&"));
    }
    None
}

/// Resolves a `/path` or `//host/path` link against the page URL.
fn absolute(page: &str, link: &str) -> String {
    if link.starts_with("http://") || link.starts_with("https://") {
        return link.to_string();
    }
    let scheme_end = page.find("://").map_or(0, |i| i + 3);
    if let Some(rest) = link.strip_prefix("//") {
        return format!("{}{rest}", &page[..scheme_end]);
    }
    let host_end = page[scheme_end..].find('/').map_or(page.len(), |i| i + scheme_end);
    format!("{}/{}", &page[..host_end], link.trim_start_matches('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_page_picture() {
        let html = r#"<html><head><meta name="x" content="y"><meta property="og:image" content="https://cdn.example/a.jpg?w=1&amp;h=2"/></head>"#;
        assert_eq!(og_image(html).as_deref(), Some("https://cdn.example/a.jpg?w=1&h=2"));
        assert_eq!(og_image("<meta property='og:image' content='/p.png'>").as_deref(), Some("/p.png"));
        assert_eq!(og_image(r#"<meta property="og:image:width" content="1200">"#), None);
        assert_eq!(og_image("<p>no meta</p>"), None);
    }

    #[test]
    fn resolves_relative_links() {
        assert_eq!(absolute("https://a.com/x/y", "/img.png"), "https://a.com/img.png");
        assert_eq!(absolute("https://a.com/x", "//cdn.b.com/i.png"), "https://cdn.b.com/i.png");
        assert_eq!(absolute("https://a.com", "https://c.com/i.png"), "https://c.com/i.png");
    }
}
