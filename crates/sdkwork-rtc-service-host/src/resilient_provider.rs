use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::{Condvar, Mutex, OnceLock, mpsc};
use std::thread;
use std::time::Duration;

use sdkwork_communication_rtc_service::{
    ProviderHealthSnapshot, ProviderPluginDescriptor, RtcCdnRelayHandle, RtcCdnRelayStartRequest,
    RtcCdnRelayStopRequest, RtcContractError, RtcCreateMediaSessionRequest,
    RtcLiveAudiencePlayback, RtcLiveAudiencePlaybackRequest, RtcParticipantCredential,
    RtcParticipantCredentialContext, RtcProviderPort, RtcProviderQueryRequest,
    RtcProviderQueryResult, RtcProviderWebhookEvent, RtcProviderWebhookParseRequest,
    RtcProviderWebhookVerifyRequest, RtcRecordingArtifact, RtcRecordingArtifactExportRequest,
    RtcRecordingArtifactsFuture, RtcSessionHandle,
};

const DEFAULT_PROVIDER_TIMEOUT_MS: u64 = 30_000;
const DEFAULT_PROVIDER_WORKERS: usize = 16;
const MAX_PROVIDER_WORKERS: usize = 256;
const DEFAULT_PENDING_CALLS_PER_WORKER: usize = 64;
const MAX_PROVIDER_PENDING_CALLS: usize = 16_384;

type ProviderCallJob = Box<dyn FnOnce() + Send + 'static>;

struct ProviderCallPoolState {
    jobs: VecDeque<ProviderCallJob>,
}

struct ProviderCallPool {
    state: Arc<(Mutex<ProviderCallPoolState>, Condvar)>,
    max_pending_calls: usize,
}

impl ProviderCallPool {
    fn shared() -> &'static Arc<Self> {
        static POOL: OnceLock<Arc<ProviderCallPool>> = OnceLock::new();
        POOL.get_or_init(|| {
            let workers = provider_worker_threads();
            Arc::new(Self::new(workers, provider_max_pending_calls(workers)))
        })
    }

    fn new(workers: usize, max_pending_calls: usize) -> Self {
        let workers = workers.clamp(1, MAX_PROVIDER_WORKERS);
        let state = Arc::new((
            Mutex::new(ProviderCallPoolState {
                jobs: VecDeque::with_capacity(max_pending_calls.min(256)),
            }),
            Condvar::new(),
        ));
        for index in 0..workers {
            let worker_state = Arc::clone(&state);
            let _ = thread::Builder::new()
                .name(format!("rtc-provider-{index}"))
                .spawn(move || run_provider_worker(worker_state));
        }
        Self {
            state,
            max_pending_calls: max_pending_calls.max(1),
        }
    }

    fn submit(&self, job: ProviderCallJob) -> bool {
        let (lock, condvar) = &*self.state;
        let mut guard = lock.lock().expect("rtc provider call pool lock");
        if guard.jobs.len() >= self.max_pending_calls {
            return false;
        }
        guard.jobs.push_back(job);
        condvar.notify_one();
        true
    }
}

fn run_provider_worker(state: Arc<(Mutex<ProviderCallPoolState>, Condvar)>) {
    let (lock, condvar) = &*state;
    loop {
        let job = {
            let mut guard = lock.lock().expect("rtc provider call pool lock");
            loop {
                if let Some(job) = guard.jobs.pop_front() {
                    break job;
                }
                guard = condvar.wait(guard).expect("rtc provider call pool wait");
            }
        };
        job();
    }
}

fn provider_call_timeout_ms() -> u64 {
    std::env::var("SDKWORK_RTC_PROVIDER_TIMEOUT_MS")
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(DEFAULT_PROVIDER_TIMEOUT_MS)
}

fn provider_worker_threads() -> usize {
    std::env::var("SDKWORK_RTC_PROVIDER_WORKER_THREADS")
        .ok()
        .and_then(|value| value.trim().parse::<usize>().ok())
        .filter(|value| *value > 0)
        .map(|value| value.min(MAX_PROVIDER_WORKERS))
        .unwrap_or_else(|| {
            thread::available_parallelism()
                .map(|parallelism| parallelism.get().saturating_mul(2).clamp(4, 32))
                .unwrap_or(DEFAULT_PROVIDER_WORKERS)
        })
}

fn provider_max_pending_calls(workers: usize) -> usize {
    std::env::var("SDKWORK_RTC_PROVIDER_MAX_PENDING_CALLS")
        .ok()
        .and_then(|value| value.trim().parse::<usize>().ok())
        .filter(|value| *value > 0)
        .map(|value| value.min(MAX_PROVIDER_PENDING_CALLS))
        .unwrap_or_else(|| {
            workers
                .saturating_mul(DEFAULT_PENDING_CALLS_PER_WORKER)
                .min(MAX_PROVIDER_PENDING_CALLS)
        })
}

pub fn wrap_provider_with_timeout(provider: Arc<dyn RtcProviderPort>) -> Arc<dyn RtcProviderPort> {
    Arc::new(TimeoutRtcProviderPort {
        inner: provider,
        timeout_ms: provider_call_timeout_ms(),
    })
}

struct TimeoutRtcProviderPort {
    inner: Arc<dyn RtcProviderPort>,
    timeout_ms: u64,
}

impl TimeoutRtcProviderPort {
    fn run_with_timeout<T, F>(
        &self,
        operation: &'static str,
        callback: F,
    ) -> Result<T, RtcContractError>
    where
        T: Send + 'static,
        F: FnOnce(Arc<dyn RtcProviderPort>) -> Result<T, RtcContractError> + Send + 'static,
    {
        let inner = Arc::clone(&self.inner);
        let (sender, receiver) = mpsc::channel();
        let submitted = ProviderCallPool::shared().submit(Box::new(move || {
            let result =
                match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| callback(inner))) {
                    Ok(result) => result,
                    Err(_) => Err(RtcContractError::Unavailable(format!(
                        "RTC provider {operation} panicked"
                    ))),
                };
            let _ = sender.send(result);
        }));
        if !submitted {
            return Err(RtcContractError::Unavailable(format!(
                "RTC provider {operation} is busy; retry shortly"
            )));
        }
        match receiver.recv_timeout(Duration::from_millis(self.timeout_ms)) {
            Ok(result) => result,
            Err(mpsc::RecvTimeoutError::Timeout) => Err(RtcContractError::Unavailable(format!(
                "RTC provider {operation} timed out after {} ms",
                self.timeout_ms
            ))),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(RtcContractError::Unavailable(
                format!("RTC provider {operation} failed unexpectedly"),
            )),
        }
    }
}

impl RtcProviderPort for TimeoutRtcProviderPort {
    fn descriptor(&self) -> ProviderPluginDescriptor {
        self.inner.descriptor()
    }

    fn create_session(
        &self,
        request: RtcCreateMediaSessionRequest,
    ) -> Result<RtcSessionHandle, RtcContractError> {
        self.inner.create_session(request)
    }

    fn close_session(
        &self,
        tenant_id: &str,
        rtc_session_id: &str,
    ) -> Result<bool, RtcContractError> {
        self.inner.close_session(tenant_id, rtc_session_id)
    }

    fn issue_participant_credential(
        &self,
        tenant_id: &str,
        rtc_session_id: &str,
        participant_id: &str,
        context: Option<&RtcParticipantCredentialContext>,
    ) -> Result<RtcParticipantCredential, RtcContractError> {
        self.inner
            .issue_participant_credential(tenant_id, rtc_session_id, participant_id, context)
    }

    fn refresh_participant_credential(
        &self,
        tenant_id: &str,
        rtc_session_id: &str,
        participant_id: &str,
        context: Option<&RtcParticipantCredentialContext>,
    ) -> Result<RtcParticipantCredential, RtcContractError> {
        self.inner.refresh_participant_credential(
            tenant_id,
            rtc_session_id,
            participant_id,
            context,
        )
    }

    fn export_recording_artifact(
        &self,
        tenant_id: &str,
        rtc_session_id: &str,
    ) -> Result<Option<RtcRecordingArtifact>, RtcContractError> {
        let tenant_id = tenant_id.to_owned();
        let rtc_session_id = rtc_session_id.to_owned();
        self.run_with_timeout("export_recording_artifact", move |inner| {
            inner.export_recording_artifact(tenant_id.as_str(), rtc_session_id.as_str())
        })
    }

    fn export_recording_artifacts(
        &self,
        tenant_id: &str,
        rtc_session_id: &str,
    ) -> Result<Vec<RtcRecordingArtifact>, RtcContractError> {
        let tenant_id = tenant_id.to_owned();
        let rtc_session_id = rtc_session_id.to_owned();
        self.run_with_timeout("export_recording_artifacts", move |inner| {
            inner.export_recording_artifacts(tenant_id.as_str(), rtc_session_id.as_str())
        })
    }

    fn export_recording_artifacts_for_query<'a>(
        &'a self,
        request: RtcRecordingArtifactExportRequest,
    ) -> RtcRecordingArtifactsFuture<'a> {
        self.inner.export_recording_artifacts_for_query(request)
    }

    fn start_cdn_relay(
        &self,
        request: RtcCdnRelayStartRequest,
    ) -> Result<RtcCdnRelayHandle, RtcContractError> {
        self.run_with_timeout("start_cdn_relay", move |inner| {
            inner.start_cdn_relay(request)
        })
    }

    fn stop_cdn_relay(&self, request: RtcCdnRelayStopRequest) -> Result<bool, RtcContractError> {
        self.run_with_timeout("stop_cdn_relay", move |inner| inner.stop_cdn_relay(request))
    }

    fn resolve_live_audience_playback(
        &self,
        request: RtcLiveAudiencePlaybackRequest,
    ) -> Result<RtcLiveAudiencePlayback, RtcContractError> {
        self.inner.resolve_live_audience_playback(request)
    }

    fn query_provider_state(
        &self,
        request: RtcProviderQueryRequest,
    ) -> Result<RtcProviderQueryResult, RtcContractError> {
        self.run_with_timeout("query_provider_state", move |inner| {
            inner.query_provider_state(request)
        })
    }

    fn query_provider_state_with_context(
        &self,
        request: RtcProviderQueryRequest,
        context: Option<&RtcParticipantCredentialContext>,
    ) -> Result<RtcProviderQueryResult, RtcContractError> {
        let context = context.cloned();
        self.run_with_timeout("query_provider_state", move |inner| {
            inner.query_provider_state_with_context(request, context.as_ref())
        })
    }

    fn parse_provider_webhook(
        &self,
        request: RtcProviderWebhookParseRequest,
    ) -> Result<RtcProviderWebhookEvent, RtcContractError> {
        self.inner.parse_provider_webhook(request)
    }

    fn verify_provider_webhook_signature(
        &self,
        request: RtcProviderWebhookVerifyRequest,
    ) -> Result<(), RtcContractError> {
        self.inner.verify_provider_webhook_signature(request)
    }

    fn provider_health_snapshot(&self) -> ProviderHealthSnapshot {
        self.inner.provider_health_snapshot()
    }

    fn provider_health_snapshot_with_context(
        &self,
        context: Option<&RtcParticipantCredentialContext>,
    ) -> ProviderHealthSnapshot {
        self.inner.provider_health_snapshot_with_context(context)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdkwork_communication_rtc_service::{ProviderDomain, RtcProviderQueryKind};

    struct SlowQueryProvider {
        delay: Duration,
        panic_on_query: bool,
    }

    impl RtcProviderPort for SlowQueryProvider {
        fn descriptor(&self) -> ProviderPluginDescriptor {
            ProviderPluginDescriptor::new("rtc-slow", ProviderDomain::Rtc, "slow", "Slow RTC")
                .with_default_selected(true)
        }

        fn create_session(
            &self,
            request: RtcCreateMediaSessionRequest,
        ) -> Result<RtcSessionHandle, RtcContractError> {
            Ok(RtcSessionHandle {
                tenant_id: request.tenant_id,
                rtc_session_id: request.rtc_session_id.clone(),
                provider_session_id: format!("slow:{}", request.rtc_session_id),
                access_endpoint: Some("wss://rtc.slow.local/session".into()),
                region: request.region,
            })
        }

        fn close_session(
            &self,
            _tenant_id: &str,
            _rtc_session_id: &str,
        ) -> Result<bool, RtcContractError> {
            Ok(true)
        }

        fn issue_participant_credential(
            &self,
            tenant_id: &str,
            rtc_session_id: &str,
            participant_id: &str,
            _context: Option<&RtcParticipantCredentialContext>,
        ) -> Result<RtcParticipantCredential, RtcContractError> {
            Ok(RtcParticipantCredential {
                tenant_id: tenant_id.into(),
                rtc_session_id: rtc_session_id.into(),
                participant_id: participant_id.into(),
                credential: "slow-token".into(),
                expires_at: "2099-12-31T23:59:59.999Z".into(),
            })
        }

        fn refresh_participant_credential(
            &self,
            tenant_id: &str,
            rtc_session_id: &str,
            participant_id: &str,
            context: Option<&RtcParticipantCredentialContext>,
        ) -> Result<RtcParticipantCredential, RtcContractError> {
            self.issue_participant_credential(tenant_id, rtc_session_id, participant_id, context)
        }

        fn query_provider_state(
            &self,
            _request: RtcProviderQueryRequest,
        ) -> Result<RtcProviderQueryResult, RtcContractError> {
            if self.panic_on_query {
                panic!("provider panic simulation");
            }
            thread::sleep(self.delay);
            Err(RtcContractError::Unavailable("slow provider".into()))
        }

        fn export_recording_artifact(
            &self,
            _tenant_id: &str,
            _rtc_session_id: &str,
        ) -> Result<Option<RtcRecordingArtifact>, RtcContractError> {
            Ok(None)
        }

        fn provider_health_snapshot(&self) -> ProviderHealthSnapshot {
            ProviderHealthSnapshot {
                plugin_id: "rtc-slow".into(),
                status: "healthy".into(),
                checked_at: "2026-06-10T00:00:00.000Z".into(),
                details: Default::default(),
            }
        }
    }

    fn query_request() -> RtcProviderQueryRequest {
        RtcProviderQueryRequest {
            provider: "slow".into(),
            provider_profile_id: Some("profile-slow".into()),
            query_kind: RtcProviderQueryKind::RoomState,
            room_id: Some("room-slow".into()),
            rtc_session_id: Some("session-slow".into()),
            provider_session_id: Some("slow:session-slow".into()),
            cursor: None,
        }
    }

    #[test]
    fn provider_query_timeout_uses_bounded_pool_and_maps_panics() {
        let slow = Arc::new(SlowQueryProvider {
            delay: Duration::from_millis(120),
            panic_on_query: false,
        });
        let wrapped = TimeoutRtcProviderPort {
            inner: slow,
            timeout_ms: 20,
        };
        let error = wrapped
            .query_provider_state(query_request())
            .expect_err("slow provider call must time out");
        assert!(
            matches!(error, RtcContractError::Unavailable(message) if message.contains("timed out"))
        );

        let panicking = Arc::new(SlowQueryProvider {
            delay: Duration::from_millis(0),
            panic_on_query: true,
        });
        let wrapped = TimeoutRtcProviderPort {
            inner: panicking,
            timeout_ms: 1_000,
        };
        let error = wrapped
            .query_provider_state(query_request())
            .expect_err("provider panic must be mapped to an error");
        assert!(
            matches!(error, RtcContractError::Unavailable(message) if message.contains("panicked"))
        );
    }

    #[test]
    fn provider_pool_rejects_excess_pending_calls_without_spawning_threads() {
        let pool = ProviderCallPool::new(1, 1);
        let (release_sender, release_receiver) = mpsc::channel::<()>();
        let (started_sender, started_receiver) = mpsc::channel::<()>();
        assert!(pool.submit(Box::new(move || {
            let _ = started_sender.send(());
            let _ = release_receiver.recv();
        })));
        started_receiver
            .recv_timeout(Duration::from_secs(1))
            .expect("worker should start first job");
        assert!(pool.submit(Box::new(|| {})));
        assert!(
            !pool.submit(Box::new(|| {})),
            "queue beyond the bounded capacity must be rejected"
        );
        let _ = release_sender.send(());
    }

    #[test]
    fn local_provider_calls_do_not_require_worker_pool_submission() {
        let provider = Arc::new(SlowQueryProvider {
            delay: Duration::from_millis(0),
            panic_on_query: false,
        });
        let wrapped = TimeoutRtcProviderPort {
            inner: provider,
            timeout_ms: 1,
        };
        let session = wrapped
            .create_session(RtcCreateMediaSessionRequest {
                tenant_id: "1".into(),
                rtc_session_id: "session-fast".into(),
                media_mode: sdkwork_communication_rtc_service::RtcMediaSessionMode::Audio,
                room_id: Some("room-fast".into()),
                region: None,
            })
            .expect("local create_session should not wait for a remote worker");
        assert_eq!(session.provider_session_id, "slow:session-fast");
    }
}
