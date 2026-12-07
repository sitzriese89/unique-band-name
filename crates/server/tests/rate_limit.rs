//! Integration tests for the per-client limit on uncached checks (SPEC §8.2), with fake
//! sources (ADR-8: no real APIs).

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    extract::connect_info::MockConnectInfo,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::Value;
use server::cache::Cache;
use server::{AppState, Config, app};
use sources::Source;
use tower::ServiceExt;
use ubn_core::{BandName, SourceId, SourceOutcome, UnavailableReason};

/// A source that finds nothing and counts its searches. One that isn't configured answers
/// `NotConfigured`, like Discogs without a token; one that is `down` answers `Error`.
struct Fake {
    id: SourceId,
    configured: bool,
    down: AtomicBool,
    calls: AtomicUsize,
}

impl Fake {
    fn new(id: SourceId, configured: bool) -> Arc<Self> {
        Arc::new(Self {
            id,
            configured,
            down: AtomicBool::new(false),
            calls: AtomicUsize::new(0),
        })
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl Source for Fake {
    fn id(&self) -> SourceId {
        self.id
    }

    fn is_configured(&self) -> bool {
        self.configured
    }

    async fn search(&self, _name: &BandName) -> SourceOutcome {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let reason = if !self.configured {
            UnavailableReason::NotConfigured
        } else if self.down.load(Ordering::SeqCst) {
            UnavailableReason::Error
        } else {
            return SourceOutcome::Available { candidates: vec![] };
        };
        SourceOutcome::Unavailable {
            reason,
            message: "the fake can't answer".into(),
        }
    }
}

const LIMIT: usize = 20;
const PEER: &str = "192.0.2.1:50000";

struct Harness {
    router: Router,
    mb: Arc<Fake>,
    discogs: Arc<Fake>,
    now: Arc<Mutex<SystemTime>>,
}

impl Harness {
    async fn new(trust_fly: bool) -> Self {
        Self::with_discogs(trust_fly, true).await
    }

    async fn with_discogs(trust_fly: bool, discogs_configured: bool) -> Self {
        let mb = Fake::new(SourceId::MusicBrainz, true);
        let discogs = Fake::new(SourceId::Discogs, discogs_configured);
        // 2026-01-01T00:00:00Z
        let now = Arc::new(Mutex::new(UNIX_EPOCH + Duration::from_secs(1_767_225_600)));
        let clock = {
            let now = Arc::clone(&now);
            Arc::new(move || *now.lock().unwrap())
        };
        let sources: Vec<Arc<dyn Source>> = vec![mb.clone(), discogs.clone()];
        let state = AppState::new(Cache::in_memory().await.unwrap(), sources)
            .with_clock(clock)
            .with_trust_fly_client_ip(trust_fly);
        Self {
            router: app(&Config::default(), state),
            mb,
            discogs,
            now,
        }
    }

    fn advance(&self, by: Duration) {
        *self.now.lock().unwrap() += by;
    }

    fn calls(&self) -> (usize, usize) {
        (self.mb.calls(), self.discogs.calls())
    }

    /// `GET uri` from the TCP peer `peer`, with `Fly-Client-IP: fly` if given. Returns the
    /// status, the `Retry-After` header and the body.
    async fn get_from(
        &self,
        uri: &str,
        peer: &str,
        fly: Option<&str>,
    ) -> (StatusCode, Option<String>, Value) {
        let mut request = Request::get(uri);
        if let Some(fly) = fly {
            request = request.header("Fly-Client-IP", fly);
        }
        let mut request = request.body(Body::empty()).unwrap();
        let peer: SocketAddr = peer.parse().unwrap();
        request.extensions_mut().insert(ConnectInfo(peer));
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let retry_after = response
            .headers()
            .get(header::RETRY_AFTER)
            .map(|value| value.to_str().unwrap().to_owned());
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let body = serde_json::from_slice(&body).unwrap_or(Value::Null);
        (status, retry_after, body)
    }

    async fn check_from(&self, name: &str, peer: &str, fly: Option<&str>) -> StatusCode {
        let (status, _, _) = self
            .get_from(&format!("/api/check?name={name}"), peer, fly)
            .await;
        status
    }

    async fn check(&self, name: &str) -> StatusCode {
        self.check_from(name, PEER, None).await
    }

    /// Spends `PEER`'s whole budget on new names.
    async fn spend_budget(&self) {
        for n in 0..LIMIT {
            assert_eq!(self.check(&format!("band{n}")).await, StatusCode::OK, "{n}");
        }
    }
}

#[tokio::test]
async fn the_21st_uncached_check_in_a_minute_is_refused_before_any_search() {
    let h = Harness::new(false).await;
    h.spend_budget().await;
    assert_eq!(h.calls(), (LIMIT, LIMIT));

    let (status, retry_after, body) = h.get_from("/api/check?name=one%20more", PEER, None).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(retry_after.as_deref(), Some("60"));
    assert_eq!(body["error"], "rate_limited");
    assert!(
        body["message"].as_str().unwrap().contains("60 seconds"),
        "{body}"
    );
    // No source was asked.
    assert_eq!(h.calls(), (LIMIT, LIMIT));
}

#[tokio::test]
async fn cached_checks_are_free_and_work_with_the_budget_spent() {
    let h = Harness::new(false).await;
    // The same name over and over takes one slot: every later check is cached.
    for _ in 0..3 * LIMIT {
        assert_eq!(h.check("Blackbird").await, StatusCode::OK);
    }
    assert_eq!(h.calls(), (1, 1));
    // So 19 new names still fit, the 20th doesn't.
    for n in 1..LIMIT {
        assert_eq!(h.check(&format!("band{n}")).await, StatusCode::OK, "{n}");
    }
    assert_eq!(h.check("one%20more").await, StatusCode::TOO_MANY_REQUESTS);

    // With the budget spent, cached names (any spelling of their key) still work.
    let (status, _, body) = h
        .get_from("/api/check?name=the%20BLACKBIRD", PEER, None)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["cached"], true);
    assert_eq!(h.check("band5").await, StatusCode::OK);
    assert_eq!(h.calls(), (LIMIT, LIMIT));
}

#[tokio::test]
async fn a_source_that_is_not_configured_costs_nothing() {
    let h = Harness::with_discogs(false, false).await;
    // Discogs is asked again every time, but sends nothing upstream: only MusicBrainz' first
    // search counts.
    for _ in 0..3 * LIMIT {
        assert_eq!(h.check("Blackbird").await, StatusCode::OK);
    }
    assert_eq!(h.calls(), (1, 3 * LIMIT));
}

#[tokio::test]
async fn a_partly_cached_check_counts() {
    let h = Harness::new(false).await;
    h.discogs.down.store(true, Ordering::SeqCst);
    // MusicBrainz' answer is cached; Discogs, configured but down, is asked upstream each time.
    for _ in 0..LIMIT {
        assert_eq!(h.check("Blackbird").await, StatusCode::OK);
    }
    assert_eq!(h.check("Blackbird").await, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(h.calls(), (1, LIMIT));
}

#[tokio::test]
async fn separate_ips_have_separate_budgets() {
    let h = Harness::new(false).await;
    h.spend_budget().await;
    assert_eq!(h.check("one%20more").await, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(
        h.check_from("one%20more", "198.51.100.7:1234", None).await,
        StatusCode::OK
    );
    // Another port of the same address is the same client.
    assert_eq!(
        h.check_from("yet%20another", "192.0.2.1:1", None).await,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[tokio::test]
async fn fly_client_ip_is_the_client_when_trusted() {
    let h = Harness::new(true).await;
    // Every request comes through the same proxy peer; the header tells the clients apart.
    for n in 0..LIMIT {
        let status = h
            .check_from(&format!("band{n}"), PEER, Some("203.0.113.1"))
            .await;
        assert_eq!(status, StatusCode::OK);
    }
    assert_eq!(
        h.check_from("one%20more", PEER, Some("203.0.113.1")).await,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(
        h.check_from("one%20more", PEER, Some("203.0.113.2")).await,
        StatusCode::OK
    );
    // Without the header, the peer has its own budget.
    assert_eq!(h.check_from("one%20more", PEER, None).await, StatusCode::OK);
}

#[tokio::test]
async fn fly_client_ip_is_ignored_when_not_trusted() {
    let h = Harness::new(false).await;
    // A client making up a new header each time doesn't get a new budget.
    for n in 0..LIMIT {
        let fly = format!("203.0.113.{n}");
        let status = h.check_from(&format!("band{n}"), PEER, Some(&fly)).await;
        assert_eq!(status, StatusCode::OK);
    }
    assert_eq!(
        h.check_from("one%20more", PEER, Some("203.0.113.200"))
            .await,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[tokio::test]
async fn the_budget_refills_as_the_minute_slides() {
    let h = Harness::new(false).await;
    h.spend_budget().await;
    h.advance(Duration::from_secs(59));
    let (status, retry_after, _) = h.get_from("/api/check?name=one%20more", PEER, None).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(retry_after.as_deref(), Some("1"));
    h.advance(Duration::from_secs(1));
    assert_eq!(h.check("one%20more").await, StatusCode::OK);
}

#[tokio::test]
async fn health_and_static_files_are_never_limited() {
    let h = Harness::new(false).await;
    h.spend_budget().await;
    assert_eq!(h.check("one%20more").await, StatusCode::TOO_MANY_REQUESTS);
    for _ in 0..3 * LIMIT {
        let (status, _, body) = h.get_from("/api/health", PEER, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["status"], "ok");
        let (status, _, _) = h.get_from("/check/one%20more", PEER, None).await;
        assert_ne!(status, StatusCode::TOO_MANY_REQUESTS);
    }
}

#[tokio::test]
async fn the_peer_comes_from_connect_info() {
    // As `main` serves it, the peer comes from the connection; tests fake that with a layer.
    let mb = Fake::new(SourceId::MusicBrainz, true);
    let sources: Vec<Arc<dyn Source>> = vec![mb.clone()];
    let state = AppState::new(Cache::in_memory().await.unwrap(), sources).with_rate_limit(1);
    let router = app(&Config::default(), state)
        .layer(MockConnectInfo(SocketAddr::from(([192, 0, 2, 1], 1))));
    let get = |uri: &'static str| {
        let router = router.clone();
        async move {
            router
                .oneshot(Request::get(uri).body(Body::empty()).unwrap())
                .await
                .unwrap()
                .status()
        }
    };
    assert_eq!(get("/api/check?name=a").await, StatusCode::OK);
    assert_eq!(
        get("/api/check?name=b").await,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(mb.calls(), 1);
}
