//! `GET /api/generate` (SPEC §6.5, §7.3): a random band name that is already checked, with
//! each try streamed as Server-Sent Events like `/api/compare` (ADR-11, ADR-19).
//!
//! - The optional `mood` and `word` parameters are parsed with core ([`Mood`],
//!   [`IncludedWord`]) before the stream starts: an unknown mood or an invalid word is a `400`
//!   with an `ApiError`. Every try uses the same ones (ADR-21, ADR-25).
//! - Up to [`MAX_TRIES`] tries, one at a time. Each draws a seed ([`AppState::seeds`]), makes
//!   a name with [`ubn_core::generate_with`] and runs the same [`check::run`] as
//!   `/api/check`, then sends an `attempt` event shaped like compare's `result` event, plus
//!   the name's `words`.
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

use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use futures_util::stream;
use serde::{Deserialize, Serialize};
use ubn_core::{
    Confidence, GenerateOptions, IncludedWord, Mood, NameWord, VerdictLevel, WordError,
    generate_with,
};

use crate::AppState;
use crate::check::{self, Peer, bad_request};
use crate::compare::{NameOutcome, NameResult};
use crate::rate_limit::client_key;

/// The most names one generate request tries (SPEC §6.5).
pub const MAX_TRIES: usize = 3;

/// The query string of `GET /api/generate`.
#[derive(Debug, Deserialize)]
pub(crate) struct GenerateParams {
    mood: Option<String>,
    word: Option<String>,
}

/// Data of an `attempt` event: the try's [`NameResult`] and the name's words.
#[derive(Debug, Serialize)]
struct Attempt {
    #[serde(flatten)]
    result: NameResult,
    words: Vec<WordJson>,
}

/// One word of a generated name, as core returns it ([`NameWord`]).
#[derive(Debug, Serialize)]
struct WordJson {
    text: String,
    keepable: bool,
    included: bool,
}

impl From<&NameWord> for WordJson {
    fn from(word: &NameWord) -> Self {
        Self {
            text: word.text.clone(),
            keepable: word.keepable,
            included: word.included,
        }
    }
}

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

/// `GET /api/generate?mood=<mood>&word=<word>`: an SSE stream of `attempt` events, one per
/// try, then `done`; or `400` with an `ApiError` before any stream when `mood` or `word` is
/// invalid. Both are optional.
pub(crate) async fn generate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Peer(peer): Peer,
    params: Result<Query<GenerateParams>, QueryRejection>,
) -> Response {
    let Query(params) = match params {
        Ok(params) => params,
        Err(rejection) => return bad_request("bad_query", rejection.body_text()),
    };
    let (mood, word) = match parse_options(&params) {
        Ok(options) => options,
        Err(response) => return response,
    };
    let client = client_key(&headers, peer, state.trust_fly_client_ip);
    let events = stream::unfold(Step::Try(0), move |step| {
        let state = state.clone();
        let word = word.clone();
        async move {
            match step {
                Step::Try(index) => {
                    let (attempt, next) = attempt(&state, client, index, mood, word).await;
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

/// The mood and the word of the query, validated by core; a `400` response if either is
/// invalid. A missing parameter means `any` and no word; a present but empty one is an error.
fn parse_options(params: &GenerateParams) -> Result<(Mood, Option<IncludedWord>), Response> {
    let mood = match &params.mood {
        Some(input) => input
            .parse()
            .map_err(|error| bad_request("unknown_mood", format!("{error}")))?,
        None => Mood::Any,
    };
    let word = match &params.word {
        Some(input) => Some(IncludedWord::parse(input).map_err(|error| {
            let code = match error {
                WordError::Empty => "empty_word",
                WordError::TooLong => "word_too_long",
                WordError::NotLetters => "word_not_letters",
            };
            bad_request(code, format!("{error}"))
        })?),
        None => None,
    };
    Ok((mood, word))
}

/// Try number `index`: a new name and its check, and what comes after it.
async fn attempt(
    state: &AppState,
    client: IpAddr,
    index: usize,
    mood: Mood,
    word: Option<IncludedWord>,
) -> (Attempt, Step) {
    let generated = generate_with(&GenerateOptions {
        seed: state.seed(),
        mood,
        word,
    });
    let words: Vec<WordJson> = generated.words().iter().map(WordJson::from).collect();
    let name = generated.into_name();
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
        Attempt {
            result: NameResult {
                index,
                query,
                key,
                outcome,
            },
            words,
        },
        next,
    )
}
