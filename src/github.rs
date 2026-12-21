//! Shared GitHub API client.
//!
//! Every remaining GitHub REST call goes through one shared `octocrab`
//! instance. Authentication comes from `GITHUB_TOKEN` when set, otherwise the
//! token saved in the app settings, otherwise unauthenticated. `octocrab` owns
//! retries and rate-limit waits, so there is no manual 429 sleep code here.
#![allow(dead_code)]

use std::sync::{Arc, Mutex, OnceLock};

use octocrab::service::middleware::retry::{NoOpRateLimitMetrics, RetryConfig};
use octocrab::Octocrab;

/// One Tokio runtime for every octocrab client and call. `octocrab` builds a
/// `reqwest`/`tower` stack that needs a Tokio reactor while it is built, not
/// only while a future runs. A shared runtime also lets cached clients reuse
/// their connection pools safely from any app thread.
static GITHUB_RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

fn github_runtime() -> Result<&'static tokio::runtime::Runtime, String> {
    if let Some(rt) = GITHUB_RUNTIME.get() {
        return Ok(rt);
    }
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("titanium-github")
        .enable_all()
        .build()
        .map_err(|e| format!("cannot start the GitHub client: {e}"))?;
    let _ = GITHUB_RUNTIME.set(rt);
    GITHUB_RUNTIME
        .get()
        .ok_or_else(|| "cannot start the GitHub client".to_string())
}

#[derive(Clone, Debug)]
pub struct Asset {
    pub id: u64,
    pub name: String,
    pub url: String,
    pub browser_download_url: String,
    pub digest: Option<String>,
    pub size: u64,
}

#[derive(Clone, Debug)]
pub struct Release {
    pub tag: String,
    pub name: String,
    pub body: String,
    pub published: String,
    pub prerelease: bool,
    pub draft: bool,
    pub assets: Vec<Asset>,
}

#[derive(Clone, Debug)]
pub struct Commit {
    pub sha: String,
    pub date: String,
}

#[derive(Clone, Debug)]
pub struct Contents {
    pub size: u64,
    pub content: Option<String>,
    pub download_url: Option<String>,
}

#[derive(Clone)]
pub struct GitHubClient {
    crab: Octocrab,
}

impl GitHubClient {
    /// Shared client using `GITHUB_TOKEN` from the environment. Without the
    /// variable the client is unauthenticated.
    pub fn shared() -> Self {
        Self::for_token(None)
    }

    /// Cached client for the effective token. The token in the environment
    /// wins; otherwise `token` (the saved setting) is used; otherwise none.
    pub fn for_token(token: Option<String>) -> Self {
        let env_token = std::env::var("GITHUB_TOKEN")
            .ok()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty());
        let effective = env_token.or_else(|| token.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()));
        static CLIENTS: OnceLock<Mutex<Vec<(Option<String>, GitHubClient)>>> = OnceLock::new();
        let cache = CLIENTS.get_or_init(|| Mutex::new(Vec::new()));
        if let Ok(guard) = cache.lock() {
            if let Some((_, client)) = guard.iter().find(|(key, _)| key == &effective) {
                return client.clone();
            }
        }
        // Octocrab builds a reqwest/tower stack that needs the Tokio reactor
        // even before the first request. Enter the shared runtime first.
        let runtime = github_runtime().expect("GitHub runtime starts");
        let _guard = runtime.enter();
        let mut builder = Octocrab::builder();
        if let Some(token) = &effective {
            builder = builder.personal_token(token.clone());
        }
        let crab = builder
            .add_retry_config(RetryConfig::HandleRateLimits {
                metrics: Arc::new(NoOpRateLimitMetrics),
                max_retries: 5,
                min_wait_seconds: 1,
                retry_on_forbidden: true,
            })
            .build()
            .expect("octocrab client with the default client builds");
        let client = Self { crab };
        if let Ok(mut guard) = cache.lock() {
            guard.push((effective, client.clone()));
        }
        client
    }

    fn block<F, T>(&self, future: F) -> Result<T, String>
    where
        F: std::future::Future<Output = octocrab::Result<T>>,
    {
        let runtime = github_runtime()?;
        runtime.block_on(future).map_err(format_error)
    }

    /// GET /repos/{owner}/{repo}/releases/latest
    pub fn latest_release(&self, repo: &str) -> Result<Release, String> {
        let (owner, name) = repo_parts(repo)?;
        let crab = self.crab.clone();
        self.block(async move { crab.repos(owner, name).releases().get_latest().await })
            .map(convert_release)
    }

    /// GET /repos/{owner}/{repo}/releases
    pub fn releases(&self, repo: &str, per_page: u8) -> Result<Vec<Release>, String> {
        let (owner, name) = repo_parts(repo)?;
        let crab = self.crab.clone();
        self.block(async move {
            crab.repos(owner, name)
                .releases()
                .list()
                .per_page(per_page)
                .send()
                .await
        })
        .map(|page| page.items.into_iter().map(convert_release).collect())
    }

    /// GET /repos/{owner}/{repo}/releases/tags/{tag}
    pub fn release_by_tag(&self, repo: &str, tag: &str) -> Result<Release, String> {
        let (owner, name) = repo_parts(repo)?;
        let crab = self.crab.clone();
        let tag = tag.to_string();
        let result = self.block(async move {
            crab.repos(owner, name).releases().get_by_tag(&tag).await
        });
        result.map(convert_release)
    }

    /// GET /repos/{owner}/{repo}/releases/assets/{id}
    pub fn release_asset(&self, repo: &str, id: u64) -> Result<Asset, String> {
        let (owner, name) = repo_parts(repo)?;
        let crab = self.crab.clone();
        self.block(async move {
            crab.repos(owner, name).release_assets().get(id).await
        })
        .map(convert_asset)
    }

    /// POST /repos/{owner}/{repo}/issues
    pub fn create_issue(&self, repo: &str, title: &str, body: &str) -> Result<(), String> {
        let (owner, name) = repo_parts(repo)?;
        let crab = self.crab.clone();
        let title = title.to_string();
        let body = body.to_string();
        self.block(async move {
            crab.issues(owner, name)
                .create(title)
                .body(body)
                .send()
                .await
        })
        .map(|_| ())
    }

    /// GET /repos/{owner}/{repo}/commits?path={path}&per_page=1
    pub fn commits_for_path(&self, repo: &str, path: &str) -> Result<Vec<Commit>, String> {
        let (owner, name) = repo_parts(repo)?;
        let crab = self.crab.clone();
        let path = path.to_string();
        self.block(async move {
            crab.repos(owner, name)
                .list_commits()
                .path(path)
                .per_page(1u8)
                .send()
                .await
        })
        .map(|page| {
            page.items
                .into_iter()
                .map(|item| Commit {
                    sha: item.sha,
                    date: item
                        .commit
                        .committer
                        .and_then(|c| c.date)
                        .map(|d| d.to_string())
                        .unwrap_or_default(),
                })
                .collect()
        })
    }

    /// GET /repos/{owner}/{repo}/contents/{path}. `Ok(None)` means the file is
    /// not in the repository.
    pub fn contents(&self, repo: &str, path: &str) -> Result<Option<Contents>, String> {
        let (owner, name) = repo_parts(repo)?;
        let crab = self.crab.clone();
        let path = path.to_string();
        let result = self.block(async move {
            crab.repos(owner, name)
                .get_content()
                .path(path)
                .send()
                .await
        });
        match result {
            Ok(mut items) => {
                let Some(file) = items.take_items().into_iter().next() else {
                    return Ok(None);
                };
                Ok(Some(Contents {
                    size: file.size.max(0) as u64,
                    content: file.content.filter(|c| !c.trim().is_empty()),
                    download_url: file.download_url,
                }))
            }
            Err(e) if e.contains(" (404)") => Ok(None),
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_runs_client_without_a_caller_runtime() {
        // No Tokio runtime is active on this test thread. Building the client
        // and running a future must both work through the shared runtime.
        let client = GitHubClient::for_token(None);
        let value = client
            .block(async { Ok::<u8, octocrab::Error>(7) })
            .expect("future runs on the shared runtime");
        assert_eq!(value, 7);
    }
}

fn repo_parts(repo: &str) -> Result<(String, String), String> {
    let mut parts = repo.trim().split('/');
    let owner = parts.next().unwrap_or("");
    let name = parts.next().unwrap_or("");
    if owner.is_empty() || name.is_empty() || parts.next().is_some() {
        return Err(format!("Set the GitHub repository as owner/repo, not {repo}."));
    }
    Ok((owner.to_string(), name.to_string()))
}

fn convert_asset(asset: octocrab::models::repos::Asset) -> Asset {
    Asset {
        id: asset.id.0,
        name: asset.name,
        url: asset.url.to_string(),
        browser_download_url: asset.browser_download_url.to_string(),
        digest: asset
            .digest
            .map(|d| d.trim_start_matches("sha256:").to_ascii_lowercase()),
        size: asset.size.max(0) as u64,
    }
}

fn convert_release(release: octocrab::models::repos::Release) -> Release {
    let tag = release.tag_name;
    let name = release
        .name
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| tag.clone());
    let prerelease = release.prerelease || tag.trim_start_matches(['v', 'V']).contains('-');
    Release {
        tag,
        name,
        body: release.body.unwrap_or_default().trim().to_string(),
        published: release
            .published_at
            .map(|t| t.to_string())
            .unwrap_or_default(),
        prerelease,
        draft: release.draft,
        assets: release.assets.into_iter().map(convert_asset).collect(),
    }
}

fn format_error(error: octocrab::Error) -> String {
    if let octocrab::Error::GitHub { source, .. } = &error {
        let code = source.status_code.as_u16();
        return match code {
            401 => "GitHub rejected the request (401). Check the GitHub token.".to_string(),
            403 => {
                if source.message.to_ascii_lowercase().contains("rate limit") {
                    "GitHub rate limit reached. The update checker will wait before asking again."
                        .to_string()
                } else {
                    "GitHub returned 403: the repository is private, or the token has no access."
                        .to_string()
                }
            }
            404 => "GitHub has no release for that repository (404). Publish one.".to_string(),
            c if c >= 500 => format!("The update server is having trouble right now (HTTP {c})."),
            c => format!("GitHub returned HTTP {c}."),
        };
    }
    let text = error.to_string();
    let low = text.to_ascii_lowercase();
    if low.contains("dns") || low.contains("resolve") || low.contains("lookup") {
        "No internet connection right now.".to_string()
    } else if low.contains("timed out") || low.contains("timeout") {
        "Can't connect to the update server right now (it timed out).".to_string()
    } else {
        format!("Can't connect to the GitHub server right now ({text}).")
    }
}
