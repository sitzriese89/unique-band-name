//! `GET /api/generate` (SPEC §6.5, §7.3): a random band name that is already checked, with
//! each try streamed as Server-Sent Events like `/api/compare` (ADR-11, ADR-19).
//!
//! - The optional `word` parameter is parsed with core ([`IncludedWord`]) before the stream
//!   starts: an invalid word is a `400` with an `ApiError`. Every try uses the same one
//!   (ADR-21, ADR-25). Other parameters are ignored, so an old `mood` in a shared link does
//!   nothing (ADR-27).
//! - The optional `level` (`one`, `short`, `phrase`, `sentence`) is parsed by core ([`Level`]):
//!   an empty or unknown one is a `400`, and so is one that conflicts with the chosen pattern or
//!   that no name can hold the word of (`level_does_not_fit`, ADR-44). `GET /api/levels` lists
//!   the levels.
//! - The optional `pattern` parameter is parsed the same way ([`PatternId`]): an empty or
//!   unknown id is a `400`, and so is a word that does not fit the pattern
//!   (`word_does_not_fit`), judged by core ([`GenerateOptions::check`]) before any try
//!   (ADR-32). `GET /api/patterns` lists the patterns.
//! - Up to [`MAX_TRIES`] tries, one at a time. Each draws a seed ([`AppState::seeds`]), makes
//!   a name with [`ubn_core::generate_with`] and runs the same check as
//!   `/api/check` ([`check::run_without_availability`]: no availability lookup, to keep tries
//!   cheap, ADR-33), then sends an `attempt` event shaped like compare's `result` event, plus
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

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use futures_util::stream;
use serde::{Deserialize, Serialize};
use ubn_core::{
    Confidence, GenerateError, GenerateOptions, IncludedWord, Level, LevelError, LevelInfo,
    NameWord, PatternError, PatternId, PatternInfo, VerdictLevel, WordError, generate_with, levels,
    patterns,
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
    word: Option<String>,
    pattern: Option<String>,
    level: Option<String>,
}

/// One pattern of `GET /api/patterns`.
#[derive(Debug, Serialize)]
pub(crate) struct PatternJson {
    id: &'static str,
    label: &'static str,
    example: &'static str,
}

impl From<PatternInfo> for PatternJson {
    fn from(info: PatternInfo) -> Self {
        Self {
            id: info.id,
            label: info.label,
            example: info.example,
        }
    }
}

/// The body of `GET /api/patterns`.
#[derive(Debug, Serialize)]
pub(crate) struct Patterns {
    patterns: Vec<PatternJson>,
}

/// `GET /api/patterns`: every pattern the generator can be told to use, in table order.
pub(crate) async fn list_patterns() -> Json<Patterns> {
    Json(Patterns {
        patterns: patterns().into_iter().map(PatternJson::from).collect(),
    })
}

/// One level of `GET /api/levels`.
#[derive(Debug, Serialize)]
pub(crate) struct LevelJson {
    id: &'static str,
    label: &'static str,
    example: &'static str,
    words: &'static str,
}

impl From<LevelInfo> for LevelJson {
    fn from(info: LevelInfo) -> Self {
        Self {
            id: info.id,
            label: info.label,
            example: info.example,
            words: info.words,
        }
    }
}

/// The body of `GET /api/levels`.
#[derive(Debug, Serialize)]
pub(crate) struct Levels {
    levels: Vec<LevelJson>,
}

/// `GET /api/levels`: the levels `level` of `GET /api/generate` takes (ADR-44), shortest first.
/// A list of its own, so `/api/patterns` keeps its shape.
pub(crate) async fn list_levels() -> Json<Levels> {
    Json(Levels {
        levels: levels().into_iter().map(LevelJson::from).collect(),
    })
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

/// Where the stream is: the next try to make, or the `done` event still to send. A try knows the
/// patterns of the tries before it, which it avoids (ADR-36).
enum Step {
    Try { index: usize, tried: Vec<PatternId> },
    Done(Option<String>),
    End,
}

/// `GET /api/generate?word=<word>&pattern=<id>&level=<level>`: an SSE stream of `attempt` events, one per
/// try, then `done`; or `400` with an `ApiError` before any stream when `word` or `pattern` is
/// invalid or the word or level does not fit the pattern. All three are optional.
pub(crate) async fn generate(
    State(state): State<AppState>,
    Peer(peer): Peer,
    params: Result<Query<GenerateParams>, QueryRejection>,
) -> Response {
    let Query(params) = match params {
        Ok(params) => params,
        Err(rejection) => return bad_request("bad_query", rejection.body_text()),
    };
    let word = match parse_word(&params) {
        Ok(options) => options,
        Err(response) => return response,
    };
    let pattern = match parse_pattern(&params) {
        Ok(pattern) => pattern,
        Err(response) => return response,
    };
    let level = match parse_level(&params) {
        Ok(level) => level,
        Err(response) => return response,
    };
    // The word and the level have to fit the pattern, for every seed: judged once, before the
    // stream.
    if let Err(response) = check_fit(&word, pattern, level) {
        return response;
    }
    let client = client_key(peer);
    let events = stream::unfold(
        Step::Try {
            index: 0,
            tried: Vec::new(),
        },
        move |step| {
            let state = state.clone();
            let word = word.clone();
            async move {
                match step {
                    Step::Try { index, tried } => {
                        let (attempt, next) =
                            attempt(&state, client, index, tried, word, pattern, level).await;
                        Some((Event::default().event("attempt").json_data(attempt), next))
                    }
                    Step::Done(name) => Some((
                        Event::default().event("done").json_data(Done { name }),
                        Step::End,
                    )),
                    Step::End => None,
                }
            }
        },
    );
    // Comments every 15 seconds keep proxies from closing the stream while slow tries run.
    Sse::new(events)
        .keep_alive(KeepAlive::default())
        .into_response()
}

/// The word of the query, validated by core; a `400` response if it is invalid. A missing
/// parameter means no word; a present but empty one is an error.
fn parse_word(params: &GenerateParams) -> Result<Option<IncludedWord>, Response> {
    Ok(match &params.word {
        Some(input) => Some(IncludedWord::parse(input).map_err(|error| {
            let code = match error {
                WordError::Empty => "empty_word",
                WordError::TooLong => "word_too_long",
                WordError::NotLetters => "word_not_letters",
            };
            bad_request(code, format!("{error}"))
        })?),
        None => None,
    })
}

/// The pattern of the query, validated by core; a `400` response if it is empty or unknown. A
/// missing parameter means no pattern, a present but empty one is an error, as for `word`.
fn parse_pattern(params: &GenerateParams) -> Result<Option<PatternId>, Response> {
    Ok(match &params.pattern {
        Some(input) => Some(PatternId::parse(input).map_err(|error| {
            let code = match error {
                PatternError::Empty => "empty_pattern",
                PatternError::Unknown => "unknown_pattern",
            };
            bad_request(code, format!("{error}"))
        })?),
        None => None,
    })
}

/// The level of the query, validated by core; a `400` response if it is empty or unknown. A
/// missing parameter means no level, a present but empty one is an error, as for `word`.
fn parse_level(params: &GenerateParams) -> Result<Option<Level>, Response> {
    Ok(match &params.level {
        Some(input) => Some(Level::parse(input).map_err(|error| {
            let code = match error {
                LevelError::Empty => "empty_level",
                LevelError::Unknown => "unknown_level",
            };
            bad_request(code, format!("{error}"))
        })?),
        None => None,
    })
}

/// `400` when core says the options cannot give a name, for any seed: `word_does_not_fit` when
/// the chosen pattern cannot take the word (ADR-32), `level_does_not_fit` when the level asks for
/// what the chosen pattern cannot make or no name of the level can hold the word (ADR-44).
fn check_fit(
    word: &Option<IncludedWord>,
    pattern: Option<PatternId>,
    level: Option<Level>,
) -> Result<(), Response> {
    let options = GenerateOptions {
        seed: 0,
        word: word.clone(),
        pattern,
        level,
        avoid: Vec::new(),
        candidates: None,
    };
    options.check().map_err(|error| match error {
        GenerateError::WordDoesNotFit => {
            let (Some(word), Some(pattern)) = (word, pattern) else {
                unreachable!("only a chosen pattern and a word can fail to fit")
            };
            bad_request(
                "word_does_not_fit",
                format!(
                    "\"{}\" does not fit the pattern \"{}\"",
                    word.as_str(),
                    pattern.label()
                ),
            )
        }
        GenerateError::LevelDoesNotFit => {
            let Some(level) = level else {
                unreachable!("only a level can fail to fit")
            };
            let message = match (pattern, word) {
                (Some(pattern), _) => format!(
                    "the pattern \"{}\" makes no name of the level \"{}\"",
                    pattern.label(),
                    level.as_str()
                ),
                (None, Some(word)) => format!(
                    "no name of the level \"{}\" can hold \"{}\"",
                    level.as_str(),
                    word.as_str()
                ),
                (None, None) => format!("no name of the level \"{}\"", level.as_str()),
            };
            bad_request("level_does_not_fit", message)
        }
    })
}

/// Try number `index`: a new name and its check, and what comes after it.
async fn attempt(
    state: &AppState,
    client: IpAddr,
    index: usize,
    mut tried: Vec<PatternId>,
    word: Option<IncludedWord>,
    pattern: Option<PatternId>,
    level: Option<Level>,
) -> (Attempt, Step) {
    // The options were checked before the stream: the same word, pattern and level fit for any
    // seed.
    let generated = generate_with(&GenerateOptions {
        seed: state.seed(),
        word,
        pattern,
        level,
        // With no chosen pattern, the tries differ in shape: core leaves out the patterns of
        // the earlier ones. With a chosen one, every try has it.
        // Each try is the best of the default number of candidates (ADR-38), the same rules.
        avoid: tried.clone(),
        candidates: None,
    })
    .expect("the word and the level were checked against the pattern");
    tried.push(generated.pattern());
    let words: Vec<WordJson> = generated.words().iter().map(WordJson::from).collect();
    let name = generated.into_name();
    let query = name.as_str().to_owned();
    let key = name.normalized().key().to_owned();
    // A task of its own, as in compare: a panic stays with this try, and the check finishes
    // even if the client goes away.
    let task = tokio::spawn({
        let state = state.clone();
        async move { check::run_without_availability(&state, &name, client).await }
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
                Step::Try {
                    index: index + 1,
                    tried,
                }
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
                Step::Try {
                    index: index + 1,
                    tried,
                }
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
