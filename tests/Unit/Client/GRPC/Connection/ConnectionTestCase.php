<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Client\GRPC\Connection;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Temporal\Api\Workflowservice\V1\WorkflowServiceClient;
use Temporal\Client\GRPC\Connection\Connection;
use Temporal\Client\GRPC\Connection\ConnectionState;

final class ConnectionTestCase extends TestCase
{
    public function testConnectReturnsWhenChannelIsReadyAtDeadline(): void
    {
        $stub = self::stub([ConnectionState::Ready]);
        $connection = new Connection(static fn() => $stub);

        $connection->connect(0.0);

        self::assertTrue($connection->isConnected());
    }

    public function testConnectWaitsUntilChannelIsReady(): void
    {
        $stub = self::stub([ConnectionState::Connecting, ConnectionState::Connecting, ConnectionState::Ready]);
        $connection = new Connection(static fn() => $stub);

        $connection->connect(60.0);

        self::assertSame(3, $stub->waits);
    }

    public function testConnectWaitsInMilliseconds(): void
    {
        $stub = self::stub([ConnectionState::Connecting, ConnectionState::Ready]);
        $connection = new Connection(static fn() => $stub);

        $connection->connect(60.0);

        self::assertSame([50_000, 50_000], $stub->timeouts);
    }

    public function testConnectCapsWaitByRemainingTimeout(): void
    {
        $stub = self::stub(sleep: true);
        $connection = new Connection(static fn() => $stub);

        self::assertThrows(
            'Failed to connect to Temporal service. Timeout exceeded.',
            static fn() => $connection->connect(0.02),
        );

        self::assertCount(1, $stub->timeouts);
        self::assertGreaterThan(0, $stub->timeouts[0]);
        self::assertLessThanOrEqual(20_000, $stub->timeouts[0]);
    }

    public function testConnectWaitsThroughTransientFailure(): void
    {
        $stub = self::stub([
            ConnectionState::TransientFailure,
            ConnectionState::Connecting,
            ConnectionState::TransientFailure,
            ConnectionState::TransientFailure,
            ConnectionState::Ready,
        ]);
        $connection = new Connection(static fn() => $stub);

        $connection->connect(60.0);

        self::assertSame(5, $stub->waits);
        self::assertTrue($connection->isConnected());
    }

    public function testConnectThrowsWhenChannelIsNotReadyAtDeadline(): void
    {
        $stub = self::stub();
        $connection = new Connection(static fn() => $stub);

        $this->expectExceptionMessage('Timeout exceeded');

        $connection->connect(0.0);
    }

    public function testConnectThrowsTimeoutWhenChannelIsInTransientFailureAtDeadline(): void
    {
        $stub = self::stub([ConnectionState::TransientFailure]);
        $connection = new Connection(static fn() => $stub);

        $this->expectExceptionMessage('Timeout exceeded');

        $connection->connect(0.0);
    }

    public function testConnectThrowsWhenChannelIsIdle(): void
    {
        $stub = self::stub([ConnectionState::Idle]);
        $connection = new Connection(static fn() => $stub);

        self::assertThrows(
            'Failed to connect to Temporal service. Channel is in idle state.',
            static fn() => $connection->connect(60.0),
        );

        self::assertSame(1, $stub->waits);
    }

    public function testConnectThrowsWhenChannelIsShutdown(): void
    {
        $stub = self::stub([ConnectionState::Shutdown]);
        $connection = new Connection(static fn() => $stub);

        self::assertThrows(
            'Failed to connect to Temporal service. Channel is in shutdown state.',
            static fn() => $connection->connect(60.0),
        );

        self::assertSame(1, $stub->waits);
    }

    public function testConnectInFiberReturnsWhenChannelIsReadyAtDeadline(): void
    {
        $stub = self::stub();
        $connection = new Connection(static fn() => $stub);
        $fiber = new \Fiber(static fn() => $connection->connect(0.0));

        $fiber->start();
        $stub->state = ConnectionState::Ready;
        $fiber->resume();

        self::assertTrue($fiber->isTerminated());
    }

    public function testConnectInFiberKeepsWaitingInTransientFailure(): void
    {
        $stub = self::stub();
        $connection = new Connection(static fn() => $stub);
        $fiber = new \Fiber(static fn() => $connection->connect(60.0));

        $fiber->start();
        self::assertTrue($fiber->isSuspended());

        $stub->state = ConnectionState::TransientFailure;
        $fiber->resume();
        self::assertTrue($fiber->isSuspended());

        $stub->state = ConnectionState::Connecting;
        $fiber->resume();
        self::assertTrue($fiber->isSuspended());

        $stub->state = ConnectionState::Ready;
        $fiber->resume();

        self::assertTrue($fiber->isTerminated());
    }

    public function testConnectInFiberThrowsTimeoutWhenResumedAfterDeadline(): void
    {
        $stub = self::stub();
        $connection = new Connection(static fn() => $stub);
        $fiber = new \Fiber(static fn() => $connection->connect(0.0));

        $fiber->start();
        $stub->state = ConnectionState::TransientFailure;

        self::assertThrows(
            'Failed to connect to Temporal service. Timeout exceeded.',
            static fn(): mixed => $fiber->resume(),
        );

        self::assertTrue($fiber->isTerminated());
    }

    /**
     * The deadline is checked after every resume, so a state observed after the deadline
     * must be reported as a timeout.
     */
    #[DataProvider('nonReadyStates')]
    public function testConnectInFiberThrowsTimeoutWhenResumedAfterDeadlineInTerminalState(ConnectionState $state): void
    {
        $stub = self::stub();
        $connection = new Connection(static fn() => $stub);
        $fiber = new \Fiber(static fn() => $connection->connect(0.0));

        $fiber->start();
        $stub->state = $state;

        self::assertThrows(
            'Failed to connect to Temporal service. Timeout exceeded.',
            static fn(): mixed => $fiber->resume(),
        );

        self::assertTrue($fiber->isTerminated());
    }

    public static function nonReadyStates(): iterable
    {
        yield 'idle' => [ConnectionState::Idle];
        yield 'shutdown' => [ConnectionState::Shutdown];
    }

    public function testConnectInFiberThrowsWhenResumedBeforeDeadlineInTerminalState(): void
    {
        $stub = self::stub();
        $connection = new Connection(static fn() => $stub);
        $fiber = new \Fiber(static fn() => $connection->connect(60.0));

        $fiber->start();
        $stub->state = ConnectionState::Shutdown;

        self::assertThrows(
            'Failed to connect to Temporal service. Channel is in shutdown state.',
            static fn(): mixed => $fiber->resume(),
        );

        self::assertTrue($fiber->isTerminated());
    }

    public function testConnectWaitsForTheTimeoutWhenServerIsUnreachable(): void
    {
        // Nothing listens on this port, so the channel ends up in the TransientFailure state
        $client = new WorkflowServiceClient('127.0.0.1:1', [
            'credentials' => \Grpc\ChannelCredentials::createInsecure(),
        ]);
        $connection = new Connection(static fn() => $client);
        $startedAt = \microtime(true);

        try {
            self::assertThrows(
                'Failed to connect to Temporal service. Timeout exceeded.',
                static fn() => $connection->connect(0.3),
            );
            self::assertGreaterThanOrEqual(0.3, \microtime(true) - $startedAt);
        } finally {
            $connection->disconnect();
        }
    }

    private static function assertThrows(string $expectedMessage, \Closure $action): void
    {
        $exception = null;

        try {
            $action();
        } catch (\RuntimeException $e) {
            $exception = $e;
        }

        self::assertNotNull($exception, "Expected RuntimeException: $expectedMessage");
        self::assertSame($expectedMessage, $exception->getMessage());
    }

    /**
     * @param list<ConnectionState> $states States the channel enters after each wait.
     *        The last one is kept until the end.
     * @param bool $sleep Whether the wait lasts for the requested timeout.
     */
    private static function stub(array $states = [], bool $sleep = false): WorkflowServiceClient
    {
        return new class($states, $sleep) extends WorkflowServiceClient {
            public ConnectionState $state = ConnectionState::Connecting;
            public int $waits = 0;

            /** @var list<int> Timeouts passed to waitForReady(), in microseconds */
            public array $timeouts = [];

            /**
             * @param list<ConnectionState> $states
             * @param bool $sleep
             */
            public function __construct(
                private readonly array $states,
                private readonly bool $sleep,
            ) {}

            public function getConnectivityState($try_to_connect = false): int
            {
                return $this->state->value;
            }

            public function waitForReady($timeout): bool
            {
                ++$this->waits;
                $this->timeouts[] = $timeout;
                $this->sleep and \usleep($timeout);
                $this->state = $this->states[$this->waits - 1] ?? $this->state;

                return $this->state === ConnectionState::Ready;
            }

            public function close(): void {}
        };
    }
}
