//! `GET /api/compare?names=<n1>,<n2>,…` (SPEC §6.3, §7.2): up to [`MAX_NAMES`] names, each
//! checked like `GET /api/check`, with the results streamed as Server-Sent Events (ADR-11).
//!
//! - The whole request is validated before the stream starts: a missing or empty list, an
//!   invalid name, or more than [`MAX_NAMES`] different names is a `400` with an `ApiError`.
//!   Names are split at commas, blank entries are skipped, and names with the same normalized
//!   key are checked once, under the spelling that came first.
//! - Every name runs [`check::run`] in its own task, all at once. Each sends one `result` event
//!   when it finishes, so cached names come first; after the last one, a `done` event.
//! - The rate limit applies per name, exactly as for `/api/check`: an uncached name takes one
//!   slot, a cached one none. A name refused by the limit is a `result` event with the error
//!   `rate_limited`; the request itself is never refused with `429`, so cached names still show
//!   when the budget is spent.
//! - A name whose check fails (its task panics) is a `result` event with the error `internal`;
//!   the other names still stream.
//! - If the client disconnects, the checks already running finish in the background and fill
//!   the cache: their rate-limit slots are spent anyway, and a reload is then instant.

use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use futures_util::stream::{self, FuturesUnordered, StreamExt};
use serde::{Deserialize, Serialize};
use ubn_core::BandName;

use crate::AppState;
use crate::check::{self, CheckResult, Peer, RateLimited, bad_request, name_error_code};
use crate::rate_limit::client_key;

/// The most names one compare request takes, after removing duplicates (ADR-7).
pub const MAX_NAMES: usize = 5;

/// The query string of `GET /api/compare`.
#[derive(Debug, Deserialize)]
pub(crate) struct CompareParams {
    names: Option<String>,
}

/// Data of a `result` event (and of a generate `attempt` event): which name it answers, and its result or why there is none.
#[derive(Debug, Serialize)]
pub struct NameResult {
    /// The name's position in the request, counting from 0, after blank entries and
    /// duplicates are removed.
    pub index: usize,
    /// The name as the user typed it, trimmed (its first spelling if it was given twice).
    pub query: String,
    /// Its normalized key (SPEC §4.1).
    pub key: String,
    #[serde(flatten)]
    pub outcome: NameOutcome,
}

/// A name's [`CheckResult`], or an error in the shape of an API error.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum NameOutcome {
    /// The check finished: `{ "result": CheckResult }`.
    Checked { result: Box<CheckResult> },
    /// The check didn't: `{ "error": "<code>", "message": "<English>" }`, plus `retry_after`
    /// (whole seconds) for `rate_limited`.
    Failed {
        error: &'static str,
        message: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        retry_after: Option<u64>,
    },
}

impl NameOutcome {
    /// The error `internal`: the check failed unexpectedly.
    pub fn internal() -> Self {
        NameOutcome::Failed {
            error: "internal",
            message: "this name could not be checked".to_owned(),
            retry_after: None,
        }
    }
}

impl From<RateLimited> for NameOutcome {
    fn from(limited: RateLimited) -> Self {
        NameOutcome::Failed {
            error: "rate_limited",
            message: limited.message(),
            retry_after: Some(limited.retry_after_secs()),
        }
    }
}

/// Data of the `done` event, the last one.
#[derive(Debug, Serialize)]
pub struct Done {
    /// How many `result` events were sent: one per name.
    pub count: usize,
}

/// `GET /api/compare?names=<n1>,<n2>,…`: an SSE stream of `result` events, then `done`; or
/// `400` with an `ApiError` before any stream when the request is invalid.
pub(crate) async fn compare(
    State(state): State<AppState>,
    headers: HeaderMap,
    Peer(peer): Peer,
    params: Result<Query<CompareParams>, QueryRejection>,
) -> Response {
    let input = match params {
        Ok(Query(CompareParams { names: Some(names) })) => names,
        Ok(Query(CompareParams { names: None })) => {
            return bad_request("missing_names", "the names parameter is missing".to_owned());
        }
        Err(rejection) => return bad_request("bad_query", rejection.body_text()),
    };
    let names = match parse_names(&input) {
        Ok(names) => names,
        Err(response) => return response,
    };
    let client = client_key(&headers, peer, state.trust_fly_client_ip);
    let count = names.len();

    let checks: FuturesUnordered<_> = names
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            let query = name.as_str().to_owned();
            let key = name.normalized().key().to_owned();
            // A task of its own: a panic stays with this name, and the check finishes even if
            // the client goes away (dropping the handle detaches it).
            let task = tokio::spawn({
                let state = state.clone();
                async move { check::run(&state, &name, client).await }
            });
            async move {
                let outcome = match task.await {
                    Ok(Ok(result)) => NameOutcome::Checked {
                        result: Box::new(result),
                    },
                    Ok(Err(limited)) => limited.into(),
                    Err(error) => {
                        tracing::error!(key, %error, "a compare check failed");
                        NameOutcome::internal()
                    }
                };
                NameResult {
                    index,
                    query,
                    key,
                    outcome,
                }
            }
        })
        .collect();

    let events = checks
        .map(|result| Event::default().event("result").json_data(result))
        .chain(stream::once(async move {
            Event::default().event("done").json_data(Done { count })
        }));
    // Comments every 15 seconds keep proxies from closing the stream while slow names run.
    Sse::new(events)
        .keep_alive(KeepAlive::default())
        .into_response()
}

/// The names of `input`, split at commas, blank entries skipped, one per normalized key. A
/// `400` response if there is none, more than [`MAX_NAMES`], or an invalid one.
fn parse_names(input: &str) -> Result<Vec<BandName>, Response> {
    let mut names: Vec<BandName> = Vec::new();
    for entry in input.split(',').filter(|entry| !entry.trim().is_empty()) {
        let name = BandName::parse(entry).map_err(|error| {
            bad_request(
                name_error_code(error),
                format!("{}: {error}", quote(entry.trim())),
            )
        })?;
        if names
            .iter()
            .any(|known| known.normalized().key() == name.normalized().key())
        {
            continue;
        }
        if names.len() == MAX_NAMES {
            return Err(bad_request(
                "too_many_names",
                format!("compare takes at most {MAX_NAMES} different names"),
            ));
        }
        names.push(name);
    }
    if names.is_empty() {
        return Err(bad_request(
            "empty_names",
            "the names parameter has no names".to_owned(),
        ));
    }
    Ok(names)
}

/// `entry` in quotes for an error message, cut to 30 characters.
fn quote(entry: &str) -> String {
    const MAX: usize = 30;
    if entry.chars().count() <= MAX {
        format!("\"{entry}\"")
    } else {
        let start: String = entry.chars().take(MAX).collect();
        format!("\"{start}…\"")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(input: &str) -> Vec<String> {
        parse_names(input)
            .unwrap()
            .iter()
            .map(|name| name.as_str().to_owned())
            .collect()
    }

    #[test]
    fn names_are_split_trimmed_and_deduplicated_by_key() {
        assert_eq!(
            keys(" Blackbird ,, the BLACKBIRD!, Weezer,blackbird"),
            ["Blackbird", "Weezer"]
        );
    }

    #[test]
    fn five_names_fit_six_do_not() {
        assert_eq!(keys("a,b,c,d,e").len(), 5);
        assert!(parse_names("a,b,c,d,e,f").is_err());
        // Duplicates don't count.
        assert_eq!(keys("a,b,c,d,e,A,the e").len(), 5);
    }

    #[test]
    fn long_entries_are_cut_in_messages() {
        assert_eq!(quote("Blackbird"), "\"Blackbird\"");
        assert_eq!(quote(&"a".repeat(40)), format!("\"{}…\"", "a".repeat(30)));
    }
}
