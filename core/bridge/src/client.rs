use crate::config::{ClientJson, parse, require_https_for_tls};
use crate::ffi::{KIND_RPC_RESULT, bytes, construct, guard, object, release, required};
use crate::queue::Queue;
use crate::runtime::TpbRuntime;
use base64::{Engine, prelude::BASE64_STANDARD};
use hyper_util::rt::TokioIo;
use prost::Message;
use prost::bytes::{Buf, BufMut};
use std::ffi::c_char;
use std::{
    collections::HashMap,
    future::Future,
    io,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use temporalio_client::ClientKeepAliveOptions;
use temporalio_common::protos::temporal::api::workflowservice::v1::GetWorkflowExecutionHistoryRequest;
use tokio::{net::UnixStream, sync::watch, time::Instant};
use tonic::{
    Code, Request, Status, TimeoutExpired,
    client::Grpc,
    codec::{Codec, DecodeBuf, Decoder, EncodeBuf, Encoder},
    codegen::http::uri::PathAndQuery,
    metadata::{AsciiMetadataKey, AsciiMetadataValue, BinaryMetadataKey, BinaryMetadataValue},
    transport::{Channel, Endpoint, Uri},
};
use tower::{Service, service_fn};

const MAX_GRPC_TIMEOUT: Duration = Duration::from_secs(99_999_999 * 60 * 60);
const OTHER_CALL_TIMEOUT: Duration = Duration::from_secs(30);
const LONG_POLL_TIMEOUT: Duration = Duration::from_secs(70);
const WORKFLOW_SERVICE: &str = "/temporal.api.workflowservice.v1.WorkflowService/";
const ALWAYS_LONG_POLL_METHODS: [&str; 3] = [
    "UpdateWorkflowExecution",
    "ExecuteMultiOperation",
    "PollWorkflowExecutionTimeSkipping",
];
const CHANNEL_CLOSED: &str = "Channel is closed";
const TRANSPORT_HEADERS: usize = 3;
const DEFAULT_MAX_INCOMING_GRPC_BYTES: usize = 128 * 1024 * 1024;

fn max_incoming_grpc_bytes() -> usize {
    static MAX: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *MAX.get_or_init(|| {
        std::env::var("TEMPORAL_MAX_INCOMING_GRPC_BYTES")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(DEFAULT_MAX_INCOMING_GRPC_BYTES)
    })
}

pub struct TpbClient {
    target: Target,
    channel: Arc<Mutex<Channel>>,
    queue: Arc<Queue>,
    open: watch::Sender<()>,
}

impl TpbClient {
    fn push(&self, tag: u64, (grpc_code, data): (i32, Vec<u8>)) {
        self.queue.push(tag, KIND_RPC_RESULT, grpc_code, data)
    }

    fn push_panic(&self, tag: u64) -> impl FnOnce(String) + '_ {
        move |message| self.push(tag, internal_error(message))
    }

    fn spawn(
        &self,
        tag: u64,
        task: impl Future<Output = Result<Vec<u8>, Status>> + Send + 'static,
    ) {
        let mut open = self.open.subscribe();
        self.queue
            .spawn(tag, KIND_RPC_RESULT, internal_error, async move {
                grpc_result(tokio::select! {
                    biased;
                    _ = open.changed() => Err(Status::cancelled(CHANNEL_CLOSED)),
                    result = task => result,
                })
            });
    }
}

#[derive(Clone, Copy)]
struct RawCodec;

impl Codec for RawCodec {
    type Encode = Vec<u8>;
    type Decode = Vec<u8>;
    type Encoder = RawCodec;
    type Decoder = RawCodec;

    fn encoder(&mut self) -> Self::Encoder {
        RawCodec
    }

    fn decoder(&mut self) -> Self::Decoder {
        RawCodec
    }
}

impl Encoder for RawCodec {
    type Item = Vec<u8>;
    type Error = Status;

    fn encode(&mut self, item: Vec<u8>, dst: &mut EncodeBuf<'_>) -> Result<(), Status> {
        dst.put_slice(&item);
        Ok(())
    }
}

impl Decoder for RawCodec {
    type Item = Vec<u8>;
    type Error = Status;

    fn decode(&mut self, src: &mut DecodeBuf<'_>) -> Result<Option<Vec<u8>>, Status> {
        let mut bytes = Vec::with_capacity(src.remaining());
        bytes.put(src);
        Ok(Some(bytes))
    }
}

#[derive(Clone)]
struct Target {
    endpoint: Endpoint,
    socket: Option<Arc<str>>,
}

impl Target {
    fn connect_lazy(&self) -> Channel {
        match &self.socket {
            None => self.endpoint.connect_lazy(),
            Some(path) => self
                .endpoint
                .connect_with_connector_lazy(unix_socket(path.clone())),
        }
    }

    async fn connect(self) -> Result<Channel, tonic::transport::Error> {
        match self.socket {
            None => self.endpoint.connect().await,
            Some(path) => {
                self.endpoint
                    .connect_with_connector(unix_socket(path))
                    .await
            }
        }
    }
}

fn unix_socket(
    path: Arc<str>,
) -> impl Service<
    Uri,
    Response = TokioIo<UnixStream>,
    Error = io::Error,
    Future = impl Future<Output = io::Result<TokioIo<UnixStream>>> + Send,
> + Send
+ 'static {
    service_fn(move |_: Uri| {
        let path = path.clone();
        async move { UnixStream::connect(&*path).await.map(TokioIo::new) }
    })
}

fn grpc_target(target_url: &str) -> (String, Option<Arc<str>>) {
    let Some((scheme, target)) = target_url.split_once("://") else {
        return (target_url.to_owned(), None);
    };
    let authority = target.split(['/', '?', '#']).next().unwrap_or_default();
    if let Some((_, port)) = authority.split_once(':')
        && !port.is_empty()
        && port.bytes().all(|b| b.is_ascii_digit())
    {
        return (target_url.to_owned(), None);
    }
    if let Some(path) = target.strip_prefix("unix:") {
        let path = path.strip_prefix("//").unwrap_or(path);
        return (format!("{scheme}://localhost"), Some(path.into()));
    }
    let authority = match target.split_once(':') {
        Some(("dns", name)) => name.strip_prefix("//").map_or(name, |name| {
            name.split_once('/').map_or(name, |(_, name)| name)
        }),
        Some(("ipv4" | "ipv6", address)) => address,
        _ => target,
    };
    (format!("{scheme}://{authority}"), None)
}

fn target(config: ClientJson) -> Result<Target, String> {
    let (uri, socket) = grpc_target(&config.target_url);
    let keep_alive = ClientKeepAliveOptions::default();
    let connect_timeout = Duration::from_millis(config.connect_timeout_ms);
    let endpoint = Endpoint::from_shared(uri)
        .map_err(|e| e.to_string())?
        .connect_timeout(connect_timeout)
        .keep_alive_while_idle(true)
        .http2_keep_alive_interval(keep_alive.interval)
        .keep_alive_timeout(keep_alive.timeout);
    let authority = endpoint
        .uri()
        .authority()
        .ok_or("Missing gRPC target authority")?;
    let host_port = authority.as_str().rsplit('@').next().unwrap_or_default();
    if authority.host().is_empty() || (host_port != authority.host() && authority.port().is_none())
    {
        return Err("Invalid gRPC target authority".into());
    }
    require_https_for_tls(config.tls.is_some(), endpoint.uri().scheme_str())?;
    let Some(tls) = config.tls else {
        return Ok(Target { endpoint, socket });
    };
    let (mut tls, origin) = tls.client_config()?;
    if origin.is_none()
        && let Some(ip) = endpoint
            .uri()
            .host()
            .and_then(|host| host.strip_prefix('[')?.strip_suffix(']'))
        && ip.parse::<std::net::Ipv6Addr>().is_ok()
    {
        tls = tls.domain_name(ip);
    }
    let endpoint = match origin {
        Some(origin) => endpoint.origin(origin),
        None => endpoint,
    };
    let endpoint = endpoint
        .tls_config(tls.timeout(connect_timeout))
        .map_err(|e| e.to_string())?;
    Ok(Target { endpoint, socket })
}

fn new_client(rt: &TpbRuntime, config: &[u8]) -> Result<TpbClient, String> {
    let target = target(parse(config, "client config")?)?;
    let channel = {
        let _guard = rt.queue.handle.enter();
        target.connect_lazy()
    };
    Ok(TpbClient {
        target,
        channel: Arc::new(Mutex::new(channel)),
        queue: rt.queue.clone(),
        open: watch::Sender::new(()),
    })
}

fn is_long_poll(path: &PathAndQuery, body: &[u8]) -> bool {
    let Some(method) = path.path().strip_prefix(WORKFLOW_SERVICE) else {
        return false;
    };
    if method == "GetWorkflowExecutionHistory" {
        return GetWorkflowExecutionHistoryRequest::decode(body).is_ok_and(|r| r.wait_new_event);
    }
    ALWAYS_LONG_POLL_METHODS.contains(&method)
}

fn timeout(timeout_ms: u64, path: &PathAndQuery, body: &[u8]) -> Duration {
    if timeout_ms > 0 {
        return Duration::from_millis(timeout_ms).min(MAX_GRPC_TIMEOUT);
    }
    if is_long_poll(path, body) {
        return LONG_POLL_TIMEOUT;
    }
    OTHER_CALL_TIMEOUT
}

fn request(body: Vec<u8>, metadata: &[u8], timeout: Duration) -> Result<Request<Vec<u8>>, Status> {
    let mut request = Request::new(body);
    request.set_timeout(timeout);
    if metadata.is_empty() {
        return Ok(request);
    }
    let metadata: HashMap<String, Vec<String>> =
        parse(metadata, "metadata").map_err(Status::invalid_argument)?;
    let invalid =
        |e: &dyn std::fmt::Display| Status::invalid_argument(format!("Invalid metadata: {e}"));
    let names = metadata
        .values()
        .filter(|values| !values.is_empty())
        .count();
    let mut headers = std::mem::take(request.metadata_mut()).into_headers();
    headers
        .try_reserve(names + TRANSPORT_HEADERS)
        .map_err(|e| invalid(&e))?;
    *request.metadata_mut() = tonic::metadata::MetadataMap::from_headers(headers);
    for (mut key, values) in metadata {
        if values.is_empty() {
            continue;
        }
        key.make_ascii_lowercase();
        if key.ends_with("-bin") {
            let name = BinaryMetadataKey::from_bytes(key.as_bytes()).map_err(|e| invalid(&e))?;
            for value in values {
                let value = BASE64_STANDARD.decode(value).map_err(|e| invalid(&e))?;
                request
                    .metadata_mut()
                    .append_bin(&name, BinaryMetadataValue::from_bytes(&value));
            }
        } else {
            let name = AsciiMetadataKey::from_bytes(key.as_bytes()).map_err(|e| invalid(&e))?;
            for value in values {
                let value = AsciiMetadataValue::try_from(value).map_err(|e| invalid(&e))?;
                request.metadata_mut().append(&name, value);
            }
        }
    }
    Ok(request)
}

fn remaining(deadline: Instant) -> Result<Duration, Status> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|remaining| !remaining.is_zero())
        .ok_or_else(|| Status::deadline_exceeded(DEADLINE_EXCEEDED))
}

async fn call(
    channel: Channel,
    path: PathAndQuery,
    mut request: Request<Vec<u8>>,
    deadline: Instant,
) -> Result<Vec<u8>, Status> {
    let mut grpc = Grpc::new(channel).max_decoding_message_size(max_incoming_grpc_bytes());
    grpc.ready()
        .await
        .map_err(|e| Status::unavailable(e.to_string()))?;
    request.set_timeout(remaining(deadline)?);
    Ok(grpc.unary(request, path, RawCodec).await?.into_inner())
}

const CONNECTION_TIMEOUT: &str = "Connection timeout expired";

pub(crate) async fn before<T, E>(
    deadline: Instant,
    future: impl Future<Output = Result<T, E>>,
) -> Option<Result<T, E>> {
    if deadline <= Instant::now() {
        return None;
    }
    let result = tokio::time::timeout_at(deadline, future).await.ok()?;
    (result.is_err() || Instant::now() < deadline).then_some(result)
}

async fn connect(target: Target, deadline: Instant) -> Result<Channel, Status> {
    before(deadline, target.connect())
        .await
        .ok_or_else(|| Status::deadline_exceeded(CONNECTION_TIMEOUT))?
        .map_err(|e| {
            let status = Status::from_error(e.into());
            if timed_out(&status, Instant::now() >= deadline) {
                return Status::deadline_exceeded(CONNECTION_TIMEOUT);
            }
            status
        })
}

const DEADLINE_EXCEEDED: &str = "Deadline Exceeded";

async fn with_deadline(
    call: impl Future<Output = Result<Vec<u8>, Status>>,
    deadline: Instant,
) -> Result<Vec<u8>, Status> {
    before(deadline, call)
        .await
        .ok_or_else(|| Status::deadline_exceeded(DEADLINE_EXCEEDED))?
        .map_err(|status| client_status(status, Instant::now() >= deadline))
}

fn client_status(status: Status, expired: bool) -> Status {
    if timed_out(&status, expired) {
        return Status::deadline_exceeded(DEADLINE_EXCEEDED);
    }
    match (status.code(), std::error::Error::source(&status)) {
        (Code::Cancelled, Some(_)) if expired => Status::deadline_exceeded(DEADLINE_EXCEEDED),
        (Code::Cancelled | Code::Unknown, Some(_)) => Status::unavailable(status.message()),
        _ => status,
    }
}

fn timed_out(status: &Status, expired: bool) -> bool {
    let mut source = std::error::Error::source(status);
    while let Some(error) = source {
        let io_timeout = error
            .downcast_ref::<io::Error>()
            .is_some_and(|e| e.kind() == io::ErrorKind::TimedOut);
        if error.is::<TimeoutExpired>() || (expired && io_timeout) {
            return true;
        }
        source = error.source();
    }
    false
}

fn status_bytes(status: &Status) -> Vec<u8> {
    let message = status.message().as_bytes();
    let mut bytes = Vec::with_capacity(4 + message.len() + status.details().len());
    bytes.extend_from_slice(&(message.len() as u32).to_le_bytes());
    bytes.extend_from_slice(message);
    bytes.extend_from_slice(status.details());
    bytes
}

fn grpc_result(result: Result<Vec<u8>, Status>) -> (i32, Vec<u8>) {
    match result {
        Ok(bytes) => (Code::Ok as i32, bytes),
        Err(status) => (status.code() as i32, status_bytes(&status)),
    }
}

fn internal_error(message: String) -> (i32, Vec<u8>) {
    grpc_result(Err(Status::internal(message)))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tpb_client_new(
    rt: *mut TpbRuntime,
    config: *const c_char,
    config_len: usize,
    err: *mut *mut u8,
    err_len: *mut usize,
) -> *mut TpbClient {
    unsafe {
        construct(err, err_len, || {
            new_client(required(rt, "runtime")?, bytes(config, config_len)?)
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tpb_client_call(
    c: *mut TpbClient,
    tag: u64,
    path: *const c_char,
    path_len: usize,
    body: *const c_char,
    body_len: usize,
    metadata: *const c_char,
    metadata_len: usize,
    timeout_ms: u64,
) {
    let Some(c) = (unsafe { object(c) }) else {
        return;
    };
    guard(c.push_panic(tag), || {
        let submitted = Instant::now();
        let invalid = |e: String| Status::invalid_argument(e);
        let prepared = unsafe { bytes(path, path_len) }
            .map_err(invalid)
            .and_then(|path| {
                PathAndQuery::try_from(path.to_vec())
                    .map_err(|e| Status::invalid_argument(format!("Invalid RPC path: {e}")))
            })
            .and_then(|path| {
                let body = unsafe { bytes(body, body_len) }.map_err(invalid)?;
                let metadata = unsafe { bytes(metadata, metadata_len) }.map_err(invalid)?;
                let timeout = timeout(timeout_ms, &path, body);
                let request = request(body.to_vec(), metadata, timeout)?;
                Ok((path, request, submitted + timeout))
            });
        let (path, request, deadline) = match prepared {
            Ok(prepared) => prepared,
            Err(status) => return c.push(tag, grpc_result(Err(status))),
        };
        let channel = c
            .channel
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        c.spawn(
            tag,
            with_deadline(call(channel, path, request, deadline), deadline),
        );
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tpb_client_connect(c: *mut TpbClient, tag: u64, timeout_ms: u64) {
    let Some(c) = (unsafe { object(c) }) else {
        return;
    };
    guard(c.push_panic(tag), || {
        let deadline = Instant::now() + Duration::from_millis(timeout_ms).min(MAX_GRPC_TIMEOUT);
        let target = c.target.clone();
        let channel = c.channel.clone();
        c.spawn(tag, async move {
            let connected = connect(target, deadline).await?;
            *channel.lock().unwrap_or_else(PoisonError::into_inner) = connected;
            Ok(Vec::new())
        });
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tpb_client_free(c: *mut TpbClient) {
    unsafe { release(c) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffi::tpb_bytes_free;
    use crate::testing::{Checked, Event, events, grpc_server, only, release, runtime, view};

    const GET_SYSTEM_INFO: &[u8] =
        b"/temporal.api.workflowservice.v1.WorkflowService/GetSystemInfo";

    fn client(rt: *mut TpbRuntime, target_url: &str) -> *mut TpbClient {
        let config =
            format!(r#"{{"target_url":"{target_url}","tls":null,"connect_timeout_ms":1000}}"#);
        let c = unsafe {
            tpb_client_new(
                rt,
                config.as_ptr().cast(),
                config.len(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        assert!(!c.is_null());
        c
    }

    fn call(c: *mut TpbClient, tag: u64, path: &[u8], metadata: &[u8], timeout_ms: u64) {
        unsafe {
            tpb_client_call(
                c,
                tag,
                path.as_ptr().cast(),
                path.len(),
                std::ptr::null(),
                0,
                metadata.as_ptr().cast(),
                metadata.len(),
                timeout_ms,
            )
        }
    }

    fn message(data: &[u8]) -> &[u8] {
        let mut length = [0; 4];
        length.copy_from_slice(&data[..4]);
        let length = u32::from_le_bytes(length) as usize;
        assert_eq!(data.len(), 4 + length);
        &data[4..]
    }

    #[test]
    fn call_and_connect_succeed_against_a_grpc_server() -> Checked {
        let rt = runtime();
        let c = client(rt, &grpc_server()?);

        call(c, 1, GET_SYSTEM_INFO, b"", 0);
        call(c, 2, GET_SYSTEM_INFO, br#"{"client-name":["php"]}"#, 5_000);
        unsafe { tpb_client_connect(c, 3, 5_000) };

        let ok = Code::Ok as i32;
        assert_eq!(
            events(rt, 3),
            vec![
                (1, KIND_RPC_RESULT, ok, vec![]),
                (2, KIND_RPC_RESULT, ok, vec![]),
                (3, KIND_RPC_RESULT, ok, vec![]),
            ]
        );
        unsafe { tpb_client_free(c) };
        release(rt);
        Ok(())
    }

    fn unix_forwarder(socket: &std::path::Path, address: String) -> std::io::Result<()> {
        let _ = std::fs::remove_file(socket);
        let listener = std::os::unix::net::UnixListener::bind(socket)?;
        listener.set_nonblocking(true)?;
        std::thread::spawn(move || -> std::io::Result<()> {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            rt.block_on(async move {
                let listener = tokio::net::UnixListener::from_std(listener)?;
                loop {
                    let (mut unix, _) = listener.accept().await?;
                    let mut tcp = tokio::net::TcpStream::connect(&address).await?;
                    tokio::spawn(async move {
                        tokio::io::copy_bidirectional(&mut unix, &mut tcp).await
                    });
                }
            })
        });
        Ok(())
    }

    #[test]
    fn calls_reach_the_server_through_dns_ipv4_and_unix_targets() -> Checked {
        let rt = runtime();
        let server = grpc_server()?;
        let address = server.trim_start_matches("http://");
        let socket = std::env::temp_dir().join(format!("tpb-{}.sock", std::process::id()));
        unix_forwarder(&socket, address.to_owned())?;
        let socket = socket.display();
        let clients = [
            format!("http://dns:///{address}"),
            format!("http://dns:{address}"),
            format!("http://dns://127.0.0.53/{address}"),
            format!("http://ipv4:{address}"),
            format!("http://unix:{socket}"),
            format!("http://unix://{socket}"),
        ]
        .map(|target| client(rt, &target));

        for (tag, c) in (1..).zip(clients) {
            call(c, tag, GET_SYSTEM_INFO, b"", 5_000);
        }
        unsafe { tpb_client_connect(clients[4], 7, 5_000) };

        let ok = |tag| (tag, KIND_RPC_RESULT, Code::Ok as i32, vec![]);
        assert_eq!(events(rt, 7), (1..=7).map(ok).collect::<Vec<_>>());
        for c in clients {
            unsafe { tpb_client_free(c) };
        }
        release(rt);
        Ok(())
    }

    #[test]
    fn freeing_the_client_cancels_its_calls_in_flight() -> Checked {
        let rt = runtime();
        let silent = std::net::TcpListener::bind("127.0.0.1:0")?;
        let c = client(rt, &format!("http://{}", silent.local_addr()?));

        call(c, 1, GET_SYSTEM_INFO, b"", 60_000);
        std::thread::sleep(Duration::from_millis(300));
        unsafe { tpb_client_free(c) };

        let [(tag, kind, grpc_code, data)] = only(events(rt, 1))?;
        assert_eq!(
            (tag, kind, grpc_code),
            (1, KIND_RPC_RESULT, Code::Cancelled as i32)
        );
        assert_eq!(message(&data), CHANNEL_CLOSED.as_bytes());
        release(rt);
        Ok(())
    }

    #[test]
    fn call_with_an_invalid_path_or_metadata_reports_invalid_argument() -> Checked {
        let rt = runtime();
        let c = client(rt, "http://127.0.0.1:1");

        call(c, 7, b"no path", b"", 0);
        call(c, 8, GET_SYSTEM_INFO, br#"{"bad key":["x"]}"#, 0);

        let invalid = |(tag, kind, grpc_code, data): Event, expected_tag: u64, prefix: &[u8]| {
            let expected = (expected_tag, KIND_RPC_RESULT, Code::InvalidArgument as i32);
            assert_eq!((tag, kind, grpc_code), expected);
            assert!(message(&data).starts_with(prefix));
        };
        let [path, metadata] = only(events(rt, 2))?;
        invalid(path, 7, b"Invalid RPC path: ");
        invalid(metadata, 8, b"Invalid metadata: ");
        unsafe { tpb_client_free(c) };
        release(rt);
        Ok(())
    }

    #[test]
    fn a_poisoned_channel_lock_keeps_the_client_working() -> Checked {
        let rt = runtime();
        let c = client(rt, &grpc_server()?);
        let channel = unsafe { &*c }.channel.clone();
        let poisoner = std::thread::spawn(move || {
            let _locked = channel.lock();
            panic!("poisoned");
        });
        assert!(poisoner.join().is_err());

        call(c, 1, GET_SYSTEM_INFO, b"", 0);
        unsafe { tpb_client_connect(c, 2, 5_000) };
        call(c, 3, GET_SYSTEM_INFO, b"", 0);

        let ok = Code::Ok as i32;
        assert_eq!(
            events(rt, 3),
            vec![
                (1, KIND_RPC_RESULT, ok, vec![]),
                (2, KIND_RPC_RESULT, ok, vec![]),
                (3, KIND_RPC_RESULT, ok, vec![]),
            ]
        );
        unsafe { tpb_client_free(c) };
        release(rt);
        Ok(())
    }

    #[test]
    fn null_runtime_and_client_pointers_do_not_crash() {
        let (mut err, mut err_len) = (std::ptr::null_mut(), 0);
        let config = br#"{"target_url":"http://127.0.0.1:1","tls":null,"connect_timeout_ms":1}"#;
        let c = unsafe {
            tpb_client_new(
                std::ptr::null_mut(),
                config.as_ptr().cast(),
                config.len(),
                &mut err,
                &mut err_len,
            )
        };
        assert!(c.is_null());
        assert_eq!(view(err, err_len), b"The runtime pointer is null");
        unsafe { tpb_bytes_free(err, err_len) };

        call(c, 1, GET_SYSTEM_INFO, b"", 0);
        unsafe {
            tpb_client_connect(c, 2, 0);
            tpb_client_free(c);
        }
    }

    #[test]
    fn a_panic_becomes_an_internal_result() -> Checked {
        let rt = runtime();
        let c = client(rt, "http://127.0.0.1:1");

        guard(unsafe { &*c }.push_panic(4), || panic!("boom"));

        let [(tag, kind, grpc_code, data)] = only(events(rt, 1))?;
        assert_eq!(
            (tag, kind, grpc_code),
            (4, KIND_RPC_RESULT, Code::Internal as i32)
        );
        assert_eq!(message(&data), b"Panic in temporal-php-bridge: boom");
        unsafe { tpb_client_free(c) };
        release(rt);
        Ok(())
    }

    #[test]
    fn endpoint_reads_tls_and_rejects_an_invalid_url() {
        let endpoint_of = |target_url: &str, tls: &str| {
            let json =
                format!(r#"{{"target_url":"{target_url}","tls":{tls},"connect_timeout_ms":1}}"#);
            parse(json.as_bytes(), "client config").and_then(target)
        };
        let tls = |domain: &str| {
            format!(
                r#"{{"server_root_ca_cert":null,"domain":{domain},"client_cert":null,"client_private_key":null}}"#
            )
        };

        assert!(endpoint_of("https://127.0.0.1:7233", &tls(r#""example.com""#)).is_ok());
        assert!(endpoint_of("https://127.0.0.1:7233", &tls("null")).is_ok());
        assert!(endpoint_of("http://127.0.0.1:7233", &tls("null")).is_err());
        assert!(endpoint_of("https://127.0.0.1:7233", "null").is_err());
        assert!(endpoint_of("http://127.0.0.1:7233", "null").is_ok());
        assert!(endpoint_of("not a url", "null").is_err());
        for url in [
            "http://host:65536",
            "http://host:abc",
            "http://host:",
            "http://[::1]:99999",
            "http://:7233",
        ] {
            assert!(endpoint_of(url, "null").is_err(), "{url}");
        }
        for url in [
            "http://host",
            "http://host:7233",
            "http://[::1]",
            "http://[::1]:7233",
        ] {
            assert!(endpoint_of(url, "null").is_ok(), "{url}");
        }
        assert!(endpoint_of("https://[::1]:7233", &tls("null")).is_ok());
        assert!(endpoint_of("https://ipv6:[::1]:7233", &tls("null")).is_ok());
        assert!(endpoint_of("https://[::1]:7233", &tls(r#""example.com""#)).is_ok());
    }

    #[test]
    fn request_reads_ascii_and_base64_binary_metadata() -> Checked {
        let metadata = br#"{"Client-Name":["php"],"trace-bin":["AAEC"]}"#;
        let prepared = request(vec![1], metadata, Duration::from_millis(1500))?;
        let client_name = prepared.metadata().get("client-name");
        assert_eq!(client_name.and_then(|v| v.to_str().ok()), Some("php"));
        let trace = prepared.metadata().get_bin("trace-bin");
        let trace = trace.and_then(|v| v.to_bytes().ok());
        assert_eq!(trace.as_deref(), Some(&[0, 1, 2][..]));
        let mixed_case = br#"{"Trace-BIN":["AAEC","AwQ="]}"#;
        let prepared = request(vec![], mixed_case, OTHER_CALL_TIMEOUT)?;
        let traces: Vec<Vec<u8>> = prepared
            .metadata()
            .get_all_bin("trace-bin")
            .iter()
            .filter_map(|v| v.to_bytes().ok().map(|b| b.to_vec()))
            .collect();
        assert_eq!(traces, vec![vec![0, 1, 2], vec![3, 4]]);
        let too_many: HashMap<String, Vec<String>> = (0..25_000)
            .map(|i| (format!("h{i}"), vec!["v".to_owned()]))
            .collect();
        let too_many = serde_json::to_vec(&too_many)?;
        assert_eq!(
            request(vec![], &too_many, OTHER_CALL_TIMEOUT)
                .err()
                .map(|s| s.code()),
            Some(Code::InvalidArgument)
        );
        assert!(request(vec![], br#"{"bad key":["x"]}"#, OTHER_CALL_TIMEOUT).is_err());
        assert!(request(vec![], br#"{"key":"x"}"#, OTHER_CALL_TIMEOUT).is_err());
        assert!(request(vec![], br#"{"key":[1]}"#, OTHER_CALL_TIMEOUT).is_err());
        Ok(())
    }

    #[test]
    fn timeout_is_capped_to_the_longest_grpc_timeout() -> Checked {
        let path = PathAndQuery::from_static(
            "/temporal.api.workflowservice.v1.WorkflowService/GetSystemInfo",
        );
        assert_eq!(timeout(1500, &path, b""), Duration::from_millis(1500));
        assert_eq!(timeout(u64::MAX, &path, b""), MAX_GRPC_TIMEOUT);
        let capped = request(vec![], b"", timeout(u64::MAX, &path, b""))?;
        let grpc_timeout = capped.metadata().get("grpc-timeout");
        assert_eq!(
            grpc_timeout.and_then(|v| v.to_str().ok()),
            Some("99999999H")
        );
        Ok(())
    }

    #[test]
    fn a_call_without_a_timeout_gets_the_core_default() -> Checked {
        let path = |method: &str| PathAndQuery::try_from(format!("{WORKFLOW_SERVICE}{method}"));
        let waiting = GetWorkflowExecutionHistoryRequest {
            wait_new_event: true,
            ..Default::default()
        }
        .encode_to_vec();

        assert_eq!(timeout(0, &path("GetSystemInfo")?, b""), OTHER_CALL_TIMEOUT);
        assert_eq!(
            timeout(0, &path("GetWorkflowExecutionHistory")?, b""),
            OTHER_CALL_TIMEOUT
        );
        assert_eq!(
            timeout(0, &path("GetWorkflowExecutionHistory")?, &waiting),
            LONG_POLL_TIMEOUT
        );
        assert_eq!(
            timeout(0, &path("UpdateWorkflowExecution")?, b""),
            LONG_POLL_TIMEOUT
        );
        assert_eq!(
            timeout(0, &path("ExecuteMultiOperation")?, b""),
            LONG_POLL_TIMEOUT
        );
        assert_eq!(
            timeout(1500, &path("GetWorkflowExecutionHistory")?, &waiting),
            Duration::from_millis(1500)
        );
        assert_eq!(
            timeout(0, &path("PollWorkflowExecutionTimeSkipping")?, b""),
            LONG_POLL_TIMEOUT
        );
        let defaulted = request(vec![], b"", OTHER_CALL_TIMEOUT)?;
        let grpc_timeout = defaulted.metadata().get("grpc-timeout");
        assert_eq!(
            grpc_timeout.and_then(|v| v.to_str().ok()),
            Some("30000000u")
        );
        Ok(())
    }

    #[test]
    fn an_expired_deadline_never_starts_the_call() -> Checked {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()?;
        let started = std::sync::atomic::AtomicBool::new(false);
        let expired = rt.block_on(with_deadline(
            async {
                started.store(true, std::sync::atomic::Ordering::SeqCst);
                Ok(vec![])
            },
            Instant::now(),
        ));
        assert_eq!(
            expired.err().map(|s| s.code()),
            Some(Code::DeadlineExceeded)
        );
        assert!(!started.load(std::sync::atomic::Ordering::SeqCst));
        Ok(())
    }

    #[test]
    fn a_late_server_error_keeps_its_code_and_details() -> Checked {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()?;
        let late = rt.block_on(with_deadline(
            async {
                std::thread::sleep(Duration::from_millis(30));
                Err(Status::with_details(
                    Code::PermissionDenied,
                    "denied",
                    vec![9, 8].into(),
                ))
            },
            Instant::now() + Duration::from_millis(10),
        ));
        let status = late.err().ok_or("expected a failure")?;
        assert_eq!(
            (status.code(), status.message(), status.details()),
            (Code::PermissionDenied, "denied", &[9, 8][..])
        );
        Ok(())
    }

    #[test]
    fn a_success_after_the_deadline_is_deadline_exceeded() -> Checked {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()?;
        let late = rt.block_on(with_deadline(
            async {
                std::thread::sleep(Duration::from_millis(30));
                Ok(vec![1])
            },
            Instant::now() + Duration::from_millis(10),
        ));
        assert_eq!(late.err().map(|s| s.code()), Some(Code::DeadlineExceeded));
        Ok(())
    }

    #[test]
    fn expired_deadline_is_deadline_exceeded() -> Checked {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()?;
        let deadline = || Instant::now() + Duration::from_millis(10);
        let pending = rt.block_on(with_deadline(std::future::pending(), deadline()));
        assert_eq!(
            pending.err().map(|s| s.code()),
            Some(Code::DeadlineExceeded)
        );
        let expired_status = Status::from_error(Box::new(TimeoutExpired(())));
        let transport_error = std::io::Error::other(expired_status);
        let expired = rt.block_on(with_deadline(
            async { Err(Status::from_error(Box::new(transport_error))) },
            deadline(),
        ));
        let expired = expired.err().map(|s| (s.code(), s.message().to_owned()));
        assert_eq!(
            expired,
            Some((Code::DeadlineExceeded, DEADLINE_EXCEEDED.to_owned()))
        );
        let cancelled = rt.block_on(with_deadline(
            async { Err(Status::cancelled("cancelled by the server")) },
            deadline(),
        ));
        assert_eq!(cancelled.err().map(|s| s.code()), Some(Code::Cancelled));
        Ok(())
    }

    #[test]
    fn stream_cancelled_by_the_server_after_the_deadline_exceeds_it() -> Checked {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()?;
        let timeout = Duration::from_millis(10);
        let reset = || Status::from_error(Box::new(h2::Error::from(h2::Reason::CANCEL)));
        let after_deadline = rt.block_on(with_deadline(
            async move {
                std::thread::sleep(timeout);
                Err(reset())
            },
            Instant::now() + timeout,
        ));
        assert_eq!(
            after_deadline
                .err()
                .map(|s| (s.code(), s.message().to_owned())),
            Some((Code::DeadlineExceeded, DEADLINE_EXCEEDED.to_owned()))
        );
        let before_deadline = rt.block_on(with_deadline(
            async { Err(reset()) },
            Instant::now() + timeout,
        ));
        assert_eq!(
            before_deadline.err().map(|s| s.code()),
            Some(Code::Unavailable)
        );
        Ok(())
    }

    #[test]
    fn resolver_names_with_a_port_are_hostnames() {
        for host in ["dns", "ipv4", "ipv6", "unix"] {
            for suffix in ["", "/", "/service", "?x=1"] {
                let url = format!("http://{host}:7233{suffix}");
                assert_eq!(grpc_target(&url), (url.clone(), None));
            }
        }
    }

    #[test]
    fn an_io_timeout_is_a_timeout_only_after_the_deadline() {
        let io_status = |kind: io::ErrorKind| Status::from_error(Box::new(io::Error::from(kind)));
        assert!(timed_out(&io_status(io::ErrorKind::TimedOut), true));
        assert!(!timed_out(&io_status(io::ErrorKind::TimedOut), false));
        assert!(!timed_out(
            &io_status(io::ErrorKind::ConnectionRefused),
            true
        ));
        assert!(!timed_out(
            &io_status(io::ErrorKind::ConnectionRefused),
            false
        ));
    }

    #[test]
    fn transport_failures_are_unavailable_and_server_statuses_are_kept() {
        let transport = |error: std::io::Error| {
            client_status(Status::from_error(Box::new(error)), false).code()
        };
        let reset = std::io::Error::other("connection reset");
        assert_eq!(transport(reset), Code::Unavailable);
        let canceled = std::io::Error::other(Status::cancelled("operation was canceled"));
        assert_eq!(transport(canceled), Code::Unavailable);
        for code in [Code::Cancelled, Code::Unknown, Code::Internal] {
            assert_eq!(
                client_status(Status::new(code, "server"), true).code(),
                code
            );
        }
    }

    #[test]
    fn connect_reports_unavailable_and_timeout() -> Checked {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let tcp = |uri| Target {
            endpoint: Endpoint::from_static(uri),
            socket: None,
        };
        let refused = rt.block_on(async {
            connect(
                tcp("http://127.0.0.1:1"),
                Instant::now() + Duration::from_secs(5),
            )
            .await
        });
        assert_eq!(refused.err().map(|s| s.code()), Some(Code::Unavailable));
        let expired =
            rt.block_on(async { connect(tcp("http://127.0.0.1:1"), Instant::now()).await });
        assert_eq!(
            expired.err().map(|s| (s.code(), s.message().to_owned())),
            Some((Code::DeadlineExceeded, CONNECTION_TIMEOUT.to_owned()))
        );
        Ok(())
    }

    #[test]
    fn status_bytes_prefix_the_message_length() {
        let status = Status::with_details(Code::NotFound, "gone", vec![9, 9].into());
        assert_eq!(
            status_bytes(&status),
            [4, 0, 0, 0, b'g', b'o', b'n', b'e', 9, 9]
        );
    }
}
