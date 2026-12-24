//! Claims: who is working on which id, for 45 minutes, so two agents never
//! take the same entry. Stored at .azoth/state/client-map-claims.json, which
//! .gitignore's '.azoth/' rule already keeps out of git.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::args::Args;
use crate::commands::Outcome;
use crate::error::{Error, Result, read};
use crate::json;
use crate::map::store::{Lock, atomic_write};
use crate::paths;

/// How long a claim lasts before another run may take the same id.
pub(crate) const CLAIM_SECONDS: u64 = 45 * 60;

/// One agent's hold on one id, until it expires.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Claim {
    pub(crate) id: String,
    pub(crate) agent: String,
    pub(crate) expires_unix: u64,
}

fn claims_path(repo: &Path) -> PathBuf {
    repo.join(".azoth/state/client-map-claims.json")
}

/// Seconds since the epoch, now plus the claim's lifetime.
pub(crate) fn expires_at() -> u64 {
    now_unix() + CLAIM_SECONDS
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Every claim on file, expired ones included. Callers almost always want
/// `active` instead.
pub(crate) fn load(repo: &Path) -> Result<Vec<Claim>> {
    let path = claims_path(repo);
    if !path.is_file() {
        return Ok(Vec::new());
    }
    serde_json::from_slice(&read(&path)?)
        .map_err(|e| Error::new(format!("{}: {e}", path.display())))
}

/// Replace the claims file. The caller holds the `.azoth/state` lock.
pub(crate) fn save(repo: &Path, claims: &[Claim]) -> Result<()> {
    atomic_write(&claims_path(repo), &json::render(&claims, 2)?)
}

/// `claims`, with every expired one dropped.
pub(crate) fn active(claims: Vec<Claim>) -> Vec<Claim> {
    let now = now_unix();
    claims
        .into_iter()
        .filter(|c| c.expires_unix > now)
        .collect()
}

/// The agent holding `id`, among still-active claims.
pub(crate) fn holder<'a>(claims: &'a [Claim], id: &str) -> Option<&'a str> {
    claims.iter().find(|c| c.id == id).map(|c| c.agent.as_str())
}

/// `map release --agent NAME`: drop every claim that agent holds.
pub(crate) fn release(args: &Args) -> Result<Outcome> {
    let agent = args
        .value("--agent")
        .ok_or_else(|| Error::new("--agent is needed"))?;
    let repo = paths::repository()?;
    let _lock = Lock::acquire(&repo.join(".azoth/state"))?;
    let claims = active(load(&repo)?);
    let (kept, dropped): (Vec<Claim>, Vec<Claim>) =
        claims.into_iter().partition(|c| c.agent != agent);
    save(&repo, &kept)?;
    println!("released {} claim(s) held by {agent}", dropped.len());
    Ok(Outcome::Passed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_drops_expired_claims_and_holder_finds_the_rest() {
        let now = now_unix();
        let claims = vec![
            Claim {
                id: "wire:1".into(),
                agent: "a".into(),
                expires_unix: now + 60,
            },
            Claim {
                id: "wire:2".into(),
                agent: "b".into(),
                expires_unix: now.saturating_sub(1),
            },
        ];
        let live = active(claims);
        assert_eq!(live.len(), 1);
        assert_eq!(holder(&live, "wire:1"), Some("a"));
        assert_eq!(holder(&live, "wire:2"), None);
        assert_eq!(holder(&live, "wire:3"), None);
    }

    #[test]
    fn expires_at_is_in_the_future_by_the_claim_lifetime() {
        assert!(expires_at() >= now_unix() + CLAIM_SECONDS - 1);
    }
}
