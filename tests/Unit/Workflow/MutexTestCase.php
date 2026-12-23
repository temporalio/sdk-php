<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Workflow;

use Internal\Destroy\Destroyable;
use PHPUnit\Framework\TestCase;
use React\Promise\PromiseInterface;
use React\Promise\Deferred;
use Temporal\Activity\ActivityOptions;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Exception\ExceptionInterceptor;
use Temporal\Exception\Failure\CanceledFailure;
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
use Temporal\Worker\Transport\Command\Server\SuccessResponse;
use Temporal\Worker\Transport\Command\Server\TickInfo;
use Temporal\Worker\Logger\StderrLogger;
use Temporal\Workflow;
use Temporal\Workflow\CancellationScopeInterface;
use Temporal\Workflow\Mutex;

use function React\Promise\resolve;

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

    public function testRunLockedReleasesTheMutexInTheTurnThatSettlesAReturnedPromise(): void
    {
        $mutex = new Mutex();
        $locked = [];

        $this->startRoot(static function () use ($mutex, &$locked): void {
            Workflow::getCurrentContext()->timer(9);
            Workflow::runLockedAsync($mutex, static fn(): PromiseInterface => resolve(42));
            Workflow::async(static function () use ($mutex, &$locked): void {
                for ($i = 0; $i < 3; ++$i) {
                    Workflow::await(resolve($i));
                    $locked[] = $mutex->isLocked();
                }
            });
        });
        for ($i = 0; $i < 5; ++$i) {
            $this->factory->tick();
        }

        self::assertSame([true, false, false], $locked);
    }

    public function testCancellingRunLockedCancelsARequestReturnedByTheCallable(): void
    {
        $scope = null;

        $this->startRoot(static function () use (&$scope): void {
            $scope = Workflow::runLockedAsync(
                new Mutex(),
                static fn(): PromiseInterface => Workflow::getCurrentContext()->timer(5),
            );
            $scope->catch(static fn(): null => null);
            Workflow::await(static fn(): bool => false);
        });
        $this->factory->tick();
        $this->pullQueuedCommands();

        $scope->cancel();
        $this->factory->tick();

        self::assertSame(['Cancel'], $this->queuedCommandNames());
    }

    public function testCancellingRunLockedCancelsARequestThatTheCallableStartsBeforeItReturnsAValue(): void
    {
        $scope = null;

        $this->startRoot(static function () use (&$scope): void {
            $scope = Workflow::runLockedAsync(new Mutex(), static function (): int {
                Workflow::getCurrentContext()->timer(5)->catch(static fn(): null => null);

                return 42;
            });
            Workflow::await(static fn(): bool => false);
        });
        $this->factory->tick();
        $this->pullQueuedCommands();

        $scope->cancel();
        $this->factory->tick();

        self::assertSame(['Cancel'], $this->queuedCommandNames());
    }

    public function testCancellingRunLockedAfterABlockingCallableReturnsAValueLeavesItsRequest(): void
    {
        $gate = new Deferred();
        $scope = null;

        $this->startRoot(static function () use ($gate, &$scope): void {
            $scope = Workflow::runLockedAsync(new Mutex(), static function () use ($gate): int {
                Workflow::await($gate->promise());
                Workflow::getCurrentContext()->timer(5)->catch(static fn(): null => null);

                return 42;
            });
            Workflow::await(static fn(): bool => false);
        });
        $this->factory->tick();
        $gate->resolve(null);
        $this->factory->tick();
        $this->pullQueuedCommands();

        $scope->cancel();
        $this->factory->tick();

        self::assertSame([], $this->queuedCommandNames());
    }

    public function testCancellingRunLockedAfterACallableWaitsOnATrueConditionLeavesItsRequest(): void
    {
        $scope = null;

        $this->startRoot(static function () use (&$scope): void {
            $scope = Workflow::runLockedAsync(new Mutex(), static function (): int {
                Workflow::await(static fn(): bool => true);
                Workflow::getCurrentContext()->timer(5)->catch(static fn(): null => null);

                return 42;
            });
            Workflow::await(static fn(): bool => false);
        });
        $this->factory->tick();
        $this->pullQueuedCommands();

        $scope->cancel();
        $this->factory->tick();

        self::assertSame([], $this->queuedCommandNames());
    }

    public function testCancellingRunLockedRunsAUserCancelHookBeforeTheRequestCancel(): void
    {
        $scope = null;

        $this->startRoot(static function () use (&$scope): void {
            Workflow::getCurrentContext()->timer(9);
            $scope = Workflow::runLockedAsync(
                new Mutex(),
                static fn(): PromiseInterface => Workflow::getCurrentContext()->timer(5),
            );
            $scope->onCancel(static function (): void {
                Workflow::asyncDetached(static fn() => Workflow::timer(7));
            });
            $scope->catch(static fn(): null => null);
            Workflow::await(static fn(): bool => false);
        });
        $this->flushConditions();
        $this->pullQueuedCommands();

        $scope->cancel();
        $this->factory->tick();

        self::assertSame(['NewTimer', 'Cancel'], $this->queuedCommandNames());
    }

    public function testRunLockedCancelledWhileWaitingForTheLockSendsNoRequestFromTheCallable(): void
    {
        $mutex = new Mutex();
        $scope = null;
        $error = null;

        $this->startRoot(static function () use ($mutex, &$scope, &$error): void {
            $mutex->tryLock();
            $scope = Workflow::runLockedAsync(
                $mutex,
                static fn(): PromiseInterface => Workflow::getCurrentContext()->timer(5),
            );
            $scope->catch(static function (\Throwable $reason) use (&$error): void {
                $error = $reason;
            });
            Workflow::await(static fn(): bool => false);
        });
        $this->factory->tick();
        $scope->cancel();
        $mutex->unlock();
        $this->flushConditions();

        self::assertSame([], $this->queuedCommandNames());
        self::assertInstanceOf(CanceledFailure::class, $error);
    }

    public function testRunLockedReleasesTheMutexBeforeConditionsSeeTheSettledPromise(): void
    {
        $mutex = new Mutex();
        $ready = false;
        $log = [];

        $this->startRoot(static function () use ($mutex, &$ready, &$log): void {
            Workflow::getCurrentContext()->timer(9);
            Workflow::async(static function () use ($mutex, &$ready, &$log): void {
                Workflow::await(static function () use ($mutex, &$ready): bool {
                    return $ready && $mutex->isLocked();
                });
                $log[] = 'condition';
            });
            Workflow::runLockedAsync($mutex, static function () use (&$ready): PromiseInterface {
                return Workflow::getCurrentContext()->timer(5)->then(static function () use (&$ready): void {
                    $ready = true;
                });
            })->await();
            $log[] = 'after runLocked';
        });
        $this->factory->tick();
        $timerIds = [];
        foreach ($this->factory->getQueue() as $command) {
            $timerIds[] = $command->getID();
        }
        $timerId = $timerIds[1];
        $this->pullQueuedCommands();

        $this->factory->getClient()->dispatch(
            new SuccessResponse(EncodedValues::empty(), $timerId, new TickInfo(new \DateTimeImmutable())),
        );
        for ($i = 0; $i < 5; ++$i) {
            $this->factory->tick();
        }

        self::assertSame(['after runLocked'], $log);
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
            self::fail('Expected the contended lock outside a workflow Fiber to throw.');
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

    private function pullQueuedCommands(): void
    {
        $queue = $this->factory->getQueue();
        $ids = [];
        foreach ($queue as $command) {
            $ids[] = $command->getID();
        }

        foreach ($ids as $id) {
            $queue->pull($id);
        }
    }

    /**
     * @return list<string>
     */
    private function queuedCommandNames(): array
    {
        $names = [];
        foreach ($this->factory->getQueue() as $command) {
            $names[] = $command->getName();
        }

        return $names;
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
