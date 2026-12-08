//! `GET /api/generate` (SPEC §6.5, §7.3): a random band name that is already checked, with
//! each try streamed as Server-Sent Events like `/api/compare` (ADR-11, ADR-19).
//!
//! - Up to [`MAX_TRIES`] tries, one at a time. Each draws a seed ([`AppState::seeds`]), makes
//!   a name with [`ubn_core::generate_name`] and runs the same [`check::run`] as
//!   `/api/check`, then sends an `attempt` event shaped like compare's `result` event.
//! - The first try that is green with a confidence other than `none` ends the tries: a name no
//!   source could answer is not offered. Then a `done` event with that name, or `null` when no
//!   try was green.
//! - Each try counts against the per-IP limit exactly like a check of that name (SPEC §8.2). A
//!   refused try is an `attempt` with the error `rate_limited` and ends the stream: the next
//!   try would be refused too.
//! - A try whose check fails (its task panics) is an `attempt` with the error `internal`, and
//!   the next try follows: the failure belongs to that name, not to the generator.
//! - If the client disconnects, the running check finishes in the background and fills the
//!   cache; no further try starts.

use std::net::IpAddr;

use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use futures_util::stream;
use serde::Serialize;
use ubn_core::{Confidence, VerdictLevel, generate_name};

use crate::AppState;
use crate::check::{self, Peer};
use crate::compare::{NameOutcome, NameResult};
use crate::rate_limit::client_key;

/// The most names one generate request tries (SPEC §6.5).
pub const MAX_TRIES: usize = 3;

/// Data of the `done` event, the last one.
#[derive(Debug, Serialize)]
pub struct Done {
    /// The green name as generated, or `None` (`null`) when no try was green.
    pub name: Option<String>,
}

/// Where the stream is: the next try to make, or the `done` event still to send.
enum Step {
    Try(usize),
    Done(Option<String>),
    End,
}

/// `GET /api/generate`: an SSE stream of `attempt` events, one per try, then `done`.
pub(crate) async fn generate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Peer(peer): Peer,
) -> Response {
    let client = client_key(&headers, peer, state.trust_fly_client_ip);
    let events = stream::unfold(Step::Try(0), move |step| {
        let state = state.clone();
        async move {
            match step {
                Step::Try(index) => {
                    let (attempt, next) = attempt(&state, client, index).await;
                    Some((Event::default().event("attempt").json_data(attempt), next))
                }
                Step::Done(name) => Some((
                    Event::default().event("done").json_data(Done { name }),
                    Step::End,
                )),
                Step::End => None,
            }
        }
    });
    // Comments every 15 seconds keep proxies from closing the stream while slow tries run.
    Sse::new(events)
        .keep_alive(KeepAlive::default())
        .into_response()
}

/// Try number `index`: a new name and its check, and what comes after it.
async fn attempt(state: &AppState, client: IpAddr, index: usize) -> (NameResult, Step) {
    let name = generate_name(state.seed());
    let query = name.as_str().to_owned();
    let key = name.normalized().key().to_owned();
    // A task of its own, as in compare: a panic stays with this try, and the check finishes
    // even if the client goes away.
    let task = tokio::spawn({
        let state = state.clone();
        async move { check::run(&state, &name, client).await }
    });
    let last = index + 1 == MAX_TRIES;
    let (outcome, next) = match task.await {
        Ok(Ok(result)) => {
            let green = result.verdict.level == VerdictLevel::Green
                && result.verdict.confidence != Confidence::None;
            let next = if green {
                Step::Done(Some(query.clone()))
            } else if last {
                Step::Done(None)
            } else {
                Step::Try(index + 1)
            };
            (
                NameOutcome::Checked {
                    result: Box::new(result),
                },
                next,
            )
        }
        Ok(Err(limited)) => (limited.into(), Step::Done(None)),
        Err(error) => {
            tracing::error!(key, %error, "a generate check failed");
            let next = if last {
                Step::Done(None)
            } else {
                Step::Try(index + 1)
            };
            (NameOutcome::internal(), next)
        }
    };
    (
        NameResult {
            index,
            query,
            key,
            outcome,
        },
        next,
    )
}
