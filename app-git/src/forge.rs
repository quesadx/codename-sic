//! GitHub follow-up links and the read-only `Forge` boundary.
//!
//! A follow-up is a task's `follow-up:` URL to a GitHub issue or pull request. The
//! forge answers whether it is open, closed or merged; the app never writes to GitHub.

use jiff::Timestamp;
use octocrab::Octocrab;
use octocrab::models::IssueState;

/// A GitHub issue or pull request URL.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FollowUp {
    pub owner: String,
    pub repo: String,
    pub number: u64,
    pub kind: FollowUpKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FollowUpKind {
    Issue,
    Pull,
}

impl FollowUp {
    /// Canonical web URL for the link.
    pub fn url(&self) -> String {
        format!(
            "https://github.com/{}/{}/{}/{}",
            self.owner,
            self.repo,
            self.kind.path(),
            self.number
        )
    }
}

impl FollowUpKind {
    fn path(self) -> &'static str {
        match self {
            Self::Issue => "issues",
            Self::Pull => "pull",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum FollowUpError {
    #[error("{0:?} is not a GitHub issue or pull request URL")]
    Unsupported(String),
}

/// Parse `https://github.com/{owner}/{repo}/(issues|pull)/{n}`.
///
/// A fragment, query string or trailing slash is ignored. Anything else, including
/// note, commit or branch targets, is unsupported.
pub fn parse_follow_up(raw: &str) -> Result<FollowUp, FollowUpError> {
    let raw = raw.trim();
    let rest = raw
        .strip_prefix("https://github.com/")
        .or_else(|| raw.strip_prefix("http://github.com/"))
        .or_else(|| raw.strip_prefix("https://www.github.com/"))
        .or_else(|| raw.strip_prefix("http://www.github.com/"))
        .ok_or_else(|| FollowUpError::Unsupported(raw.to_owned()))?;
    let rest = rest
        .split(['#', '?'])
        .next()
        .unwrap_or(rest)
        .trim_end_matches('/');
    let parts: Vec<&str> = rest.split('/').collect();
    let [owner, repo, kind, number] = parts.as_slice() else {
        return Err(FollowUpError::Unsupported(raw.to_owned()));
    };
    if owner.is_empty() || repo.is_empty() {
        return Err(FollowUpError::Unsupported(raw.to_owned()));
    }
    let kind = match *kind {
        "issues" => FollowUpKind::Issue,
        "pull" => FollowUpKind::Pull,
        _ => return Err(FollowUpError::Unsupported(raw.to_owned())),
    };
    let number = number
        .parse::<u64>()
        .ok()
        .filter(|number| *number > 0)
        .ok_or_else(|| FollowUpError::Unsupported(raw.to_owned()))?;
    Ok(FollowUp {
        owner: (*owner).to_owned(),
        repo: (*repo).to_owned(),
        number,
        kind,
    })
}

impl std::fmt::Display for FollowUpKind {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.path())
    }
}

/// Open, closed or merged state reported by a forge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkState {
    Open,
    Closed,
    Merged,
}

impl LinkState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Closed => "closed",
            Self::Merged => "merged",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FollowUpState {
    pub title: String,
    pub state: LinkState,
    /// Last update on GitHub, when the API reports one.
    pub updated: Option<Timestamp>,
}

/// Read-only forge access, so tests and future providers can replace GitHub.
pub trait Forge: Send + Sync {
    fn resolve(&self, follow_up: &FollowUp) -> Result<FollowUpState, ForgeError>;
}

#[derive(Debug, thiserror::Error)]
pub enum ForgeError {
    #[error("cannot create the GitHub client: {0}")]
    Client(String),
    #[error("cannot start the HTTP runtime: {0}")]
    Runtime(String),
    #[error("GitHub request failed: {0}")]
    Api(String),
    #[error("GitHub reported an unexpected state for {}", link.url())]
    UnexpectedState { link: FollowUp },
}

/// GitHub through octocrab. The token is optional; public repositories work without
/// one, at GitHub's anonymous rate limit.
pub struct GitHubForge {
    client: Octocrab,
    runtime: tokio::runtime::Runtime,
}

impl GitHubForge {
    pub fn new(token: Option<&str>) -> Result<Self, ForgeError> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| ForgeError::Runtime(error.to_string()))?;
        let mut builder = Octocrab::builder();
        if let Some(token) = token {
            builder = builder.personal_token(token.to_owned());
        }
        // octocrab's default client registers with the reactor while it is built.
        let client = {
            let _guard = runtime.enter();
            builder
                .build()
                .map_err(|error| ForgeError::Client(error.to_string()))?
        };
        Ok(Self { client, runtime })
    }

    /// Use `SIC_GITHUB_TOKEN` when present; M6 moves the token to the keyring.
    pub fn from_env() -> Result<Self, ForgeError> {
        Self::new(std::env::var("SIC_GITHUB_TOKEN").ok().as_deref())
    }
}

impl Forge for GitHubForge {
    fn resolve(&self, follow_up: &FollowUp) -> Result<FollowUpState, ForgeError> {
        match follow_up.kind {
            FollowUpKind::Issue => {
                let issue = self
                    .runtime
                    .block_on(
                        self.client
                            .issues(&follow_up.owner, &follow_up.repo)
                            .get(follow_up.number),
                    )
                    .map_err(|error| ForgeError::Api(error.to_string()))?;
                let state = match issue.state {
                    IssueState::Open => LinkState::Open,
                    IssueState::Closed => LinkState::Closed,
                    _ => {
                        return Err(ForgeError::UnexpectedState {
                            link: follow_up.clone(),
                        });
                    }
                };
                Ok(FollowUpState {
                    title: issue.title,
                    state,
                    updated: Some(
                        Timestamp::from_second(issue.updated_at.timestamp())
                            .unwrap_or(Timestamp::UNIX_EPOCH),
                    ),
                })
            }
            FollowUpKind::Pull => {
                let pull = self
                    .runtime
                    .block_on(
                        self.client
                            .pulls(&follow_up.owner, &follow_up.repo)
                            .get(follow_up.number),
                    )
                    .map_err(|error| ForgeError::Api(error.to_string()))?;
                let state = if pull.merged_at.is_some() {
                    LinkState::Merged
                } else {
                    match pull.state {
                        Some(IssueState::Open) => LinkState::Open,
                        Some(IssueState::Closed) => LinkState::Closed,
                        _ => {
                            return Err(ForgeError::UnexpectedState {
                                link: follow_up.clone(),
                            });
                        }
                    }
                };
                Ok(FollowUpState {
                    title: pull.title.unwrap_or_default(),
                    state,
                    updated: pull.updated_at.map(|time| {
                        Timestamp::from_second(time.timestamp()).unwrap_or(Timestamp::UNIX_EPOCH)
                    }),
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_issue_and_pull_urls() {
        assert_eq!(
            parse_follow_up("https://github.com/rust-lang/rust/issues/1").expect("issue"),
            FollowUp {
                owner: "rust-lang".to_owned(),
                repo: "rust".to_owned(),
                number: 1,
                kind: FollowUpKind::Issue,
            }
        );
        assert_eq!(
            parse_follow_up("http://www.github.com/owner/repo/pull/42/#discussion").expect("pull"),
            FollowUp {
                owner: "owner".to_owned(),
                repo: "repo".to_owned(),
                number: 42,
                kind: FollowUpKind::Pull,
            }
        );
        assert_eq!(
            parse_follow_up("https://github.com/o/r/issues/7?foo=bar")
                .expect("query")
                .number,
            7
        );
    }

    #[test]
    fn unsupported_targets_do_not_parse() {
        for raw in [
            "https://gitlab.com/owner/repo/issues/1",
            "https://github.com/owner/repo",
            "https://github.com/owner/repo/commit/abc",
            "https://github.com/owner/repo/issues/0",
            "https://github.com/owner/repo/issues/not-a-number",
            "#42",
            "owner/repo#42",
        ] {
            assert!(parse_follow_up(raw).is_err(), "{raw}");
        }
    }

    #[test]
    #[ignore = "network: hits the public GitHub API"]
    fn github_resolves_a_closed_issue_and_a_merged_pull() {
        let forge = GitHubForge::new(None).expect("anonymous GitHub client");
        let issue = parse_follow_up("https://github.com/rust-lang/rust/issues/1").expect("issue");
        let state = forge.resolve(&issue).expect("resolve issue");
        assert_eq!(state.state, LinkState::Closed);
        assert!(!state.title.is_empty());

        let pull = parse_follow_up("https://github.com/rust-lang/rust/pull/166414").expect("pull");
        let state = forge.resolve(&pull).expect("resolve pull");
        assert_eq!(state.state, LinkState::Merged);
        assert!(!state.title.is_empty());
    }

    #[test]
    fn canonical_url_round_trips() {
        let link = parse_follow_up("https://github.com/o/r/pull/9").expect("link");
        assert_eq!(link.url(), "https://github.com/o/r/pull/9");
    }
}
