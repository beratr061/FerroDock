mod app_token;
#[cfg(test)]
mod fake_host;
mod http;
mod operations;
mod reports;
#[cfg(test)]
mod tests;

use zeroize::Zeroizing;

pub use self::http::GitHosts;
pub use self::operations::{CreatedGithubApp, Repository, RepositoryLogin};
pub use self::reports::{CommitState, CommitStatus, PullRequestComment};

const GITHUB: &str = "https://github.com";
const GITHUB_API: &str = "https://api.github.com";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostKind {
    Github,
    Gitlab,
    Gitea,
}

impl HostKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Github => "github",
            Self::Gitlab => "gitlab",
            Self::Gitea => "gitea",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "github" => Some(Self::Github),
            "gitlab" => Some(Self::Gitlab),
            "gitea" => Some(Self::Gitea),
            _ => None,
        }
    }
}

pub enum HostAuth {
    App {
        app_id: i64,
        private_key: Zeroizing<String>,
    },
    Token(Zeroizing<String>),
}

impl std::fmt::Debug for HostAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HostAuth")
    }
}

pub struct HostAccount {
    pub kind: HostKind,
    pub base_url: String,
    pub auth: HostAuth,
}

impl std::fmt::Debug for HostAccount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HostAccount")
            .field("kind", &self.kind)
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

fn api_root(kind: HostKind, base_url: &str) -> String {
    match kind {
        HostKind::Github if base_url == GITHUB => GITHUB_API.to_owned(),
        HostKind::Github => format!("{base_url}/api/v3"),
        HostKind::Gitlab => format!("{base_url}/api/v4"),
        HostKind::Gitea => format!("{base_url}/api/v1"),
    }
}

fn encoded(value: &str) -> String {
    value
        .bytes()
        .fold(String::with_capacity(value.len()), |mut text, byte| {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
                text.push(char::from(byte));
            } else {
                let _ = std::fmt::Write::write_fmt(&mut text, format_args!("%{byte:02X}"));
            }
            text
        })
}

impl HostAccount {
    fn url(&self, path: &str) -> String {
        format!("{}{path}", api_root(self.kind, &self.base_url))
    }

    fn repository_url(&self, repository: &str, rest: &str) -> String {
        let root = match self.kind {
            HostKind::Gitlab => format!("/projects/{}", encoded(repository)),
            HostKind::Github | HostKind::Gitea => format!("/repos/{repository}"),
        };
        self.url(&format!("{root}{rest}"))
    }

    pub fn clone_url(&self, repository: &str) -> String {
        format!("{}/{repository}.git", self.base_url)
    }
}
