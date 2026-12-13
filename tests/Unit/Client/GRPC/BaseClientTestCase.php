<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Client\GRPC;

use Carbon\CarbonInterval;
use Temporal\Api\Workflowservice\V1\GetSystemInfoRequest;
use Temporal\Api\Workflowservice\V1\GetSystemInfoResponse;
use Temporal\Api\Workflowservice\V1\GetSystemInfoResponse\Capabilities;
use Temporal\Api\Workflowservice\V1\WorkflowServiceClient;
use Temporal\Client\Common\RpcRetryOptions;
use Temporal\Client\GRPC\BaseClient;
use Temporal\Client\GRPC\Connection\ConnectionState;
use Temporal\Client\GRPC\ContextInterface;
use Temporal\Client\GRPC\ServiceClient;
use Temporal\Client\GRPC\StatusCode;
use Temporal\Exception\Client\ServiceClientException;
use Temporal\Exception\Client\TimeoutException;
use Temporal\Internal\Interceptor\Pipeline;
use Temporal\Internal\Support\DateInterval;

class BaseClientTestCase
{
    #[\Testo\Test]
    public function testGetCapabilitiesUsesCache(): void
    {
        $client = $this->createClientMock();

        $capabilities0 = $client->getServerCapabilities();
        $capabilities1 = $client->getServerCapabilities();

        \Testo\Assert::true($capabilities0->supportsSchedules);
        \Testo\Assert::same($capabilities1, $capabilities0);
    }

    #[\Testo\Test]
    public function testGetCapabilitiesClearsCache(): void
    {
        $client = $this->createClientMock();

        $capabilities0 = $client->getServerCapabilities();
        $client->getConnection()->disconnect();
        $capabilities1 = $client->getServerCapabilities();

        \Testo\Assert::true($capabilities0->supportsSchedules);
        \Testo\Assert::notSame($capabilities1, $capabilities0);
    }

    #[\Testo\Test]
    public function testClose(): void
    {
        $client = $this->createClientMock(static fn() => new class extends WorkflowServiceClient {
            public function __construct() {}

            public function getConnectivityState($try_to_connect = false): int
            {
                return ConnectionState::TransientFailure->value;
            }

            public function close(): void {}
        });
        $client->close();

        \Testo\Assert::false($client->getConnection()->isConnected());
    }

    #[\Testo\Test]
    public function testGetContext(): void
    {
        $client = $this->createClientMock();
        $context = $client->getContext();

        \Testo\Assert::same($client->getContext(), $context);
    }

    #[\Testo\Test]
    public function testWithContext(): void
    {
        $client = $this->createClientMock();
        $context = $client->getContext();
        $context2 = $context->withTimeout(1.234);
        $client2 = $client->withContext($context2);

        \Testo\Assert::same($client->getContext(), $context);
        \Testo\Assert::same($client2->getContext(), $context2);
        \Testo\Assert::notSame($client2, $client);
    }

    #[\Testo\Test]
    public function testWithTimeoutDynamicDeadline(): void
    {
        $client = $this->createClientMock();
        $context = $client->getContext()->withTimeout(1.234);

        \Testo\Assert::notSame($context->getDeadline(), $context->getDeadline());
    }

    #[\Testo\Test]
    public function testContextGetDeadlineWithoutDeadline(): void
    {
        $client = $this->createClientMock();
        $context = $client->getContext();

        \Testo\Assert::null($context->getDeadline());
    }

    #[\Testo\Test]
    public function testContextGetDeadlineWithStaticDeadline(): void
    {
        $client = $this->createClientMock();
        $context = $client->getContext()->withDeadline(new \DateTimeImmutable('+1 second'));

        \Testo\Assert::same($context->getDeadline(), $context->getDeadline());
    }

    #[\Testo\Test]
    public function testWithAuthKey(): void
    {
        $client = $this->createClientMock();
        $context = $client->getContext();
        $client2 = $client->withAuthKey('test-key');

        // Client immutability
        \Testo\Assert::notSame($client2, $client);
        // Old context was not modified
        \Testo\Assert::same($client->getContext(), $context);
        // New context is the same as the old one
        // because the auth key is added to the context before API method call
        \Testo\Assert::same($client2->getContext(), $context);

        $ctx1 = $client->testCall()->ctx;
        \Testo\Assert::instanceOf($ctx1, ContextInterface::class);
        \Testo\Assert::array($ctx1->getMetadata())->doesNotHaveKeys('Authorization');
        $keysBefore = \count($ctx1->getMetadata());

        $ctx2 = $client2->testCall()->ctx;
        \Testo\Assert::instanceOf($ctx2, ContextInterface::class);
        \Testo\Assert::array($ctx2->getMetadata())->hasKeys('Authorization');
        \Testo\Assert::same($ctx2->getMetadata()['Authorization'], ['Bearer test-key']);
        \Testo\Assert::same(\count($ctx2->getMetadata()), $keysBefore + 1, 'API Key doesnt affect other metadata');
    }

    #[\Testo\Test]
    public function testWithDynamicAuthKey(): void
    {
        $client = $this->createClientMock()->withAuthKey(new class implements \Stringable {
            public function __toString(): string
            {
                static $counter = 0;
                $counter++;
                return "test-key-$counter";
            }
        });

        $ctx = $client->testCall()->ctx;
        \Testo\Assert::instanceOf($ctx, ContextInterface::class);
        \Testo\Assert::array($ctx->getMetadata())->hasKeys('Authorization');
        \Testo\Assert::same($ctx->getMetadata()['Authorization'], ['Bearer test-key-1']);

        $ctx2 = $client->testCall()->ctx;
        \Testo\Assert::instanceOf($ctx2, ContextInterface::class);
        \Testo\Assert::array($ctx2->getMetadata())->hasKeys('Authorization');
        \Testo\Assert::same($ctx2->getMetadata()['Authorization'], ['Bearer test-key-2']);
    }

    #[\Testo\Test]
    public function testServiceClientCallDeadlineReached(): void
    {
        $timeouts = new \ArrayObject();
        $client = $this->createClientMock(static fn() => new class($timeouts) extends WorkflowServiceClient {
            public function __construct(
                private readonly \ArrayObject $timeouts,
            ) {}

            public function testCall(object $arg, array $metadata, array $options): void
            {
                $this->timeouts[] = $options['timeout'];
                throw new class((object) ['code' => StatusCode::UNKNOWN, 'metadata' => []]) extends ServiceClientException {};
            }

            public function close(): void {}
        })->withInterceptorPipeline(null);

        $client = $client->withContext(
            $client->getContext()
                ->withDeadline(new \DateTimeImmutable('-1 second'))
                ->withRetryOptions(RpcRetryOptions::new()->withMaximumAttempts(2)), // stop if deadline doesn't work
        );

        \Testo\Expect::exception(TimeoutException::class);

        try {
            $client->testCall();
        } finally {
            \Testo\Assert::same($timeouts->getArrayCopy(), [0]);
        }
    }

    #[\Testo\Test]
    public function testServiceClientCallTimeoutCoversAllRetries(): void
    {
        $timeouts = new \ArrayObject();
        $client = $this->createClientMock(static fn() => new class($timeouts) extends WorkflowServiceClient {
            public function __construct(
                private readonly \ArrayObject $timeouts,
            ) {}

            public function testCall(object $arg, array $metadata, array $options): void
            {
                $this->timeouts[] = $options['timeout'];
                throw new class((object) ['code' => StatusCode::UNKNOWN, 'metadata' => []]) extends ServiceClientException {};
            }

            public function close(): void {}
        })->withInterceptorPipeline(null);

        $client = $client->withContext(
            $client->getContext()
                ->withTimeout(20, DateInterval::FORMAT_MILLISECONDS)
                ->withRetryOptions(
                    RpcRetryOptions::new()
                        ->withInitialInterval(CarbonInterval::milliseconds(10))
                        ->withBackoffCoefficient(1.0)
                        ->withMaximumAttempts(10),
                ),
        );

        \Testo\Expect::exception(TimeoutException::class);

        try {
            $client->testCall();
        } finally {
            \Testo\Assert::numeric($timeouts[0])->greaterThan(0);
            \Testo\Assert::numeric($timeouts[1] ?? 0)->lessThan(15_000);
        }
    }

    #[\Testo\Test]
    public function testServiceClientCallTimeoutDoesNotSleepPastTheDeadline(): void
    {
        $client = $this->createClientMock(static fn() => new class extends WorkflowServiceClient {
            public function __construct() {}

            public function testCall(): void
            {
                throw new class((object) ['code' => StatusCode::UNKNOWN, 'metadata' => []]) extends ServiceClientException {};
            }

            public function close(): void {}
        })->withInterceptorPipeline(null);

        $client = $client->withContext(
            $client->getContext()
                ->withTimeout(20, DateInterval::FORMAT_MILLISECONDS)
                ->withRetryOptions(
                    RpcRetryOptions::new()
                        ->withInitialInterval(CarbonInterval::seconds(3))
                        ->withMaximumAttempts(10),
                ),
        );

        $start = \microtime(true);

        try {
            $client->testCall();
            \Testo\Assert::fail('The call must time out.');
        } catch (TimeoutException $e) {
            \Testo\Assert::numeric(\microtime(true) - $start)->lessThan(1.0);
            \Testo\Assert::instanceOf($e->getPrevious(), ServiceClientException::class);
        }
    }

    #[\Testo\Test]
    public function testServiceClientCallCustomException(): void
    {
        $client = $this->createClientMock(static fn() => new class extends WorkflowServiceClient {
            public function __construct() {}

            public function testCall(): void
            {
                throw new \RuntimeException('foo');
            }

            public function close(): void {}
        })->withInterceptorPipeline(null);

        $client = $client->withContext(
            $client->getContext()
                ->withDeadline(new \DateTimeImmutable('-1 second'))
                ->withRetryOptions(RpcRetryOptions::new()->withMaximumAttempts(2)), // stop if deadline doesn't work
        );

        \Testo\Expect::exception(\RuntimeException::class)->withMessageContaining('foo');

        $client->testCall();
    }

    /**
     * After attempts are exhausted, the last error is thrown.
     */
    #[\Testo\Test]
    public function testServiceClientCallMaximumAttemptsReached(): void
    {
        $client = $this->createClientMock(fn() => new class extends WorkflowServiceClient {
            public function __construct() {}

            public function testCall(): void
            {
                static $counter = 0;
                throw new class(++$counter) extends ServiceClientException {
                    public function __construct(public int $attempt)
                    {
                        parent::__construct((object) ['code' => StatusCode::UNKNOWN, 'metadata' => []]);
                    }

                    public function isTestError(): bool
                    {
                        return true;
                    }
                };
            }

            public function close(): void {}
        })->withInterceptorPipeline(null);

        $client = $client->withContext(
            $client->getContext()
                ->withDeadline(new \DateTimeImmutable('+2 seconds')) // stop if attempts don't work
                ->withRetryOptions(RpcRetryOptions::new()->withMaximumAttempts(3)->withBackoffCoefficient(1)),
        );

        try {
            $client->testCall();
            \Testo\Assert::fail('Expected exception');
        } catch (ServiceClientException $e) {
            \Testo\Assert::true($e->isTestError());
            \Testo\Assert::same($e->attempt, 3);
        }
    }

    private function createClientMock(?callable $serviceClientFactory = null): BaseClient
    {
        return (new class($serviceClientFactory ?? static fn() => new class extends WorkflowServiceClient {
            public function __construct() {}

            public function getConnectivityState($try_to_connect = false): int
            {
                return ConnectionState::Ready->value;
            }

            public function close(): void {}
        }) extends ServiceClient {

            public function getSystemInfo(
                GetSystemInfoRequest $arg,
                ?ContextInterface $ctx = null,
            ): GetSystemInfoResponse {
                return (new GetSystemInfoResponse())
                    ->setCapabilities((new Capabilities())->setSupportsSchedules(true))
                    ->setServerVersion('1.2.3');
            }

            public function testCall(): mixed
            {
                return $this->invoke("testCall", (object) [], null);
            }
        })->withInterceptorPipeline(
            Pipeline::prepare([new class implements \Temporal\Interceptor\GrpcClientInterceptor {
                public function interceptCall(
                    string $method,
                    object $arg,
                    ContextInterface $ctx,
                    callable $next,
                ): object {
                    return (object) ['method' => $method, 'arg' => $arg, 'ctx' => $ctx, 'next' => $next];
                }
            }]),
        );
    }
}
