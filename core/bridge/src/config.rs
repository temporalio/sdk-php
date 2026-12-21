use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::Duration;
use temporalio_client::{ClientTlsOptions, ConnectionOptions, GrpcCompression, TlsOptions};
use temporalio_common::{
    protos::temporal::api::enums::v1::VersioningBehavior,
    telemetry::{OtelCollectorOptions, OtlpProtocol, metrics::TemporalMeter},
    worker::{WorkerDeploymentOptions, WorkerDeploymentVersion, WorkerTaskTypes},
};
use temporalio_sdk_core::{
    PollerBehavior, ResourceBasedSlotsOptions, ResourceBasedTunerConfig, ResourceSlotOptions,
    SlotKind, SlotSupplierOptions, TunerHolderOptions, Url, WorkerConfig, WorkerTuner,
    WorkerVersioningStrategy, WorkflowErrorType,
};
use tonic::transport::{Certificate, ClientTlsConfig, Identity, Uri};

const AUTOSCALING_MIN_POLLERS: usize = 1;
const AUTOSCALING_INITIAL_POLLERS: usize = 5;

pub fn parse<T: DeserializeOwned>(json: &[u8], what: &str) -> Result<T, String> {
    serde_json::from_slice(json).map_err(|e| format!("Invalid {what} JSON: {e}"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeJson {
    pub threads: NonZeroUsize,
    pub log: String,
    pub prometheus: Option<String>,
    pub otel: Option<OtelJson>,
    pub metric_prefix: Option<String>,
    pub global_tags: Option<HashMap<String, String>>,
    pub worker_heartbeat_interval_ms: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum OtelProtocol {
    Grpc,
    Http,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OtelJson {
    url: String,
    headers: Option<HashMap<String, String>>,
    metric_periodicity_ms: u64,
    protocol: OtelProtocol,
    use_seconds_for_durations: bool,
}

impl OtelJson {
    pub fn options(
        self,
        global_tags: Option<HashMap<String, String>>,
    ) -> Result<OtelCollectorOptions, String> {
        let url = Url::parse(&self.url).map_err(|e| format!("Invalid OpenTelemetry URL: {e}"))?;
        reject_grpcs(url.scheme())?;
        if matches!(self.protocol, OtelProtocol::Http)
            && let Some(headers) = &self.headers
        {
            for (name, value) in headers {
                tonic::codegen::http::HeaderName::from_bytes(name.as_bytes())
                    .map_err(|_| "Invalid OpenTelemetry header name".to_owned())?;
                tonic::codegen::http::HeaderValue::from_str(value)
                    .map_err(|_| "Invalid OpenTelemetry header value".to_owned())?;
            }
        }
        Ok(OtelCollectorOptions::builder()
            .url(url)
            .maybe_headers(self.headers)
            .metric_periodicity(Duration::from_millis(self.metric_periodicity_ms))
            .protocol(match self.protocol {
                OtelProtocol::Grpc => OtlpProtocol::Grpc,
                OtelProtocol::Http => OtlpProtocol::Http,
            })
            .use_seconds_for_durations(self.use_seconds_for_durations)
            .maybe_global_tags(global_tags)
            .build())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TlsJson {
    server_root_ca_cert: Option<String>,
    domain: Option<String>,
    client_cert: Option<String>,
    client_private_key: Option<String>,
}

fn client_identity(
    client_cert: Option<String>,
    client_private_key: Option<String>,
) -> Result<Option<(String, String)>, String> {
    match (client_cert, client_private_key) {
        (Some(cert), Some(key)) => Ok(Some((cert, key))),
        (None, None) => Ok(None),
        _ => Err("client_cert and client_private_key must be set together".into()),
    }
}

impl TlsJson {
    fn options(self) -> Result<TlsOptions, String> {
        let identity = client_identity(self.client_cert, self.client_private_key)?;
        Ok(TlsOptions::builder()
            .maybe_server_root_ca_cert(self.server_root_ca_cert.map(String::into_bytes))
            .maybe_domain(self.domain)
            .maybe_client_tls_options(identity.map(|(client_cert, client_private_key)| {
                ClientTlsOptions::builder()
                    .client_cert(client_cert.into_bytes())
                    .client_private_key(client_private_key.into_bytes())
                    .build()
            }))
            .build())
    }

    pub fn client_config(self) -> Result<(ClientTlsConfig, Option<Uri>), String> {
        let identity = client_identity(self.client_cert, self.client_private_key)?;
        let mut config = match self.server_root_ca_cert {
            Some(ca) => ClientTlsConfig::new().ca_certificate(Certificate::from_pem(ca)),
            None => ClientTlsConfig::new().with_native_roots(),
        };
        let mut origin = None;
        if let Some(domain) = self.domain {
            origin = Some(
                format!("https://{domain}")
                    .parse()
                    .map_err(|e| format!("Invalid TLS domain: {e}"))?,
            );
            config = config.domain_name(domain);
        }
        if let Some((cert, key)) = identity {
            config = config.identity(Identity::from_pem(cert, key));
        }
        Ok((config, origin))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Compression {
    Gzip,
    None,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectionJson {
    target_url: String,
    client_name: String,
    client_version: String,
    identity: String,
    api_key: Option<String>,
    tls: Option<TlsJson>,
    connect_timeout_ms: u64,
    grpc_compression: Compression,
}

pub(crate) fn validate_api_key(api_key: &str) -> Result<(), String> {
    tonic::metadata::AsciiMetadataValue::try_from(format!("Bearer {api_key}"))
        .map(|_| ())
        .map_err(|_| "Invalid API key".to_owned())
}

fn reject_grpcs(scheme: &str) -> Result<(), String> {
    if scheme.eq_ignore_ascii_case("grpcs") {
        return Err("Use https:// for a TLS connection".into());
    }
    Ok(())
}

pub(crate) fn require_https_for_tls(tls: bool, scheme: Option<&str>) -> Result<(), String> {
    if let Some(scheme) = scheme {
        reject_grpcs(scheme)?;
    }
    match (tls, scheme == Some("https")) {
        (true, false) => Err("TLS requires an HTTPS target".into()),
        (false, true) => Err("HTTPS requires a TLS configuration".into()),
        _ => Ok(()),
    }
}

impl ConnectionJson {
    pub fn options(
        self,
        metrics_meter: Option<TemporalMeter>,
    ) -> Result<ConnectionOptions, String> {
        let target = Url::parse(&self.target_url).map_err(|e| e.to_string())?;
        require_https_for_tls(self.tls.is_some(), Some(target.scheme()))?;
        if let Some(api_key) = self.api_key.as_deref() {
            validate_api_key(api_key)?;
        }
        Ok(ConnectionOptions::new(target)
            .client_name(self.client_name)
            .client_version(self.client_version)
            .identity(self.identity)
            .maybe_api_key(self.api_key)
            .maybe_tls_options(self.tls.map(TlsJson::options).transpose()?)
            .connect_timeout(Duration::from_millis(self.connect_timeout_ms))
            .maybe_metrics_meter(metrics_meter)
            .grpc_compression(match self.grpc_compression {
                Compression::Gzip => GrpcCompression::Gzip,
                Compression::None => GrpcCompression::None,
            })
            .build())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClientJson {
    pub target_url: String,
    pub tls: Option<TlsJson>,
    pub connect_timeout_ms: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "PascalCase")]
struct DeploymentVersionJson {
    deployment_name: String,
    build_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "PascalCase")]
struct DeploymentJson {
    use_versioning: bool,
    version: Option<DeploymentVersionJson>,
    default_versioning_behavior: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SlotsJson {
    min_slots: usize,
    max_slots: usize,
    ramp_throttle_ms: u64,
}

impl SlotsJson {
    fn options<SK: SlotKind>(&self) -> SlotSupplierOptions<SK> {
        SlotSupplierOptions::ResourceBased(ResourceSlotOptions::new(
            self.min_slots,
            self.max_slots,
            Duration::from_millis(self.ramp_throttle_ms),
        ))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TunerJson {
    target_memory_usage: f64,
    target_cpu_usage: f64,
    workflow_slots: SlotsJson,
    activity_slots: SlotsJson,
}

impl TunerJson {
    fn tuner(
        &self,
        local_activity_slots: usize,
    ) -> Result<Arc<dyn WorkerTuner + Send + Sync>, String> {
        let tuner = TunerHolderOptions::builder()
            .resource_based_config(ResourceBasedTunerConfig::Options(
                ResourceBasedSlotsOptions::builder()
                    .target_mem_usage(self.target_memory_usage)
                    .target_cpu_usage(self.target_cpu_usage)
                    .build(),
            ))
            .workflow_slot_options(self.workflow_slots.options())
            .activity_slot_options(self.activity_slots.options())
            .local_activity_slot_options(SlotSupplierOptions::FixedSize {
                slots: local_activity_slots,
            })
            .build_tuner_holder()
            .map_err(|e| e.to_string())?;
        Ok(Arc::new(tuner))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkerJson {
    namespace: String,
    task_queue: String,
    workflows: bool,
    local_activities: bool,
    remote_activities: bool,
    deployment: Option<DeploymentJson>,
    build_id: String,
    graceful_shutdown_period_ms: u64,
    max_worker_activities_per_second: Option<f64>,
    max_task_queue_activities_per_second: Option<f64>,
    max_cached_workflows: usize,
    max_outstanding_workflow_tasks: usize,
    max_outstanding_activities: usize,
    max_outstanding_local_activities: usize,
    max_concurrent_workflow_task_polls: usize,
    max_concurrent_activity_task_polls: usize,
    nonsticky_to_sticky_poll_ratio: f32,
    sticky_queue_schedule_to_start_timeout_ms: u64,
    nondeterminism_fails_workflow: bool,
    max_heartbeat_throttle_interval_ms: Option<u64>,
    disable_payload_error_limit: bool,
    poller_autoscaling: bool,
    tuner: Option<TunerJson>,
}

impl WorkerJson {
    pub fn parse_with_connection(json: &[u8]) -> Result<(String, ConnectionJson, Self), String> {
        let mut fields: Map<String, Value> = parse(json, "worker config")?;
        let connection = fields.remove("connection").unwrap_or_default();
        Ok((
            connection.to_string(),
            ConnectionJson::deserialize(connection)
                .map_err(|e| format!("Invalid connection config JSON: {e}"))?,
            Self::deserialize(Value::Object(fields))
                .map_err(|e| format!("Invalid worker config JSON: {e}"))?,
        ))
    }

    fn validate(&self) -> Result<(), String> {
        if self.remote_activities
            && let Some(rate) = self.max_worker_activities_per_second
            && rate.is_normal()
            && rate > 0.0
            && Duration::try_from_secs_f64(rate.recip())
                .ok()
                .and_then(|interval| interval.checked_mul(2))
                .and_then(|horizon| std::time::Instant::now().checked_add(horizon))
                .is_none()
        {
            return Err("Activity rate produces an unrepresentable interval".into());
        }
        if self.workflows {
            let capacity = self.max_cached_workflows;
            let buckets = capacity
                .checked_add(capacity / 7)
                .and_then(usize::checked_next_power_of_two);
            if buckets.is_none_or(|count| std::alloc::Layout::array::<[usize; 2]>(count).is_err()) {
                return Err("Workflow cache capacity is not addressable".into());
            }
        }
        let exceeds_limit = |slots: usize| slots > tokio::sync::Semaphore::MAX_PERMITS;
        if exceeds_limit(self.max_outstanding_local_activities)
            || (self.tuner.is_none()
                && (exceeds_limit(self.max_outstanding_workflow_tasks)
                    || exceeds_limit(self.max_outstanding_activities)))
        {
            return Err("Fixed slot count exceeds the semaphore limit".into());
        }
        let Some(tuner) = &self.tuner else {
            return Ok(());
        };
        if !(0.0..=1.0).contains(&tuner.target_memory_usage)
            || !(0.0..=1.0).contains(&tuner.target_cpu_usage)
        {
            return Err("Resource usage targets must be between 0 and 1".into());
        }
        for (enabled, slots) in [
            (self.workflows, &tuner.workflow_slots),
            (self.remote_activities, &tuner.activity_slots),
        ] {
            if enabled && (slots.max_slots == 0 || slots.min_slots > slots.max_slots) {
                return Err("Invalid resource-based slot bounds".into());
            }
        }
        if self.remote_activities
            && tuner.activity_slots.min_slots == 0
            && (tuner.target_memory_usage == 0.0 || tuner.target_cpu_usage == 0.0)
        {
            return Err(
                "Remote activities require positive resource targets or a minimum slot".into(),
            );
        }
        if self.local_activities && self.max_outstanding_local_activities == 0 {
            return Err("Local activities require at least one slot".into());
        }
        Ok(())
    }

    pub fn worker_config(&self) -> Result<WorkerConfig, String> {
        self.validate()?;
        let fixed_slots = self.tuner.is_none();
        WorkerConfig::builder()
            .namespace(self.namespace.as_str())
            .task_queue(self.task_queue.as_str())
            .versioning_strategy(self.versioning_strategy()?)
            .max_cached_workflows(self.max_cached_workflows)
            .maybe_max_outstanding_workflow_tasks(
                fixed_slots.then_some(self.max_outstanding_workflow_tasks),
            )
            .maybe_max_outstanding_activities(
                fixed_slots.then_some(self.max_outstanding_activities),
            )
            .maybe_max_outstanding_local_activities(
                fixed_slots.then_some(self.max_outstanding_local_activities),
            )
            .maybe_tuner(
                self.tuner
                    .as_ref()
                    .map(|tuner| tuner.tuner(self.max_outstanding_local_activities))
                    .transpose()?,
            )
            .workflow_task_poller_behavior(
                self.poller_behavior(self.max_concurrent_workflow_task_polls),
            )
            .activity_task_poller_behavior(
                self.poller_behavior(self.max_concurrent_activity_task_polls),
            )
            .maybe_max_heartbeat_throttle_interval(
                self.max_heartbeat_throttle_interval_ms
                    .map(Duration::from_millis),
            )
            .nonsticky_to_sticky_poll_ratio(self.nonsticky_to_sticky_poll_ratio)
            .sticky_queue_schedule_to_start_timeout(Duration::from_millis(
                self.sticky_queue_schedule_to_start_timeout_ms,
            ))
            .graceful_shutdown_period(Duration::from_millis(self.graceful_shutdown_period_ms))
            .maybe_max_worker_activities_per_second(self.max_worker_activities_per_second)
            .maybe_max_task_queue_activities_per_second(self.max_task_queue_activities_per_second)
            .workflow_failure_errors(if self.nondeterminism_fails_workflow {
                HashSet::from([WorkflowErrorType::Nondeterminism])
            } else {
                HashSet::new()
            })
            .disable_payload_error_limit(self.disable_payload_error_limit)
            .task_types(WorkerTaskTypes {
                enable_workflows: self.workflows,
                enable_local_activities: self.local_activities,
                enable_remote_activities: self.remote_activities,
                enable_nexus: false,
            })
            .build()
    }

    fn poller_behavior(&self, maximum: usize) -> PollerBehavior {
        if self.poller_autoscaling {
            PollerBehavior::Autoscaling {
                minimum: AUTOSCALING_MIN_POLLERS,
                maximum,
                initial: maximum.min(AUTOSCALING_INITIAL_POLLERS),
            }
        } else {
            PollerBehavior::SimpleMaximum(maximum)
        }
    }

    fn versioning_strategy(&self) -> Result<WorkerVersioningStrategy, String> {
        if let Some(deployment) = &self.deployment
            && deployment.version.is_none()
            && (deployment.use_versioning || deployment.default_versioning_behavior != 0)
        {
            return Err("Deployment version is required for versioning".into());
        }
        let Some((deployment, version)) = self
            .deployment
            .as_ref()
            .and_then(|d| d.version.as_ref().map(|v| (d, v)))
        else {
            return Ok(WorkerVersioningStrategy::None {
                build_id: self.build_id.clone(),
            });
        };
        let default_versioning_behavior =
            match VersioningBehavior::try_from(deployment.default_versioning_behavior)
                .map_err(|e| e.to_string())?
            {
                VersioningBehavior::Unspecified => None,
                behavior => Some(behavior.into()),
            };
        Ok(WorkerVersioningStrategy::WorkerDeploymentBased(
            WorkerDeploymentOptions::new(
                WorkerDeploymentVersion::builder()
                    .deployment_name(version.deployment_name.clone())
                    .build_id(version.build_id.clone())
                    .build(),
            )
            .use_worker_versioning(deployment.use_versioning)
            .maybe_default_versioning_behavior(default_versioning_behavior)
            .build(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Checked, worker_json};
    use serde_json::{Value, json};

    fn worker() -> Value {
        worker_json("http://127.0.0.1:7233")
    }

    fn without(mut json: Value, key: &str) -> Value {
        if let Some(fields) = json.as_object_mut() {
            fields.remove(key);
        }
        json
    }

    fn parse_worker(json: &Value) -> Result<(ConnectionJson, WorkerJson), String> {
        WorkerJson::parse_with_connection(json.to_string().as_bytes())
            .map(|(_, connection, worker)| (connection, worker))
    }

    fn parse_error(json: &Value) -> String {
        parse_worker(json).err().unwrap_or_default()
    }

    fn worker_config(json: &Value) -> Result<WorkerConfig, String> {
        parse_worker(json)?.1.worker_config()
    }

    #[test]
    fn workers_with_the_same_connection_share_the_connection_key() -> Checked {
        let first = worker();
        let mut second = worker();
        second["task_queue"] = json!("another-queue");
        let mut other = worker();
        other["connection"]["identity"] = json!("2@host");

        let key = |json: &Value| {
            WorkerJson::parse_with_connection(json.to_string().as_bytes()).map(|parsed| parsed.0)
        };

        assert_eq!(key(&first)?, key(&second)?);
        assert_ne!(key(&first)?, key(&other)?);
        Ok(())
    }

    fn tls(client_cert: Option<&str>, client_private_key: Option<&str>) -> TlsJson {
        TlsJson {
            server_root_ca_cert: None,
            domain: None,
            client_cert: client_cert.map(str::to_owned),
            client_private_key: client_private_key.map(str::to_owned),
        }
    }

    #[test]
    fn worker_config_maps_every_key() -> Checked {
        let config = worker_config(&worker())?;
        assert_eq!(config.namespace, "default");
        assert_eq!(config.task_queue, "q");
        assert_eq!(config.max_cached_workflows, 10000);
        assert_eq!(config.max_outstanding_workflow_tasks, Some(100));
        assert_eq!(config.nonsticky_to_sticky_poll_ratio, 0.5);
        assert_eq!(
            config.sticky_queue_schedule_to_start_timeout,
            Duration::from_millis(5000)
        );
        assert_eq!(
            config.graceful_shutdown_period,
            Some(Duration::from_millis(1500))
        );
        assert_eq!(config.max_worker_activities_per_second, Some(2.5));
        assert_eq!(config.max_task_queue_activities_per_second, None);
        assert!(config.workflow_failure_errors.is_empty());
        assert!(!config.disable_payload_error_limit);
        assert!(matches!(
            config.workflow_task_poller_behavior,
            Some(PollerBehavior::SimpleMaximum(8))
        ));
        assert!(matches!(
            config.versioning_strategy,
            WorkerVersioningStrategy::None { .. }
        ));
        assert!(config.task_types.enable_workflows);
        assert!(config.task_types.enable_local_activities);
        assert!(!config.task_types.enable_remote_activities);
        Ok(())
    }

    #[test]
    fn worker_config_maps_autoscaling_heartbeat_throttle_and_nondeterminism() -> Checked {
        let mut json = worker();
        json["poller_autoscaling"] = json!(true);
        json["max_heartbeat_throttle_interval_ms"] = json!(60000);
        json["nondeterminism_fails_workflow"] = json!(true);
        json["disable_payload_error_limit"] = json!(true);

        let config = worker_config(&json)?;
        assert!(config.disable_payload_error_limit);

        assert!(matches!(
            config.workflow_task_poller_behavior,
            Some(PollerBehavior::Autoscaling {
                minimum: 1,
                maximum: 8,
                initial: 5
            })
        ));
        assert!(matches!(
            config.activity_task_poller_behavior,
            Some(PollerBehavior::Autoscaling {
                minimum: 1,
                maximum: 1,
                initial: 1
            })
        ));
        assert_eq!(
            config.max_heartbeat_throttle_interval,
            Duration::from_secs(60)
        );
        assert_eq!(
            config.workflow_failure_errors,
            HashSet::from([WorkflowErrorType::Nondeterminism])
        );
        Ok(())
    }

    #[test]
    fn worker_config_builds_a_resource_based_tuner_instead_of_fixed_slots() -> Checked {
        let mut json = worker();
        json["tuner"] = json!({
            "target_memory_usage": 0.8,
            "target_cpu_usage": 0.9,
            "workflow_slots": {"min_slots": 5, "max_slots": 500, "ramp_throttle_ms": 0},
            "activity_slots": {"min_slots": 1, "max_slots": 4, "ramp_throttle_ms": 50},
        });

        let config = worker_config(&json)?;

        assert_eq!(
            (
                config.max_outstanding_workflow_tasks,
                config.max_outstanding_activities,
                config.max_outstanding_local_activities
            ),
            (None, None, None)
        );
        let tuner = config.tuner.ok_or("no tuner")?;
        assert_eq!(
            tuner.workflow_task_slot_supplier().slot_supplier_kind(),
            "ResourceBased"
        );
        assert_eq!(
            tuner.activity_task_slot_supplier().slot_supplier_kind(),
            "ResourceBased"
        );
        let local_activities = tuner.local_activity_slot_supplier();
        assert_eq!(local_activities.slot_supplier_kind(), "Fixed");
        assert_eq!(local_activities.available_slots(), Some(1));
        Ok(())
    }

    #[test]
    fn worker_config_rejects_missing_unknown_and_mistyped_keys() {
        assert!(parse_error(&without(worker(), "task_queue")).contains("task_queue"));

        let mut missing = worker();
        missing["connection"] = without(missing["connection"].take(), "client_name");
        assert!(parse_error(&missing).contains("client_name"));

        let mut unknown = worker();
        unknown["max_cached_workflow"] = json!(1);
        assert!(parse_error(&unknown).contains("max_cached_workflow"));

        let mut mistyped = worker();
        mistyped["max_cached_workflows"] = json!("10");
        assert!(parse_worker(&mistyped).is_err());

        let mut compression = worker();
        compression["connection"]["grpc_compression"] = json!("zstd");
        assert!(parse_error(&compression).contains("zstd"));
    }

    #[test]
    fn worker_config_reads_deployment() -> Checked {
        let mut json = worker();
        json["deployment"] = json!({
            "UseVersioning": true,
            "Version": {"DeploymentName": "app", "BuildId": "b1"},
            "DefaultVersioningBehavior": 2,
        });
        let auto_upgrade = Some(VersioningBehavior::AutoUpgrade.into());
        assert!(matches!(
            worker_config(&json)?.versioning_strategy,
            WorkerVersioningStrategy::WorkerDeploymentBased(options)
                if options.use_worker_versioning
                    && options.version.deployment_name == "app"
                    && options.version.build_id == "b1"
                    && options.default_versioning_behavior == auto_upgrade
        ));

        json["deployment"]["DefaultVersioningBehavior"] = json!(0);
        assert!(matches!(
            worker_config(&json)?.versioning_strategy,
            WorkerVersioningStrategy::WorkerDeploymentBased(options)
                if options.default_versioning_behavior.is_none()
        ));

        json["deployment"]["DefaultVersioningBehavior"] = json!(99);
        assert!(worker_config(&json).is_err());

        let required = Err("Deployment version is required for versioning".to_owned());
        json["deployment"] =
            json!({"UseVersioning": true, "Version": null, "DefaultVersioningBehavior": 0});
        assert_eq!(worker_config(&json).map(|_| ()), required);
        json["deployment"] =
            json!({"UseVersioning": false, "Version": null, "DefaultVersioningBehavior": 2});
        assert_eq!(worker_config(&json).map(|_| ()), required);
        json["deployment"] =
            json!({"UseVersioning": false, "Version": null, "DefaultVersioningBehavior": 0});
        assert!(matches!(
            worker_config(&json)?.versioning_strategy,
            WorkerVersioningStrategy::None { .. }
        ));
        Ok(())
    }

    #[test]
    fn replayer_config_is_the_worker_part_without_connection() -> Checked {
        let json = without(worker(), "connection");
        let config: WorkerJson = parse(json.to_string().as_bytes(), "worker config")?;
        assert_eq!(config.worker_config()?.task_queue, "q");
        assert!(parse::<WorkerJson>(worker().to_string().as_bytes(), "worker config").is_err());
        assert!(parse_error(&json).contains("connection"));
        Ok(())
    }

    #[test]
    fn client_cert_and_key_must_be_set_together() -> Checked {
        let error = Some("client_cert and client_private_key must be set together".to_owned());
        for (cert, key) in [(Some("cert"), None), (None, Some("key"))] {
            assert_eq!(tls(cert, key).options().err(), error);
            assert_eq!(tls(cert, key).client_config().err(), error);
        }
        assert!(tls(None, None).options()?.client_tls_options.is_none());
        assert!(
            tls(Some("cert"), Some("key"))
                .options()?
                .client_tls_options
                .is_some()
        );
        assert!(tls(None, None).client_config().is_ok());
        assert!(tls(Some("cert"), Some("key")).client_config().is_ok());
        Ok(())
    }

    #[test]
    fn client_tls_config_reads_the_ca_and_the_domain() -> Checked {
        let with_domain = |domain: &str| TlsJson {
            server_root_ca_cert: Some("ca".into()),
            domain: Some(domain.into()),
            ..tls(Some("cert"), Some("key"))
        };

        let (_, origin) = with_domain("example.com").client_config()?;

        assert_eq!(
            origin.map(|o| o.to_string()).as_deref(),
            Some("https://example.com/")
        );
        assert!(
            with_domain("bad domain")
                .client_config()
                .err()
                .is_some_and(|e| e.starts_with("Invalid TLS domain: "))
        );
        Ok(())
    }

    #[test]
    fn connection_options_read_tls_timeout_and_compression() -> Checked {
        let mut json = worker_json("https://127.0.0.1:7233");
        json["connection"]["tls"] = json!({
            "server_root_ca_cert": null,
            "domain": "example.com",
            "client_cert": null,
            "client_private_key": null,
        });
        json["connection"]["grpc_compression"] = json!("none");
        let options = parse_worker(&json)?.0.options(None)?;
        assert_eq!(options.connect_timeout, Some(Duration::from_secs(10)));
        assert_eq!(options.grpc_compression, GrpcCompression::None);
        assert_eq!(
            options.tls_options.and_then(|tls| tls.domain).as_deref(),
            Some("example.com")
        );
        Ok(())
    }

    #[test]
    fn tls_needs_an_https_target_and_api_keys_must_be_valid_headers() -> Checked {
        let mut json = worker();
        json["connection"]["tls"] = json!({
            "server_root_ca_cert": null,
            "domain": null,
            "client_cert": null,
            "client_private_key": null,
        });
        let error = parse_worker(&json)?.0.options(None).err();
        assert_eq!(error.as_deref(), Some("TLS requires an HTTPS target"));

        for api_key in ["line\nbreak", "carriage\rreturn", "nul\0"] {
            let mut json = worker();
            json["connection"]["api_key"] = api_key.into();
            let error = parse_worker(&json)?.0.options(None).err();
            assert_eq!(error.as_deref(), Some("Invalid API key"));
        }
        let mut json = worker();
        json["connection"]["api_key"] = "valid".into();
        assert!(parse_worker(&json)?.0.options(None).is_ok());

        let grpcs = worker_json("grpcs://127.0.0.1:7233");
        let error = parse_worker(&grpcs)?.0.options(None).err();
        assert_eq!(error.as_deref(), Some("Use https:// for a TLS connection"));

        let https_without_tls = worker_json("https://127.0.0.1:7233");
        let error = parse_worker(&https_without_tls)?.0.options(None).err();
        assert_eq!(error.as_deref(), Some("HTTPS requires a TLS configuration"));
        Ok(())
    }

    #[test]
    fn worker_config_rejects_values_that_would_break_core() {
        let mut json = worker();
        json["remote_activities"] = true.into();
        json["max_worker_activities_per_second"] = 1e-100.into();
        assert_eq!(
            worker_config(&json).map(|_| ()),
            Err("Activity rate produces an unrepresentable interval".to_owned())
        );
        json["max_worker_activities_per_second"] = 0.5.into();
        assert!(worker_config(&json).is_ok());

        let mut json = worker();
        json["workflows"] = true.into();
        json["max_cached_workflows"] = usize::MAX.into();
        assert_eq!(
            worker_config(&json).map(|_| ()),
            Err("Workflow cache capacity is not addressable".to_owned())
        );
        #[cfg(target_pointer_width = "64")]
        {
            json["max_cached_workflows"] = (1usize << 58).into();
            assert_eq!(
                worker_config(&json).map(|_| ()),
                Err("Workflow cache capacity is not addressable".to_owned())
            );
        }
        json["max_cached_workflows"] = 10_000.into();
        assert!(worker_config(&json).is_ok());

        let tuned = |workflow_slots: Value, local_slots: usize| {
            let mut json = worker();
            json["workflows"] = true.into();
            json["local_activities"] = true.into();
            json["max_outstanding_local_activities"] = local_slots.into();
            json["tuner"] = json!({
                "target_memory_usage": 0.8,
                "target_cpu_usage": 0.9,
                "workflow_slots": workflow_slots,
                "activity_slots": {"min_slots": 1, "max_slots": 4, "ramp_throttle_ms": 0},
            });
            worker_config(&json).map(|_| ())
        };
        let slots = |min: usize, max: usize| json!({"min_slots": min, "max_slots": max, "ramp_throttle_ms": 0});
        let bounds = Err("Invalid resource-based slot bounds".to_owned());
        assert_eq!(tuned(slots(5, 1), 1), bounds);
        assert_eq!(tuned(slots(0, 0), 1), bounds);
        assert_eq!(
            tuned(slots(1, 5), 0),
            Err("Local activities require at least one slot".to_owned())
        );
        assert_eq!(
            tuned(slots(1, 5), tokio::sync::Semaphore::MAX_PERMITS + 1),
            Err("Fixed slot count exceeds the semaphore limit".to_owned())
        );
        assert_eq!(tuned(slots(1, 5), 1), Ok(()));

        let activity_tuner = |remote: bool, memory: f64, cpu: f64, min_slots: usize| {
            let mut json = worker();
            json["remote_activities"] = remote.into();
            json["tuner"] = json!({
                "target_memory_usage": memory,
                "target_cpu_usage": cpu,
                "workflow_slots": {"min_slots": 1, "max_slots": 4, "ramp_throttle_ms": 0},
                "activity_slots": {"min_slots": min_slots, "max_slots": 100, "ramp_throttle_ms": 50},
            });
            worker_config(&json).map(|_| ())
        };
        let starved =
            Err("Remote activities require positive resource targets or a minimum slot".to_owned());
        assert_eq!(activity_tuner(true, 0.0, 0.8, 0), starved);
        assert_eq!(activity_tuner(true, 0.8, 0.0, 0), starved);
        assert_eq!(activity_tuner(true, 0.0, 0.8, 1), Ok(()));
        assert_eq!(activity_tuner(true, 0.8, 0.0, 1), Ok(()));
        assert_eq!(activity_tuner(true, 0.8, 0.8, 0), Ok(()));
        assert_eq!(activity_tuner(false, 0.0, 0.0, 0), Ok(()));

        for (memory, cpu) in [(-0.1, 0.5), (0.5, 1.1), (80.0, 0.5)] {
            let mut json = worker();
            json["tuner"] = json!({
                "target_memory_usage": memory,
                "target_cpu_usage": cpu,
                "workflow_slots": {"min_slots": 1, "max_slots": 4, "ramp_throttle_ms": 0},
                "activity_slots": {"min_slots": 1, "max_slots": 4, "ramp_throttle_ms": 0},
            });
            assert_eq!(
                worker_config(&json).map(|_| ()),
                Err("Resource usage targets must be between 0 and 1".to_owned())
            );
        }
    }

    #[test]
    fn runtime_config_needs_threads() -> Checked {
        let runtime: RuntimeJson = parse(br#"{"threads":2,"log":"off"}"#, "runtime")?;
        assert_eq!(runtime.threads.get(), 2);
        assert!(parse::<RuntimeJson>(br#"{"log":"info"}"#, "runtime").is_err());
        assert!(parse::<RuntimeJson>(br#"{"threads":"2","log":"off"}"#, "runtime").is_err());
        Ok(())
    }
}
