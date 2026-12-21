//! Public GitHub pages that do not use the REST API.
//!
//! Update checks use the `/releases/latest` redirect and the releases Atom
//! feed. Both are ordinary github.com pages, so polling for updates does not
//! spend the GitHub API rate limit. Asset links come from the public expanded
//! assets page and point at the normal browser download URL.
#![allow(dead_code)]

use std::io::Read;

#[derive(Clone, Debug)]
pub struct PublicAsset {
    pub name: String,
    pub url: String,
    pub digest: Option<String>,
}

#[derive(Clone, Debug)]
pub struct PublicRelease {
    pub tag: String,
    pub name: String,
    pub published: String,
    pub body: String,
    pub prerelease: bool,
    pub draft: bool,
    pub assets: Vec<PublicAsset>,
}

fn request(url: &str, user_agent: &str, token: Option<&str>, accept: &str) -> ureq::Request {
    let mut req = ureq::get(url)
        .set("User-Agent", user_agent)
        .set("Accept", accept);
    if let Some(token) = token.map(str::trim).filter(|t| !t.is_empty()) {
        req = req.set("Authorization", &format!("Bearer {token}"));
    }
    req
}

fn get_text(url: &str, user_agent: &str, token: Option<&str>) -> Result<String, String> {
    let resp = request(url, user_agent, token, "text/html,application/atom+xml")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(404, _) => "GitHub has no such page (404). Publish a release first.".to_string(),
            ureq::Error::Status(c, _) => format!("GitHub returned HTTP {c}."),
            ureq::Error::Transport(t) => format!("Network error: {t}"),
        })?;
    resp.into_string()
        .map_err(|e| format!("cannot read the GitHub answer: {e}"))
}

fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let tail = &rest[pos..];
        let Some(end) = tail.find(';').filter(|end| *end <= 10) else {
            out.push('&');
            rest = &tail[1..];
            continue;
        };
        let entity = &tail[1..end];
        let replacement = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            "hellip" => Some('…'),
            "mdash" => Some('-'),
            "ndash" => Some('-'),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                u32::from_str_radix(&entity[2..], 16).ok().and_then(char::from_u32)
            }
            _ if entity.starts_with('#') => entity[1..].parse::<u32>().ok().and_then(char::from_u32),
            _ => None,
        };
        if let Some(ch) = replacement {
            out.push(ch);
            rest = &tail[end + 1..];
        } else {
            out.push('&');
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

/// Turn the small HTML subset GitHub puts in an Atom entry into simple
/// Markdown, so the app can draw it as rich text instead of raw `.md` or tags.
fn html_to_simple_markdown(html: &str) -> String {
    let mut text = decode_entities(html);
    for (from, to) in [
        ("<h1>", "# "),
        ("</h1>", "\n\n"),
        ("<h2>", "## "),
        ("</h2>", "\n\n"),
        ("<h3>", "### "),
        ("</h3>", "\n\n"),
        ("<li>", "- "),
        ("</li>", "\n"),
        ("</p>", "\n\n"),
        ("<br>", "\n"),
        ("<br/>", "\n"),
        ("<br />", "\n"),
        ("<strong>", "**"),
        ("</strong>", "**"),
        ("<b>", "**"),
        ("</b>", "**"),
        ("<em>", "*"),
        ("</em>", "*"),
        ("<i>", "*"),
        ("</i>", "*"),
        ("<code>", "`"),
        ("</code>", "`"),
    ] {
        text = text.replace(from, to);
    }
    let mut stripped = String::with_capacity(text.len());
    let mut in_tag = false;
    for ch in text.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => stripped.push(ch),
            _ => {}
        }
    }
    let mut lines: Vec<String> = Vec::new();
    let mut blank = false;
    for raw in stripped.lines() {
        let line = raw.trim().to_string();
        if line.is_empty() {
            if !blank {
                lines.push(String::new());
            }
            blank = true;
        } else {
            lines.push(line);
            blank = false;
        }
    }
    lines.join("\n").trim().to_string()
}

fn field_after(block: &str, open: &str, close: &str) -> String {
    let Some(start) = block.find(open) else {
        return String::new();
    };
    let rest = &block[start..];
    let Some(tag_end) = rest.find('>') else {
        return String::new();
    };
    let after = &rest[tag_end + 1..];
    let end = after.find(close).unwrap_or(after.len());
    after[..end].trim().to_string()
}

/// The tag that `/releases/latest` redirects to. This is one ordinary
/// github.com request and does not touch the GitHub API.
pub fn latest_tag(repo: &str, user_agent: &str, token: Option<&str>) -> Result<String, String> {
    let url = format!("https://github.com/{repo}/releases/latest");
    let resp = request(&url, user_agent, token, "text/html").call().map_err(|e| match e {
        ureq::Error::Status(404, _) => {
            "GitHub has no normal release with a version tag for that repository. Publish a normal release."
                .to_string()
        }
        ureq::Error::Status(c, _) => format!("GitHub returned HTTP {c}."),
        ureq::Error::Transport(t) => format!("Network error: {t}"),
    })?;
    let final_url = resp.get_url().to_string();
    let Some(rest) = final_url.split("/releases/tag/").nth(1) else {
        return Err("GitHub did not redirect to a release tag.".to_string());
    };
    let tag = rest.split(['?', '#', '/']).next().unwrap_or("").trim();
    if tag.is_empty() {
        return Err("GitHub sent an empty release tag.".to_string());
    }
    Ok(decode_entities(tag))
}

/// All releases in the public Atom feed, newest first. No API quota is used.
pub fn feed_releases(repo: &str, user_agent: &str, token: Option<&str>) -> Result<Vec<PublicRelease>, String> {
    let url = format!("https://github.com/{repo}/releases.atom");
    let body = get_text(&url, user_agent, token)?;
    let mut out = Vec::new();
    for block in body.split("<entry>").skip(1) {
        let block = block.split("</entry>").next().unwrap_or(block);
        let Some(link_pos) = block.find("releases/tag/") else {
            continue;
        };
        let rest = &block[link_pos + "releases/tag/".len()..];
        let raw_tag = rest.split(['"', '<', '?', '#']).next().unwrap_or("").trim();
        if raw_tag.is_empty() {
            continue;
        }
        let tag = decode_entities(raw_tag);
        let title = decode_entities(&field_after(block, "<title>", "</title>"));
        let updated = decode_entities(&field_after(block, "<updated>", "</updated>"));
        let content = field_after(block, "<content", "</content>");
        let body_text = html_to_simple_markdown(&content);
        out.push(PublicRelease {
            prerelease: tag.trim_start_matches(['v', 'V']).contains('-'),
            draft: false,
            tag,
            name: if title.trim().is_empty() { String::new() } else { title },
            published: updated,
            body: body_text,
            assets: Vec::new(),
        });
    }
    if out.is_empty() {
        return Err("GitHub has no published release with a version tag for that repository. Publish one.".to_string());
    }
    Ok(out)
}

fn asset_file_name(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    if !lower.ends_with(".exe") {
        return name.to_string();
    }
    let some = &name[..name.len() - 4];
    format!("{}.exe", some.replace('.', " "))
}

/// File names and browser download links from the public release page.
pub fn expanded_assets(
    repo: &str,
    tag: &str,
    user_agent: &str,
    token: Option<&str>,
) -> Result<Vec<PublicAsset>, String> {
    let url = format!("https://github.com/{repo}/releases/expanded_assets/{tag}");
    let body = get_text(&url, user_agent, token)?;
    let mut assets: Vec<PublicAsset> = Vec::new();
    let mut rest = body.as_str();
    let needle = "releases/download/";
    while let Some(pos) = rest.find(needle) {
        let before = &rest[..pos];
        let Some(q) = before.rfind(['"', '\'']) else {
            rest = &rest[pos + needle.len()..];
            continue;
        };
        let quote_char = before.as_bytes()[q] as char;
        let tail = &rest[q + 1..];
        let Some(end) = tail.find(quote_char) else { break };
        let href = decode_entities(&tail[..end]);
        rest = &tail[end..];
        let Some(after) = href.split("/releases/download/").nth(1) else {
            continue;
        };
        let Some((href_tag, file)) = after.split_once('/') else {
            continue;
        };
        if href_tag != tag || file.is_empty() {
            continue;
        }
        let file = file.split(['?', '#']).next().unwrap_or(file).replace("%20", " ");
        let name = asset_file_name(&file);
        if assets.iter().any(|a| a.name.eq_ignore_ascii_case(&name)) {
            continue;
        }
        let full = href.trim_start_matches('/');
        let url = if full.starts_with("http://") || full.starts_with("https://") {
            full.to_string()
        } else {
            format!("https://github.com/{full}")
        };
        // GitHub prints the file's sha256 in the same asset row.
        let digest = {
            let row_end = rest.find("</li>").unwrap_or_else(|| rest.len().min(6000));
            let row = &rest[..row_end];
            row.find("sha256:").and_then(|at| {
                let hex = row.get(at + 7..at + 7 + 64)?;
                if hex.chars().all(|c| c.is_ascii_hexdigit()) {
                    Some(hex.to_ascii_lowercase())
                } else {
                    None
                }
            })
        };
        assets.push(PublicAsset { name, url, digest });
    }
    Ok(assets)
}

/// Full release details through github.com only: Atom feed for the rendered
/// description and expanded assets for the file list. A network or HTTP error
/// is returned to the caller instead of looking like a release without files.
pub fn release_for_tag(
    repo: &str,
    tag: &str,
    user_agent: &str,
    token: Option<&str>,
) -> Result<PublicRelease, String> {
    let feed = feed_releases(repo, user_agent, token)?;
    let entry = feed.into_iter().find(|r| r.tag.eq_ignore_ascii_case(tag));
    let assets = expanded_assets(repo, tag, user_agent, token)?;
    Ok(PublicRelease {
        tag: tag.to_string(),
        name: entry.as_ref().map(|e| e.name.clone()).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| tag.to_string()),
        published: entry.as_ref().map(|e| e.published.clone()).unwrap_or_default(),
        body: entry.map(|e| e.body).unwrap_or_default(),
        prerelease: tag.trim_start_matches(['v', 'V']).contains('-'),
        draft: false,
        assets,
    })
}

/// Tags that belong to the selected channel. A stable check asks
/// `/releases/latest` once. A beta or dev check reads the Atom feed so a
/// pre-release is found too.
pub fn tags_for_channel(
    repo: &str,
    include_prerelease: bool,
    user_agent: &str,
    token: Option<&str>,
) -> Result<Vec<String>, String> {
    if include_prerelease {
        return feed_releases(repo, user_agent, token).map(|list| list.into_iter().map(|r| r.tag).collect());
    }
    let tag = latest_tag(repo, user_agent, token)?;
    if !tag.trim_start_matches(['v', 'V']).contains('-') {
        return Ok(vec![tag]);
    }
    // `/latest` hides pre-releases. If its pre-release box was missed anyway,
    // pick the newest normal tag from the public feed.
    let list = feed_releases(repo, user_agent, token)?;
    let normal: Vec<String> = list
        .into_iter()
        .filter(|r| !r.tag.trim_start_matches(['v', 'V']).contains('-'))
        .map(|r| r.tag)
        .collect();
    if normal.is_empty() {
        Err("GitHub has no normal release with a version tag for that repository. Publish a normal release."
            .to_string())
    } else {
        Ok(normal)
    }
}

/// The newest commit that changed one file, from the public commit Atom feed.
/// `Ok(None)` means the repository has no such file. No API quota is used.
pub fn latest_commit_for_path(
    repo: &str,
    path: &str,
    user_agent: &str,
    token: Option<&str>,
) -> Result<Option<(String, String)>, String> {
    let url = format!("https://github.com/{repo}/commits/HEAD/{path}.atom");
    let resp = match request(&url, user_agent, token, "application/atom+xml").call() {
        Ok(resp) => resp,
        Err(ureq::Error::Status(404, _)) => return Ok(None),
        Err(ureq::Error::Status(c, _)) => return Err(format!("GitHub returned HTTP {c}.")),
        Err(ureq::Error::Transport(t)) => return Err(format!("Network error: {t}")),
    };
    let body = resp
        .into_string()
        .map_err(|e| format!("cannot read the GitHub answer: {e}"))?;
    let Some(block) = body.split("<entry>").nth(1) else {
        return Ok(None);
    };
    let block = block.split("</entry>").next().unwrap_or(block);
    let id = decode_entities(&field_after(block, "<id>", "</id>"));
    let sha = id.rsplit('/').next().unwrap_or("").trim().to_string();
    if sha.len() < 7 || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("GitHub sent a commit entry without a sha.".to_string());
    }
    let date = decode_entities(&field_after(block, "<updated>", "</updated>"));
    Ok(Some((sha, date)))
}

/// Read a repository file through raw.githubusercontent.com at `rev` (the
/// default branch's current commit when `rev` is None). `Ok(None)` means the
/// file is not there. No API quota is used.
pub fn raw_file_text(
    repo: &str,
    path: &str,
    rev: Option<&str>,
    max_bytes: Option<u64>,
    user_agent: &str,
    token: Option<&str>,
) -> Result<Option<String>, String> {
    let rev = rev.unwrap_or("HEAD");
    let url = format!("https://raw.githubusercontent.com/{repo}/{rev}/{path}");
    let bytes = match get_bytes(&url, user_agent, token) {
        Ok(bytes) => bytes,
        Err(e) if e.contains("(404)") => return Ok(None),
        Err(e) => return Err(e),
    };
    if let Some(limit) = max_bytes {
        if bytes.len() as u64 > limit {
            return Err(format!(
                "the file is larger than {} MB",
                limit / (1024 * 1024)
            ));
        }
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|e| format!("the file is not plain text: {e}"))
}

/// True when two asset names name the same file, even when one came from a
/// download page that uses dots in place of spaces.
pub fn same_asset(a: &str, b: &str) -> bool {
    let clean = |s: &str| -> String {
        s.chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_lowercase())
            .collect()
    };
    clean(a) == clean(b)
}

/// Read a direct file link (not the API). Kept here so helper programs do not
/// need the API client just to fetch a public file.
pub fn get_bytes(url: &str, user_agent: &str, token: Option<&str>) -> Result<Vec<u8>, String> {
    let resp = request(url, user_agent, token, "application/octet-stream")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(404, _) => "GitHub could not find that file (404).".to_string(),
            ureq::Error::Status(c, _) => format!("GitHub returned HTTP {c}."),
            ureq::Error::Transport(t) => format!("Network error: {t}"),
        })?;
    let mut bytes = Vec::new();
    resp.into_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| format!("transfer interrupted: {e}"))?;
    Ok(bytes)
}
