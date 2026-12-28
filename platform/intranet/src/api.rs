//! The machine-readable outline and the JSON endpoints an AI reads instead of scraping HTML.

use crate::{
    archive::Archive,
    equipment::Catalog,
    http::{Request, Response, Status},
    progress, search, stability,
};
use serde_json::json;

/// The endpoints served outside the HTML pages.
pub(crate) fn is_endpoint(path: &[&str]) -> bool {
    matches!(
        path,
        ["api", "progress.json" | "stability.json" | "search.json"] | ["llms.txt"]
    )
}

pub(crate) fn missing_query() -> Response {
    Response::json(
        Status::BadRequest,
        &json!({
            "error": "missing q parameter",
            "example": "/api/search.json?q=0x8a",
        }),
    )
}

/// Answers one endpoint from the archive. `None` for a path that is not one.
pub(crate) fn answer(
    archive: &Archive,
    catalog: &Catalog,
    path: &[&str],
    request: &Request,
) -> Option<Response> {
    Some(match path {
        ["api", "progress.json"] => Response::json(Status::Ok, &progress::data(archive)),
        ["api", "stability.json"] => Response::json(Status::Ok, &stability::data(archive)),
        ["api", "search.json"] => {
            Response::json(Status::Ok, &search::data(archive, catalog, request))
        }
        ["llms.txt"] => {
            Response::text_file("text/plain; charset=utf-8", Status::Ok, llms().to_owned())
        }
        _ => return None,
    })
}

pub(crate) fn failure_json(message: &str) -> Response {
    Response::json(Status::Failed, &json!({ "error": message }))
}

pub(crate) fn failure_text() -> Response {
    Response::text(Status::Failed, "Cannot read the repository.")
}

fn llms() -> &'static str {
    r#"# Everfall Intranet

> Read-only live view of the Everfall repository on this computer (127.0.0.1 only). HTML pages are for people; the JSON endpoints below return the same counted data for scripts and AI. Nothing is typed in: pages and endpoints are computed from the records under research/ and STATUS.md on every request.

## JSON endpoints

- GET /api/items.json?category=&slot=&type=&tier=&weight_class=&weight_min=&weight_max=&number=&hide_flagged=1&q=&sort=&page= - every piece of equipment a player can wear or wield, filtered and paged the same way as /items. q matches every word against the id and both names, and a word that is the item's number matches it too (for example q=light+chest or q=17893). number matches that exact item number. sort is name, tier or weight. Each item carries url (its page), icon_url (its icon, when it has one that exists), number (its wire id, when known) and number_certain.
- GET /api/progress.json - current totals, knowledge and server measures with percentages, the goal and next step from STATUS.md, saved history snapshots, every system and capability, dated findings and runs by month, and the client function inventory.
- GET /api/stability.json - run error rate over time (summary counts, cumulative points, raw counts by month, the last 10-run window, runs that did not confirm, findings whose title names a crash, open blockers, closed pending items and recent decisions), server health over time (server_summary and daily server_history from research/progress/server-history.jsonl: peak players and average/slowest tick), plus the counting method.
- GET /api/search.json?q=QUERY - the same search as /search, as JSON. Add &kind=cards|fields|findings|runs|pending|decisions|wires|components|functions|types|documents|commits|systems to show every answer of that kind. Every word must appear; numbers ignore zero padding; answers marked "related" are linked to direct answers. Limits: 10 direct and 5 other answers per kind unless kind is given.

## HTML pages

- [Items](/items): every piece of equipment a player can wear or wield, with the same filters as the JSON endpoint. [Items/<id>](/items/<id>) is one item.
- [Progress](/): next step and goal from STATUS.md, current measures, charts over time, systems and history.
- [Stability](/stability): server health over time (peak players, average and slowest tick), error rate over time, raw counts by month, runs that did not confirm, crashes, blockers, closed items, decisions.
- [Activity](/activity): computed milestones, per-day runs, findings, decisions and commits. Months: /activity/YYYY-MM.
- [Dictionary](/dictionary): cards, fields, wire ids, client components, functions, client types, and what is not named yet.
- [Records](/records): findings, runs, pending items, decisions and documents, newest first.
- [Search](/search): one search over everything.
- [Records to repair](/problems): files that break a rule, and references to something gone.

## Where the data lives

- Every record has a stable URL:
  - /findings/<file-name> (for example /findings/2026-12-24-rejoin-crash)
  - /runs/<file-name> (for example /runs/run-20261224-remote-pose-disk-lost)
  - /pending/<file-name>, /decisions/<number> (for example /decisions/0014)
  - /documents/<repository-path> (for example /documents/research/KNOWLEDGE.md)
  - /cards/<uid>, /wires/0x<hex>, /components/<name>, /functions/0x<hex> or /functions/FUN_<hex>, /types/<name>
  - /systems/<id>#<capability-id>, /commits/<hash>, /activity/YYYY-MM
- Collections: /systems (redirects to /#systems), /cards, /fields, /wires, /components, /functions, /types, /findings, /runs, /pending, /decisions, /documents, /commits. Add ?state=<state> to filter by state, for example /runs?state=failed or /pending?state=blocked.
- /items/icon/<name> serves one item's icon PNG, only for a name a loaded item actually carries.

## Search syntax

- 0x8a finds a wire id; 0x146e65660 or FUN_146e65660 finds a client function address; PlayerComponent finds a name or part of a name; equip item finds entries where every word appears.
- Search covers every allowlisted record, name, document and commit, plus a small "Items" group (up to 8, with a link to /items?q=… for the rest). JSON results carry kind, key, title, url, state, note, fit (exact, direct, related or mention) and snippet when there is one.

## Rules and limits

- Read only: only GET and HEAD are answered, and only for the host 127.0.0.1:8095 or localhost:8095. Against another host the same path is refused.
- Never shown, in pages, search or JSON: .env files, .azoth/, research/sessions/, research/atlas/observed-endpoints.json and anything git ignores, except the allowlisted .items files and icons, and kept note pictures listed in .azoth/history/<id>/pictures.jsonl (served at /history/<id>/<file>).
- A record that breaks the rules of research/KNOWLEDGE.md counts in nothing; /problems says which and why.
- Numbers match tools\blood.ps1 records report. Percentages cover the capabilities listed by research/progress/systems/ so far, never the whole game.
- Saved history snapshots start 2026-12-23; before that only record dates (findings, runs) exist. Pending items and cards carry no date.
- Stability counts one readable run on its date and result; history.pending is the unfinished count (open + blocked) as saved by records record. Server history is written to research/progress/server-history.jsonl by cargo run --release --bin server_history from the local world logs; the site itself only reads that repository file and never .azoth/.
"#
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_outline_names_every_endpoint_and_page() {
        let text = llms();
        for expected in [
            "/api/progress.json",
            "/api/stability.json",
            "/api/search.json",
            "/api/items.json",
            "/items",
            "/stability",
            "/problems",
            "127.0.0.1",
        ] {
            assert!(text.contains(expected), "{expected}");
        }
        assert!(!text.contains(".azoth/private"));
        assert!(is_endpoint(&["api", "progress.json"]));
        assert!(is_endpoint(&["llms.txt"]));
        assert!(!is_endpoint(&["api", "other.json"]));
    }
}
