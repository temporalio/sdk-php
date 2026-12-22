<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Workflow;

use PHPUnit\Framework\TestCase;
use React\Promise\Deferred;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\InvalidSuspendException;
use Temporal\Exception\OutOfContextException;
use Temporal\Internal\Workflow\Process\Awaiter;
use Temporal\Internal\Workflow\Process\DeferredFiber;
use Temporal\Internal\Workflow\Process\FiberSuspension;
use Temporal\Promise;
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
            $this->context(),
        );

        self::assertFalse($called);

        self::assertNull($fiber->start());
        self::assertTrue($called);
        self::assertTrue($fiber->isTerminated());
        self::assertSame(42, $fiber->getReturn());
    }

    public function testHandlerThatReturnsGivesItsFiberToTheNextHandler(): void
    {
        $first = DeferredFiber::fromHandler(static fn(): ?\Fiber => \Fiber::getCurrent(), EncodedValues::empty(), $this->context());
        $second = DeferredFiber::fromHandler(static fn(): ?\Fiber => \Fiber::getCurrent(), EncodedValues::empty(), $this->context());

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
            $context,
        );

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
            $this->context(),
        );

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
            $this->context(),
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
            $this->context(),
        );

        $this->expectException(InvalidSuspendException::class);
        $this->expectExceptionMessage('Generator workflow handlers are no longer supported. Call Temporal workflow APIs directly instead of yielding them.');

        $fiber->start();
    }

    public function testPromiseReturningHandlerIsRejected(): void
    {
        $fiber = DeferredFiber::fromHandler(
            static fn() => Promise::resolve(42),
            EncodedValues::empty(),
            $this->context(),
        );

        $this->expectException(InvalidSuspendException::class);
        $this->expectExceptionMessage('Promise-returning workflow handlers are not supported. Call direct workflow APIs, or await an async scope explicitly.');

        $fiber->start();
    }

    public function testGetReturnBeforeTerminationFails(): void
    {
        $fiber = DeferredFiber::fromHandler(
            static fn(): int => 42,
            EncodedValues::empty(),
            $this->context(),
        );

        $this->expectException(\LogicException::class);
        $this->expectExceptionMessage('Cannot get the return value of a workflow Fiber that has not terminated.');

        $fiber->getReturn();
    }

    public function testResumeBeforeStartFails(): void
    {
        $fiber = DeferredFiber::fromHandler(
            static fn(): int => 42,
            EncodedValues::empty(),
            $this->context(),
        );

        $this->expectException(\LogicException::class);
        $this->expectExceptionMessage('Cannot resume a workflow Fiber that is not suspended.');

        $fiber->resume(null);
    }

    public function testStartingTwiceFails(): void
    {
        $fiber = DeferredFiber::fromHandler(
            static fn(): int => 42,
            EncodedValues::empty(),
            $this->context(),
        );

        $fiber->start();

        $this->expectException(\LogicException::class);
        $this->expectExceptionMessage('Cannot start a workflow Fiber more than once.');

        $fiber->start();
    }

    public function testAwaiterRejectsCallsOutsideManagedWorkflowFiber(): void
    {
        Workflow::setCurrentContext($this->context());

        $this->expectException(InvalidSuspendException::class);
        $this->expectExceptionMessage('Temporal workflow APIs that suspend execution can only be called inside a managed workflow Fiber. This one was called from a promise callback or another unmanaged context.');

        Awaiter::await(Promise::resolve(null));
    }

    protected function tearDown(): void
    {
        Workflow::setCurrentContext(null);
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
                $context,
            );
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
