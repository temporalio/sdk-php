<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Workflow;

use PHPUnit\Framework\TestCase;
use React\Promise\Deferred;
use React\Promise\PromiseInterface;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\InvalidSuspendException;
use Temporal\Exception\OutOfContextException;
use Temporal\Internal\Workflow\Process\Awaiter;
use Temporal\Internal\Workflow\Process\DeferredFiber;
use Temporal\Internal\Workflow\Process\FiberSuspension;
use Temporal\Promise;
use Temporal\Worker\Transport\RPCConnectionInterface;
use Temporal\WorkerFactory;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowContextInterface;

final class DeferredFiberTestCase extends TestCase
{
    public function testHandlerStartsLazilyAndReturnsValue(): void
    {
        $called = false;
        $fiber = DeferredFiber::fromHandler(
            static function () use (&$called): int {
                $called = true;
                return 42;
            },
            EncodedValues::empty(),
        );

        self::assertFalse($called);

        self::assertNull($fiber->start());
        self::assertTrue($called);
        self::assertTrue($fiber->isTerminated());
        self::assertSame(42, $fiber->getReturn());
    }

    public function testHandlerThatReturnsGivesItsFiberToTheNextHandler(): void
    {
        $first = DeferredFiber::fromHandler(static fn(): ?\Fiber => \Fiber::getCurrent(), EncodedValues::empty());
        $second = DeferredFiber::fromHandler(static fn(): ?\Fiber => \Fiber::getCurrent(), EncodedValues::empty());

        $first->start();
        $second->start();

        self::assertSame($first->getReturn(), $second->getReturn());
    }

    public function testFibersOfManyHandlersThatSuspendedAtOnceAreReused(): void
    {
        $first = $this->runSuspendingHandlersAtOnce(20);
        $second = $this->runSuspendingHandlersAtOnce(20);

        self::assertSame(\array_reverse($first), $second);
    }

    public function testTheIdlePoolKeepsAtMost1024Fibers(): void
    {
        DeferredFiber::releaseIdleFibers();
        $first = $this->runSuspendingHandlersAtOnce(1025);
        $second = $this->runSuspendingHandlersAtOnce(1025);

        self::assertSame(\array_reverse(\array_slice($first, 0, 1024)), \array_slice($second, 0, 1024));
        self::assertNotContains($second[1024], $first);
    }

    public function testReleasingIdleFibersEmptiesThePool(): void
    {
        $first = $this->runSuspendingHandlersAtOnce(20);
        DeferredFiber::releaseIdleFibers();
        $second = $this->runSuspendingHandlersAtOnce(20);

        $reused = \array_filter($second, static fn(\Fiber $fiber): bool => \in_array($fiber, $first, true));
        self::assertSame([], $reused);
    }

    public function testOneQuietBatchAfterABurstKeepsThePool(): void
    {
        DeferredFiber::releaseIdleFibers();
        $burst = $this->runSuspendingHandlersAtOnce(20);
        DeferredFiber::trimIdleFibers();
        DeferredFiber::trimIdleFibers();
        $next = $this->runSuspendingHandlersAtOnce(20);

        $reused = \array_filter($next, static fn(\Fiber $fiber): bool => \in_array($fiber, $burst, true));
        self::assertCount(19, $reused);
    }

    public function testOneQuietBatchAfterABurstOf128FibersKeeps127(): void
    {
        DeferredFiber::releaseIdleFibers();
        $burst = $this->runSuspendingHandlersAtOnce(128);
        DeferredFiber::trimIdleFibers();
        DeferredFiber::trimIdleFibers();
        $next = $this->runSuspendingHandlersAtOnce(128);

        $reused = \array_filter($next, static fn(\Fiber $fiber): bool => \in_array($fiber, $burst, true));
        self::assertCount(127, $reused);
    }

    public function testBatchesThatOnlyTakeFibersKeepThePool(): void
    {
        DeferredFiber::releaseIdleFibers();
        $burst = $this->runSuspendingHandlersAtOnce(128);
        DeferredFiber::trimIdleFibers();
        $context = $this->context();
        $waiting = [];
        for ($batch = 0; $batch < 10; ++$batch) {
            $waiting[$batch] = DeferredFiber::fromHandler(
                static fn(): mixed => Awaiter::await((new Deferred())->promise()),
                EncodedValues::empty(),
            );
            Workflow::setCurrentContext($context);
            $waiting[$batch]->start();
            DeferredFiber::trimIdleFibers();
        }
        $next = $this->runSuspendingHandlersAtOnce(118);

        $reused = \array_filter($next, static fn(\Fiber $fiber): bool => \in_array($fiber, $burst, true));
        self::assertCount(118, $reused);
    }

    public function testSteadyBatchesAfterABurstTrimThePoolTo8Fibers(): void
    {
        DeferredFiber::releaseIdleFibers();
        $burst = $this->runSuspendingHandlersAtOnce(20);
        for ($batch = 0; $batch <= 100; ++$batch) {
            DeferredFiber::fromHandler(static fn(): int => 1, EncodedValues::empty())->start();
            DeferredFiber::trimIdleFibers();
        }
        $next = $this->runSuspendingHandlersAtOnce(20);

        $reused = \array_filter($next, static fn(\Fiber $fiber): bool => \in_array($fiber, $burst, true));
        self::assertCount(8, $reused);
    }

    public function testAHundredQuietBatchesAfterABurstTrimThePoolTo8Fibers(): void
    {
        DeferredFiber::releaseIdleFibers();
        $burst = $this->runSuspendingHandlersAtOnce(20);
        for ($batch = 0; $batch <= 100; ++$batch) {
            DeferredFiber::trimIdleFibers();
        }
        $next = $this->runSuspendingHandlersAtOnce(20);

        $reused = \array_filter($next, static fn(\Fiber $fiber): bool => \in_array($fiber, $burst, true));
        self::assertCount(8, $reused);
    }

    public function testABatchThatReturnsFibersKeepsThemAfterTheDemandDecays(): void
    {
        DeferredFiber::releaseIdleFibers();
        $context = $this->context();
        $burst = [];
        $handlers = [];
        for ($i = 0; $i < 20; ++$i) {
            $handlers[$i] = DeferredFiber::fromHandler(
                static function () use (&$burst): void {
                    $burst[] = \Fiber::getCurrent();
                    Awaiter::await(Promise::resolve(null));
                },
                EncodedValues::empty(),
            );
            Workflow::setCurrentContext($context);
            $handlers[$i]->start();
        }
        for ($batch = 0; $batch <= 100; ++$batch) {
            DeferredFiber::trimIdleFibers();
        }
        foreach ($handlers as $handler) {
            $handler->resume(null);
        }
        DeferredFiber::trimIdleFibers();
        $next = $this->runSuspendingHandlersAtOnce(20);

        $reused = \array_filter($next, static fn(\Fiber $fiber): bool => \in_array($fiber, $burst, true));
        self::assertCount(20, $reused);
    }

    public function testTheWorkerTrimsTheIdlePoolAtTheEndOfEachTick(): void
    {
        $factory = WorkerFactory::create(
            DataConverter::createDefault(),
            $this->createStub(RPCConnectionInterface::class),
        );
        DeferredFiber::releaseIdleFibers();
        $burst = $this->runSuspendingHandlersAtOnce(20);
        for ($tick = 0; $tick <= 100; ++$tick) {
            $factory->tick();
        }
        $next = $this->runSuspendingHandlersAtOnce(20);

        $reused = \array_filter($next, static fn(\Fiber $fiber): bool => \in_array($fiber, $burst, true));
        self::assertCount(8, $reused);
    }

    public function testEqualBurstBatchesKeepThePoolSize(): void
    {
        DeferredFiber::releaseIdleFibers();
        $this->runSuspendingHandlersAtOnce(20);
        DeferredFiber::trimIdleFibers();
        $second = $this->runSuspendingHandlersAtOnce(20);
        DeferredFiber::trimIdleFibers();
        $third = $this->runSuspendingHandlersAtOnce(20);

        self::assertSame(\array_reverse($second), $third);
    }

    public function testAwaiterSuspendsAndResumeReturnsValueToHandler(): void
    {
        $deferred = new Deferred();
        $context = $this->context();
        $fiber = DeferredFiber::fromHandler(
            static function () use ($deferred, $context): string {
                self::assertSame($context, Workflow::getCurrentContext());
                $value = Awaiter::await($deferred->promise());
                self::assertSame($context, Workflow::getCurrentContext());

                return \strtoupper($value);
            },
            EncodedValues::empty(),
        );

        Workflow::setCurrentContext($context);
        $suspension = $fiber->start();
        self::assertInstanceOf(FiberSuspension::class, $suspension);
        self::assertSame($deferred->promise(), $suspension->promise);

        self::assertNull($fiber->resume('ready'));
        self::assertTrue($fiber->isTerminated());
        self::assertSame('READY', $fiber->getReturn());

        $this->expectException(OutOfContextException::class);
        Workflow::getCurrentContext();
    }

    public function testRejectedPromiseErrorIsThrownAtAwaitCallSite(): void
    {
        $expected = new \RuntimeException('rejected');
        $fiber = DeferredFiber::fromHandler(
            static function (): string {
                try {
                    Awaiter::await(Promise::resolve(null));
                } catch (\RuntimeException $e) {
                    return $e->getMessage();
                }

                return 'not-thrown';
            },
            EncodedValues::empty(),
        );

        Workflow::setCurrentContext($this->context());
        self::assertInstanceOf(FiberSuspension::class, $fiber->start());
        self::assertNull($fiber->throw($expected));
        self::assertSame('rejected', $fiber->getReturn());
    }

    public function testCatcherObservesUnhandledHandlerFailureOnce(): void
    {
        $expected = new \RuntimeException('failed');
        $caught = [];
        $fiber = DeferredFiber::fromHandler(
            static fn() => throw $expected,
            EncodedValues::empty(),
        )->catch(static function (\Throwable $e) use (&$caught): void {
            $caught[] = $e;
        });

        try {
            $fiber->start();
            self::fail('Expected handler failure.');
        } catch (\RuntimeException $e) {
            self::assertSame($expected, $e);
        }

        self::assertSame([$expected], $caught);
    }

    public function testGeneratorHandlerIsRejected(): void
    {
        $fiber = DeferredFiber::fromHandler(
            static fn(): \Generator => (static function (): \Generator {
                yield 1;
            })(),
            EncodedValues::empty(),
        );

        $this->assertFailure(
            static fn() => $fiber->start(),
            InvalidSuspendException::class,
            'Generator workflow handlers are no longer supported. Call Temporal workflow APIs directly instead of yielding them.',
        );
    }

    public function testPromiseReturningHandlerReturnsThePromiseWithoutASuspension(): void
    {
        $promise = Promise::resolve(42);
        $fiber = DeferredFiber::fromHandler(
            static fn(): PromiseInterface => $promise,
            EncodedValues::empty(),
        );

        Workflow::setCurrentContext($this->context());

        self::assertNull($fiber->start());
        self::assertSame($promise, $fiber->getReturn());
    }

    public function testGetReturnBeforeTerminationFails(): void
    {
        $fiber = DeferredFiber::fromHandler(
            static fn(): int => 42,
            EncodedValues::empty(),
        );

        $this->assertFailure(
            static fn() => $fiber->getReturn(),
            \LogicException::class,
            'Cannot get the return value of a workflow Fiber that has not terminated.',
        );
    }

    public function testResumeBeforeStartFails(): void
    {
        $fiber = DeferredFiber::fromHandler(
            static fn(): int => 42,
            EncodedValues::empty(),
        );

        $this->assertFailure(
            static fn() => $fiber->resume(null),
            \LogicException::class,
            'Cannot resume a workflow Fiber that is not suspended.',
        );
    }

    public function testStartingTwiceFails(): void
    {
        $fiber = DeferredFiber::fromHandler(
            static fn(): int => 42,
            EncodedValues::empty(),
        );

        $fiber->start();

        $this->assertFailure(
            static fn() => $fiber->start(),
            \LogicException::class,
            'Cannot start a workflow Fiber more than once.',
        );
    }

    public function testAwaiterRejectsCallsOutsideManagedWorkflowFiber(): void
    {
        Workflow::setCurrentContext($this->context());

        $this->assertFailure(
            static fn() => Awaiter::await(Promise::resolve(null)),
            InvalidSuspendException::class,
            'Temporal workflow APIs that suspend execution can only be called inside a managed workflow Fiber. This one was called from a promise callback or another unmanaged context.',
        );
    }

    protected function tearDown(): void
    {
        Workflow::setCurrentContext(null);
    }

    private function assertFailure(\Closure $call, string $class, string $message): void
    {
        try {
            $call();
        } catch (\Throwable $error) {
            self::assertSame($class, $error::class);
            self::assertSame($message, $error->getMessage());
            return;
        }

        self::fail('Expected the call to fail.');
    }

    /**
     * @return list<\Fiber|null>
     */
    private function runSuspendingHandlersAtOnce(int $count): array
    {
        $context = $this->context();
        $fibers = [];
        $handlers = [];
        for ($i = 0; $i < $count; ++$i) {
            $handlers[$i] = DeferredFiber::fromHandler(
                static function () use (&$fibers): void {
                    $fibers[] = \Fiber::getCurrent();
                    Awaiter::await(Promise::resolve(null));
                },
                EncodedValues::empty(),
            );
            Workflow::setCurrentContext($context);
            $handlers[$i]->start();
        }

        foreach ($handlers as $handler) {
            $handler->resume(null);
        }

        return $fibers;
    }

    private function context(): WorkflowContextInterface
    {
        return $this->createStub(WorkflowContextInterface::class);
    }
}
