<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Client\GRPC;

use Carbon\CarbonInterval;
use Grpc\BaseStub;
use Grpc\UnaryCall;
use Psr\Log\LoggerInterface;
use Temporal\Client\Common\BackoffThrottler;
use Temporal\Client\Common\RpcRetryOptions;
use Temporal\Client\GRPC\Connection\Connection;
use Temporal\Client\GRPC\Connection\ConnectionInterface;
use Temporal\Common\PayloadLimitOptions;
use Temporal\DataConverter\ExternalStorage\StorageDriverTargetInfoInterface;
use Temporal\Exception\Client\CanceledException;
use Temporal\Exception\Client\ServiceClientException;
use Temporal\Exception\Client\TimeoutException;
use Temporal\Interceptor\GrpcClientInterceptor;
use Temporal\Internal\Client\PayloadSizeChecker;
use Temporal\Internal\ExternalStorage\ExternalStorageRunner;
use Temporal\Internal\Interceptor\Pipeline;

abstract class BaseClient implements GrpcClientInterface
{
    public const RETRYABLE_ERRORS = [
        StatusCode::RESOURCE_EXHAUSTED,
        StatusCode::UNAVAILABLE,
        StatusCode::UNKNOWN,
    ];

    /** @var null|\Closure(string $method, object $arg, ContextInterface $ctx): object */
    private ?\Closure $invokePipeline = null;

    private Connection $connection;
    private ContextInterface $context;
    private \Stringable|string $apiKey = '';
    private ?PayloadSizeChecker $payloadSizeChecker = null;
    private bool $payloadLimitsConfigured = false;
    private ?ExternalStorageRunner $externalStorage = null;
    private ?StorageDriverTargetInfoInterface $storageTarget = null;

    /**
     * @param BaseStub|\Closure(): BaseStub $serviceClient Service Client or its factory
     *
     * @private Use static factory methods instead
     * @see self::create()
     * @see self::createSSL()
     */
    final public function __construct(BaseStub|\Closure $serviceClient)
    {
        if ($serviceClient instanceof BaseStub) {
            \trigger_error(
                'Creating a gRPC client instance via constructor is deprecated. Use static factory methods instead.',
                \E_USER_DEPRECATED,
            );
            $serviceClient = static fn(): BaseStub => $serviceClient;
        }

        $this->connection = new Connection($serviceClient);
        $this->context = Context::default();
    }

    /**
     * @param non-empty-string $address Temporal service address in format `host:port`
     * @psalm-suppress UndefinedClass
     */
    public static function create(string $address): static
    {
        if (!\extension_loaded('grpc') && !\extension_loaded('ffi')) {
            throw new \RuntimeException('The gRPC or FFI extension is required to use Temporal Client.');
        }

        return new static(
            static fn(): BaseStub => static::createGrpcStub(
                $address,
                ['credentials' => \Grpc\ChannelCredentials::createInsecure()],
            ),
        );
    }

    /**
     * @param non-empty-string $address Temporal service address in format `host:port`
     * @param non-empty-string|null $crt Root certificates string or file in PEM format.
     *        If null provided, default gRPC root certificates are used.
     * @param non-empty-string|null $clientKey Client private key string or file in PEM format.
     * @param non-empty-string|null $clientPem Client certificate chain string or file in PEM format.
     * @param non-empty-string|null $overrideServerName
     *
     * @psalm-suppress UndefinedClass
     * @psalm-suppress UnusedVariable
     */
    public static function createSSL(
        string $address,
        ?string $crt = null,
        ?string $clientKey = null,
        ?string $clientPem = null,
        ?string $overrideServerName = null,
    ): static {
        if (!\extension_loaded('grpc') && !\extension_loaded('ffi')) {
            throw new \RuntimeException('The gRPC or FFI extension is required to use Temporal Client.');
        }

        $loadCert = static function (?string $cert): ?string {
            return match (true) {
                $cert === null, $cert === '' => null,
                \is_file($cert) => false === ($content = \file_get_contents($cert))
                    ? throw new \InvalidArgumentException("Failed to load certificate from file `$cert`.")
                    : $content,
                default => $cert,
            };
        };

        $options = [
            'credentials' => \Grpc\ChannelCredentials::createSsl(
                $loadCert($crt),
                $loadCert($clientKey),
                $loadCert($clientPem),
            ),
        ];

        if ($overrideServerName !== null) {
            $options['grpc.default_authority'] = $overrideServerName;
            $options['grpc.ssl_target_name_override'] = $overrideServerName;
        }

        return new static(static fn(): BaseStub => static::createGrpcStub($address, $options));
    }

    public function getContext(): ContextInterface
    {
        return $this->context;
    }

    public function withContext(ContextInterface $context): static
    {
        $clone = clone $this;
        $clone->context = $context;
        return $clone;
    }

    /**
     * Set the authentication token for the service client.
     *
     * This is the equivalent of providing an "Authorization" header with "Bearer " + the given key.
     * This will overwrite any "Authorization" header that may be on the context before each request to the
     * Temporal service.
     * You may pass your own {@see \Stringable} implementation to be able to change the key dynamically.
     *
     * @link https://docs.temporal.io/cloud/api-keys
     */
    public function withAuthKey(\Stringable|string $key): static
    {
        $clone = clone $this;
        $clone->apiKey = $key;
        return $clone;
    }

    /**
     * Close the communication channel associated with this stub.
     */
    public function close(): void
    {
        $this->connection->disconnect();
    }

    /**
     * @experimental This API is experimental and may change in the future.
     */
    final public function withPayloadLimits(PayloadLimitOptions $options, LoggerInterface $logger): static
    {
        $clone = clone $this;
        $clone->payloadSizeChecker = $options->isEnabled()
            ? new PayloadSizeChecker($options, $logger)
            : null;
        $clone->payloadLimitsConfigured = true;
        return $clone;
    }

    /**
     * @internal
     */
    final public function withDefaultPayloadLimits(PayloadLimitOptions $options, LoggerInterface $logger): static
    {
        if ($this->payloadLimitsConfigured) {
            return $this;
        }

        $clone = $this->withPayloadLimits($options, $logger);
        $clone->payloadLimitsConfigured = false;

        return $clone;
    }

    /**
     * @internal
     */
    final public function withExternalStorage(?ExternalStorageRunner $externalStorage): static
    {
        $clone = clone $this;
        $clone->externalStorage = $externalStorage;
        return $clone;
    }

    /**
     * @internal
     */
    final public function withStorageTarget(?StorageDriverTargetInfoInterface $target): static
    {
        $clone = clone $this;
        $clone->storageTarget = $target;
        return $clone;
    }

    /**
     * @param null|Pipeline<GrpcClientInterceptor, object> $pipeline
     */
    final public function withInterceptorPipeline(?Pipeline $pipeline): static
    {
        $clone = clone $this;
        /** @see GrpcClientInterceptor::interceptCall() */
        $callable = $pipeline?->with($clone->call(...), 'interceptCall');
        $clone->invokePipeline = $callable === null ? null : $callable(...);
        return $clone;
    }

    /**
     * Note: Experimental
     */
    public function getConnection(): ConnectionInterface
    {
        return $this->connection;
    }

    /**
     * @internal
     */
    final protected function getInternalConnection(): Connection
    {
        return $this->connection;
    }

    /**
     * @param non-empty-string $method RPC method name
     *
     * @throw ClientException
     */
    protected function invoke(string $method, object $arg, ?ContextInterface $ctx = null): mixed
    {
        $ctx ??= $this->getContext();

        // Add the API key to the context
        $key = (string) $this->apiKey;
        if ($key !== '') {
            $ctx = $ctx->withMetadata([
                'Authorization' => ["Bearer $key"],
            ] + $ctx->getMetadata());
        }

        if ($this->externalStorage !== null) {
            $arg = $this->externalStorage->store($arg, $this->storageTarget);
        }

        $this->payloadSizeChecker?->check($method, $arg);

        return $this->invokePipeline !== null
            ? ($this->invokePipeline)($method, $arg, $ctx)
            : $this->call($method, $arg, $ctx);
    }

    /**
     * @param non-empty-string $address Temporal service address in format `host:port`
     * @param array<array-key, mixed> $options
     */
    abstract protected static function createGrpcStub(string $address, array $options): BaseStub;

    /**
     * Call a gRPC method.
     * Used in {@see withInterceptorPipeline()}
     *
     * @param non-empty-string $method
     *
     * @throws \Exception
     */
    private function call(string $method, object $arg, ContextInterface $ctx): object
    {
        $attempt = 0;
        $retryOption = RpcRetryOptions::fromRetryOptions($ctx->getRetryOptions());
        $initialIntervalMs = $congestionInitialIntervalMs = $throttler = null;
        $deadline = $ctx->getDeadline();

        do {
            ++$attempt;
            $deadline = $ctx->getDeadline();
            try {
                $options = $ctx->getOptions();
                if ($deadline !== null) {
                    $diff = (new \DateTime())->diff($deadline);
                    $options['timeout'] = \max(0, (int) CarbonInterval::instance($diff)->totalMicroseconds);
                }

                /** @var UnaryCall $call */
                $call = $this->connection->getClient()->{$method}($arg, $ctx->getMetadata(), $options);
                [$result, $status] = $call->wait();

                if ($status->code !== 0) {
                    throw new ServiceClientException($status);
                }

                \assert($result !== null);

                return $result;
            } catch (ServiceClientException $e) {
                $deadlineReached = $deadline !== null && new \DateTimeImmutable() > $deadline;
                if (!\in_array($e->getCode(), self::RETRYABLE_ERRORS, true)) {
                    if ($e->getCode() === StatusCode::DEADLINE_EXCEEDED
                        || ($deadlineReached && $e->getCode() === StatusCode::CANCELLED)) {
                        throw new TimeoutException($e->getMessage(), $e->getCode(), $e);
                    }

                    if ($e->getCode() === StatusCode::CANCELLED) {
                        throw new CanceledException($e->getMessage(), $e->getCode(), $e);
                    }

                    // non retryable
                    throw $e;
                }

                if ($deadlineReached) {
                    throw new TimeoutException('Call timeout has been reached');
                }

                if ($retryOption->maximumAttempts !== 0 && $attempt >= $retryOption->maximumAttempts) {
                    // Reached maximum attempts
                    throw $e;
                }

                // Init interval values in milliseconds
                $initialIntervalMs ??= $retryOption->initialInterval === null
                    ? (int) CarbonInterval::millisecond(50)->totalMilliseconds
                    : (int) (new CarbonInterval($retryOption->initialInterval))->totalMilliseconds;
                $congestionInitialIntervalMs ??= $retryOption->congestionInitialInterval === null
                    ? (int) CarbonInterval::millisecond(1000)->totalMilliseconds
                    : (int) (new CarbonInterval($retryOption->congestionInitialInterval))->totalMilliseconds;

                $throttler ??= new BackoffThrottler(
                    maxInterval: $retryOption->maximumInterval !== null
                        ? (int) (new CarbonInterval($retryOption->maximumInterval))->totalMilliseconds
                        : $initialIntervalMs * 200,
                    maxJitterCoefficient: $retryOption->maximumJitterCoefficient,
                    backoffCoefficient: $retryOption->backoffCoefficient,
                );

                // Initial interval always depends on the *most recent* failure.
                $baseInterval = $e->getCode() === StatusCode::RESOURCE_EXHAUSTED
                    ? $congestionInitialIntervalMs
                    : $initialIntervalMs;

                $wait = $throttler->calculateSleepTime(failureCount: $attempt, initialInterval: $baseInterval) * 1000;

                if ($deadline !== null && new \DateTimeImmutable("+{$wait} microseconds") > $deadline) {
                    throw new TimeoutException('Call timeout has been reached', $e->getCode(), $e);
                }

                // wait till the next call
                $this->usleep($wait);
            }
        } while (true);
    }

    /**
     * @param int<0, max> $param Delay in microseconds
     */
    private function usleep(int $param): void
    {
        if (\Fiber::getCurrent() === null) {
            \usleep($param);
            return;
        }

        $deadline = \microtime(true) + (float) ($param / 1_000_000);

        while (\microtime(true) < $deadline) {
            \Fiber::suspend();
        }
    }
}
