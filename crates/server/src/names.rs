//! `GET /api/names` (SPEC §7.6, ADR-50): a list of generated names that no source was asked
//! about, so it takes nothing from the rate limit.
//!
//! - `word`, `idea` and `level` are those of `GET /api/generate`, with the same `400`s.
//! - `count` is from 1 to [`MAX_NAMES`], the default; anything else is `400 invalid_count`.
//! - One seed per request ([`AppState::seed`]); core makes the whole list from it
//!   ([`generate_list`]), and decides which names go together.

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::header::CACHE_CONTROL;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use ubn_core::{GenerateOptions, GeneratedName, generate_list};

use crate::AppState;
use crate::check::bad_request;
use crate::generate::{GenerateParams, WordJson, parse_options, refusal};

/// The most names of a list, and how many it has without `count`.
pub const MAX_NAMES: usize = 20;

/// The `count` of the query string, read apart from the options.
#[derive(Debug, Deserialize)]
pub(crate) struct CountParam {
    count: Option<String>,
}

/// One name of the list.
#[derive(Debug, Serialize)]
struct NameJson {
    name: String,
    words: Vec<WordJson>,
}

impl From<&GeneratedName> for NameJson {
    fn from(generated: &GeneratedName) -> Self {
        Self {
            name: generated.name().as_str().to_owned(),
            words: generated.words().iter().map(WordJson::from).collect(),
        }
    }
}

/// The body of `GET /api/names`.
#[derive(Debug, Serialize)]
struct Names {
    /// Always `false`: no source was asked about these names.
    checked: bool,
    names: Vec<NameJson>,
}

/// `GET /api/names?count=<n>&word=<word>&idea=<id>&level=<level>`: up to `count` names; or
/// `400` with an `ApiError`. All four are optional.
pub(crate) async fn names(
    State(state): State<AppState>,
    count: Result<Query<CountParam>, QueryRejection>,
    params: Result<Query<GenerateParams>, QueryRejection>,
) -> Response {
    let (Query(count), Query(params)) = match (count, params) {
        (Ok(count), Ok(params)) => (count, params),
        (Err(rejection), _) | (_, Err(rejection)) => {
            return bad_request("bad_query", rejection.body_text());
        }
    };
    let count = match parse_count(count.count.as_deref()) {
        Ok(count) => count,
        Err(response) => return response,
    };
    let options = match parse_options(&params) {
        Ok(options) => GenerateOptions {
            seed: state.seed(),
            ..options
        },
        Err(response) => return response,
    };
    let names = match generate_list(&options, count) {
        Ok(names) => names,
        Err(error) => return refusal(error, &options),
    };
    let body = Names {
        checked: false,
        names: names.iter().map(NameJson::from).collect(),
    };
    ([(CACHE_CONTROL, "no-store")], Json(body)).into_response()
}

fn parse_count(input: Option<&str>) -> Result<usize, Response> {
    let Some(input) = input else {
        return Ok(MAX_NAMES);
    };
    match input.parse() {
        Ok(count @ 1..=MAX_NAMES) => Ok(count),
        _ => Err(bad_request(
            "invalid_count",
            format!("count must be a number from 1 to {MAX_NAMES}"),
        )),
    }
}
