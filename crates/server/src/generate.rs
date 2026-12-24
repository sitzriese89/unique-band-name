//! `GET /api/generate` (SPEC §6.5, §7.3): a random band name that is already checked, with
//! each try streamed as Server-Sent Events like `/api/compare` (ADR-11, ADR-19).
//!
//! - The optional `word` parameter is parsed with core ([`IncludedWord`]) before the stream
//!   starts: an invalid word is a `400` with an `ApiError`. Every try uses the same one
//!   (ADR-21, ADR-25). Other parameters are ignored, so an old `mood` in a shared link does
//!   nothing (ADR-27).
//! - The optional `level` (`one`, `short`, `phrase`, `sentence`) is parsed by core ([`Level`]):
//!   an empty or unknown one is a `400`, and so is one that conflicts with the chosen idea or
//!   that no name can hold the word of (`level_does_not_fit`, ADR-44). `GET /api/levels` lists
//!   the levels.
//! - The optional `idea` parameter is parsed the same way ([`IdeaId`]): an empty or unknown id
//!   is a `400`, and so is a word that does not fit the idea or that names a group of people
//!   or is refused (`word_does_not_fit`), judged by core ([`GenerateOptions::check`]) before any
//!   try (ADR-32, ADR-47, ADR-48, ADR-52). `GET /api/ideas` lists the ideas.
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
    Confidence, GenerateError, GenerateOptions, IdeaError, IdeaId, IdeaInfo, IncludedWord, Level,
    LevelError, LevelInfo, NameWord, VerdictLevel, WordError, generate_with, ideas, levels,
};

use crate::AppState;
use crate::check::{self, Peer, bad_request};
use crate::compare::{NameOutcome, NameResult};
use crate::rate_limit::client_key;

/// The most names one generate request tries (SPEC §6.5).
pub const MAX_TRIES: usize = 3;

/// The options in the query string of `GET /api/generate` and `GET /api/names`.
#[derive(Debug, Deserialize)]
pub(crate) struct GenerateParams {
    word: Option<String>,
    idea: Option<String>,
    level: Option<String>,
}

/// One idea of `GET /api/ideas`.
#[derive(Debug, Serialize)]
pub(crate) struct IdeaJson {
    id: &'static str,
    label: &'static str,
    example: &'static str,
}

impl From<IdeaInfo> for IdeaJson {
    fn from(info: IdeaInfo) -> Self {
        Self {
            id: info.id,
            label: info.label,
            example: info.example,
        }
    }
}

/// The body of `GET /api/ideas`.
#[derive(Debug, Serialize)]
pub(crate) struct Ideas {
    ideas: Vec<IdeaJson>,
}

/// `GET /api/ideas`: every idea the generator can be told to use, in the order of core's list.
pub(crate) async fn list_ideas() -> Json<Ideas> {
    Json(Ideas {
        ideas: ideas().into_iter().map(IdeaJson::from).collect(),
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
/// A list of its own, so `/api/ideas` keeps its shape.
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
pub(crate) struct WordJson {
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
/// ideas of the tries before it, which it avoids (ADR-36, ADR-47).
enum Step {
    Try { index: usize, tried: Vec<IdeaId> },
    Done(Option<String>),
    End,
}

/// `GET /api/generate?word=<word>&idea=<id>&level=<level>`: an SSE stream of `attempt` events, one per
/// try, then `done`; or `400` with an `ApiError` before any stream when `word` or `idea` is
/// invalid or the word or level does not fit the idea. All three are optional.
pub(crate) async fn generate(
    State(state): State<AppState>,
    Peer(peer): Peer,
    params: Result<Query<GenerateParams>, QueryRejection>,
) -> Response {
    let Query(params) = match params {
        Ok(params) => params,
        Err(rejection) => return bad_request("bad_query", rejection.body_text()),
    };
    let options = match parse_options(&params) {
        Ok(options) => options,
        Err(response) => return response,
    };
    // The word and the level have to fit the idea, for every seed: judged once, before the
    // stream.
    if let Err(error) = options.check() {
        return refusal(error, &options);
    }
    let client = client_key(peer);
    let events = stream::unfold(
        Step::Try {
            index: 0,
            tried: Vec::new(),
        },
        move |step| {
            let state = state.clone();
            let options = options.clone();
            async move {
                match step {
                    Step::Try { index, tried } => {
                        let (attempt, next) = attempt(&state, client, index, tried, options).await;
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

/// The options of the query, without a seed: each parameter validated by core, a `400`
/// response for the first invalid one. [`GenerateOptions::check`] is left to the caller.
pub(crate) fn parse_options(params: &GenerateParams) -> Result<GenerateOptions, Response> {
    Ok(GenerateOptions {
        word: parse_word(params)?,
        idea: parse_idea(params)?,
        level: parse_level(params)?,
        ..GenerateOptions::default()
    })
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

/// The idea of the query, validated by core; a `400` response if it is empty or unknown. A
/// missing parameter means no idea, a present but empty one is an error, as for `word`.
fn parse_idea(params: &GenerateParams) -> Result<Option<IdeaId>, Response> {
    Ok(match &params.idea {
        Some(input) => Some(IdeaId::parse(input).map_err(|error| {
            let code = match error {
                IdeaError::Empty => "empty_idea",
                IdeaError::Unknown => "unknown_idea",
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

/// The `400` for options that core says cannot give a name, for any seed: `word_does_not_fit`
/// when the word names a group of people (ADR-48), is refused (ADR-52) or the chosen idea cannot
/// take it (ADR-32), `level_does_not_fit` when the level asks for what the chosen idea cannot make or no name of
/// the level can hold the word (ADR-44).
pub(crate) fn refusal(error: GenerateError, options: &GenerateOptions) -> Response {
    let GenerateOptions {
        word, idea, level, ..
    } = options;
    let (idea, level) = (*idea, *level);
    match error {
        GenerateError::WordNamesGroup => {
            let Some(word) = word else {
                unreachable!("only a word can name a group")
            };
            bad_request(
                "word_does_not_fit",
                format!(
                    "\"{}\" names a group of people and can't be used in a generated name",
                    word.as_str()
                ),
            )
        }
        GenerateError::WordRefused => {
            let Some(word) = word else {
                unreachable!("only a word can be refused")
            };
            bad_request(
                "word_does_not_fit",
                format!("\"{}\" can't be used in a generated name", word.as_str()),
            )
        }
        GenerateError::WordDoesNotFit => {
            let (Some(word), Some(idea)) = (word, idea) else {
                unreachable!("only a chosen idea and a word can fail to fit")
            };
            bad_request(
                "word_does_not_fit",
                format!(
                    "\"{}\" does not fit the idea \"{}\"",
                    word.as_str(),
                    idea.label()
                ),
            )
        }
        GenerateError::LevelDoesNotFit => {
            let Some(level) = level else {
                unreachable!("only a level can fail to fit")
            };
            let message = match (idea, word) {
                (Some(idea), _) => format!(
                    "the idea \"{}\" makes no name of the level \"{}\"",
                    idea.label(),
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
    }
}

/// Try number `index`: a new name and its check, and what comes after it.
async fn attempt(
    state: &AppState,
    client: IpAddr,
    index: usize,
    mut tried: Vec<IdeaId>,
    options: GenerateOptions,
) -> (Attempt, Step) {
    // The options were checked before the stream: the same word, idea and level fit for any
    // seed.
    let generated = generate_with(&GenerateOptions {
        seed: state.seed(),
        // With no chosen idea, the tries differ: core leaves out the ideas of the earlier ones.
        // With a chosen one, every try is of it.
        avoid: tried.clone(),
        ..options
    })
    .expect("the word and the level were checked against the idea");
    tried.push(generated.idea());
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
