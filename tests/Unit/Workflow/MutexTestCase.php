<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Workflow;

use Internal\Destroy\Destroyable;
use PHPUnit\Framework\TestCase;
use React\Promise\Deferred;
use Temporal\Activity\ActivityOptions;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Exception\ExceptionInterceptor;
use Temporal\Exception\InvalidSuspendException;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Internal\Declaration\Prototype\WorkflowPrototype;
use Temporal\Internal\Declaration\WorkflowInstance\QueryDispatcher;
use Temporal\Internal\Declaration\WorkflowInstance\SignalDispatcher;
use Temporal\Internal\Declaration\WorkflowInstance\UpdateDispatcher;
use Temporal\Internal\Declaration\WorkflowInstanceInterface;
use Temporal\Internal\ServiceContainer;
use Temporal\Internal\Workflow\Input;
use Temporal\Internal\Workflow\Process\Scope;
use Temporal\Internal\Workflow\ScopeContext;
use Temporal\Internal\Workflow\WorkflowContext;
use Temporal\Tests\Unit\Framework\WorkerFactoryMock;
use Temporal\Worker\Logger\StderrLogger;
use Temporal\Workflow;
use Temporal\Workflow\CancellationScopeInterface;
use Temporal\Workflow\Mutex;

final class MutexTestCase extends TestCase
{
    private WorkerFactoryMock $factory;
    private MutexWorkflowContext $context;
    private MutexRootScope $root;

    public function testUncontendedLockCompletesImmediately(): void
    {
        $mutex = new Mutex();
        $acquired = null;

        $this->startRoot(static function () use ($mutex, &$acquired): void {
            $acquired = $mutex->lock();
        });

        self::assertSame($mutex, $acquired);
        self::assertTrue($mutex->isLocked());
        self::assertSame(0, $this->context->pendingConditionCount());

        $mutex->unlock();
        self::assertFalse($mutex->isLocked());
    }

    public function testUncontendedLockSuspendsOnceBeforeTheNextCommand(): void
    {
        $mutex = new Mutex();

        $this->startRoot(static function () use ($mutex): void {
            Workflow::getCurrentContext()->timer(9);
            Workflow::async(static function () use ($mutex): void {
                $mutex->lock();
                Workflow::timer(1);
            });
            Workflow::async(static function (): void {
                Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5))
                    ->execute('AfterLock');
            });
        });
        $this->factory->tick();

        $names = [];
        foreach ($this->factory->getQueue() as $command) {
            $names[] = $command->getName();
        }

        self::assertSame(['NewTimer', 'ExecuteActivity', 'NewTimer'], $names);
    }

    public function testRunLockedReleasesTheMutexWithoutASuspensionWhenTheCallableDoesNotSuspend(): void
    {
        $first = new Mutex();
        $second = new Mutex();
        $firstLockedInSecond = null;

        $this->startRoot(static function () use ($first, $second, &$firstLockedInSecond): void {
            Workflow::getCurrentContext()->timer(9);
            Workflow::runLockedAsync($first, static fn(): int => 42);
            Workflow::runLockedAsync($second, static function () use ($first, &$firstLockedInSecond): void {
                $firstLockedInSecond = $first->isLocked();
            });
        });
        $this->factory->tick();

        self::assertFalse($firstLockedInSecond);
    }

    public function testRunLockedWaitsForTheCallableAndReturnsItsResult(): void
    {
        $mutex = new Mutex();
        $gate = new Deferred();
        $result = null;

        $this->startRoot(static function () use ($mutex, $gate, &$result): void {
            $result = Workflow::runLocked($mutex, static function () use ($gate): int {
                Workflow::await($gate->promise());
                return 42;
            });
        });
        $this->factory->tick();

        self::assertNull($result);
        self::assertTrue($mutex->isLocked());

        $gate->resolve(null);
        $this->factory->tick();

        self::assertSame(42, $result);
        self::assertFalse($mutex->isLocked());
    }

    public function testRunLockedAsyncReturnsTheScopeBeforeTheCallableCompletes(): void
    {
        $mutex = new Mutex();
        $gate = new Deferred();
        $scope = null;

        $this->startRoot(static function () use ($mutex, $gate, &$scope): void {
            $scope = Workflow::runLockedAsync($mutex, static function () use ($gate): int {
                Workflow::await($gate->promise());
                return 42;
            });
        });
        $this->factory->tick();

        self::assertInstanceOf(CancellationScopeInterface::class, $scope);
        self::assertTrue($mutex->isLocked());

        $result = null;
        $scope->then(static function (int $value) use (&$result): void {
            $result = $value;
        });
        $gate->resolve(null);
        $this->factory->tick();

        self::assertSame(42, $result);
        self::assertFalse($mutex->isLocked());
    }

    public function testLockAsyncResolvesWithTheMutexWhenItIsFree(): void
    {
        $mutex = new Mutex();
        $acquired = null;

        $mutex->lockAsync()->then(static function (Mutex $value) use (&$acquired): void {
            $acquired = $value;
        });

        self::assertSame($mutex, $acquired);
        self::assertTrue($mutex->isLocked());
    }

    public function testLockAsyncResolvesAfterTheOwnerUnlocks(): void
    {
        $mutex = new Mutex();
        $mutex->tryLock();
        $acquired = null;

        $mutex->lockAsync()->then(static function (Mutex $value) use (&$acquired): void {
            $acquired = $value;
        });

        self::assertNull($acquired);

        $mutex->unlock();

        self::assertSame($mutex, $acquired);
        self::assertTrue($mutex->isLocked());
    }

    public function testContendedLockOutsideAWorkflowFiberLeavesNoWaiter(): void
    {
        $mutex = new Mutex();
        $this->startRoot(static function () use ($mutex): void {
            $mutex->lock();
        });
        Workflow::setCurrentContext($this->context);

        try {
            $mutex->lock();
        } catch (InvalidSuspendException) {
        }

        $mutex->unlock();

        self::assertFalse($mutex->isLocked());
    }

    public function testTryLock(): void
    {
        $mutex = new Mutex();

        self::assertTrue($mutex->tryLock());
        self::assertFalse($mutex->tryLock());
        $mutex->unlock();
        self::assertTrue($mutex->tryLock());
    }

    public function testUnlockHandsTheLockToTheFirstWaiter(): void
    {
        $mutex = new Mutex();
        $acquired = false;

        $this->startRoot(static function () use ($mutex, &$acquired): void {
            $mutex->lock();
            Workflow::async(static function () use ($mutex, &$acquired): void {
                $mutex->lock();
                $acquired = true;
            });
        });

        self::assertFalse($acquired);

        $mutex->unlock();
        self::assertTrue($mutex->isLocked());
        self::assertFalse($mutex->tryLock());

        $this->flushConditions();

        self::assertTrue($acquired);
        self::assertTrue($mutex->isLocked());
    }

    public function testQueuedLocksAcquireInRegistrationOrder(): void
    {
        $mutex = new Mutex();
        $events = [];
        $releaseFirst = false;

        $this->startRoot(static function () use ($mutex, &$events, &$releaseFirst): void {
            $mutex->lock();

            Workflow::async(static function () use ($mutex, &$events, &$releaseFirst): void {
                $mutex->lock();
                $events[] = 'first';
                Workflow::await(static function () use (&$releaseFirst): bool {
                    return $releaseFirst;
                });
                $mutex->unlock();
            });

            Workflow::async(static function () use ($mutex, &$events): void {
                $mutex->lock();
                $events[] = 'second';
                $mutex->unlock();
            });

            Workflow::async(static function () use ($mutex, &$events): void {
                $mutex->lock();
                $events[] = 'third';
                $mutex->unlock();
            });
        });

        self::assertSame([], $events);

        $mutex->unlock();
        $this->flushConditions();

        self::assertSame(['first'], $events);
        self::assertTrue($mutex->isLocked());

        $releaseFirst = true;
        $this->flushConditions();

        self::assertSame(['first', 'second', 'third'], $events);
        self::assertFalse($mutex->isLocked());
    }

    public function testCancellingAScopeDoesNotInterruptItsQueuedLock(): void
    {
        $mutex = new Mutex();
        $events = [];
        $cancelled = null;
        $error = null;

        $this->startRoot(static function () use ($mutex, &$events, &$cancelled, &$error): void {
            $mutex->lock();

            $cancelled = Workflow::async(static function () use ($mutex, &$events): void {
                $mutex->lock();
                $events[] = 'cancelled';
                $mutex->unlock();
            });
            $cancelled->catch(static function (\Throwable $reason) use (&$error): void {
                $error = $reason;
            });

            Workflow::async(static function () use ($mutex, &$events): void {
                $mutex->lock();
                $events[] = 'next';
                $mutex->unlock();
            });
        });

        self::assertInstanceOf(CancellationScopeInterface::class, $cancelled);

        $cancelled->cancel();
        $this->factory->tick();

        self::assertTrue($cancelled->isCancelled());
        self::assertNull($error);
        self::assertSame([], $events);

        $mutex->unlock();
        $this->flushConditions();

        self::assertSame(['cancelled', 'next'], $events);
        self::assertFalse($mutex->isLocked());
    }

    protected function setUp(): void
    {
        $this->factory = new WorkerFactoryMock(DataConverter::createDefault());
        $services = ServiceContainer::fromWorkerFactory(
            $this->factory,
            ExceptionInterceptor::createDefault(),
            new SimplePipelineProvider(),
            new StderrLogger(),
        );

        $workflow = new \stdClass();
        $prototype = new WorkflowPrototype('mutex-test', null, new \ReflectionClass($workflow));
        $instance = $this->createMockForIntersectionOfInterfaces([
            WorkflowInstanceInterface::class,
            Destroyable::class,
        ]);
        $instance->method('getQueryDispatcher')
            ->willReturn(new QueryDispatcher($prototype, $workflow));
        $instance->method('getSignalDispatcher')
            ->willReturn(new SignalDispatcher($prototype, $workflow));
        $instance->method('getUpdateDispatcher')
            ->willReturn(new UpdateDispatcher($prototype, $workflow));

        $this->context = new MutexWorkflowContext(
            $services,
            $services->client,
            $instance,
            new Input(),
            EncodedValues::empty(),
        );
        $this->context->setReadonly(false);
        $this->root = new MutexRootScope($services);
        $this->root->bind($this->context);
    }

    protected function tearDown(): void
    {
        Workflow::setCurrentContext(null);
    }

    private function startRoot(callable $handler): void
    {
        $this->root->start(
            static fn(ValuesInterface $values): mixed => $handler(),
            EncodedValues::empty(),
            false,
        );
    }

    private function flushConditions(): void
    {
        for ($i = 0; $i < 5; ++$i) {
            $this->context->resolveConditions();
            $this->factory->tick();
        }
    }
}

final class MutexWorkflowContext extends WorkflowContext
{
    public function pendingConditionCount(): int
    {
        return \array_sum(\array_map(\count(...), $this->awaits));
    }
}

final class MutexRootScope extends Scope
{
    public function bind(WorkflowContext $context): ScopeContext
    {
        $this->setContext($context);

        return $this->scopeContext;
    }
}
