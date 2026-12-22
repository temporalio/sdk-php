<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow\Process;

use Internal\Destroy\Destroyable;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use React\Promise\Deferred;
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
use Temporal\Internal\Workflow\WorkflowContext;
use Temporal\Tests\Unit\Framework\WorkerFactoryMock;
use Temporal\Worker\FeatureFlags;
use Temporal\Worker\Logger\StderrLogger;
use Temporal\Worker\Transport\Command\Server\SuccessResponse;
use Temporal\Worker\Transport\Command\Server\TickInfo;
use Temporal\Workflow;
use Temporal\Workflow\Mutex;

final class ScopeFiberRuntimeGuardTestCase extends TestCase
{
    private const UNMANAGED_SUSPENSION = 'Temporal workflow APIs that suspend execution can only be called inside a managed workflow Fiber. '
        . 'This one was called from a promise callback or another unmanaged context.';
    private const CALLBACK_SUSPENSION = 'Temporal workflow APIs that suspend execution cannot be called inside a promise callback. '
        . 'Use an API that returns a promise, for example an *Async method, '
        . 'or start the code that must wait with Workflow::async().';

    private WorkerFactoryMock $factory;
    private RuntimeGuardRootScope $root;
    private ?\Throwable $rootFailure = null;
    private bool $readOnlyCallbacksBackup;
    private bool $propagateCancellationBackup;

    public static function readOnlyCallbacksProvider(): array
    {
        return [
            'read-only callbacks' => [true],
            'writable callbacks' => [false],
        ];
    }

    public function testInvalidSuspendExceptionIsRetryableByDefault(): void
    {
        self::assertTrue(ExceptionInterceptor::createDefault()->isRetryable(new InvalidSuspendException('x')));
    }

    public function testGeneratorClosureInAsyncFailsTheCaller(): void
    {
        $this->startRoot(static function (): string {
            Workflow::async(static function (): \Generator {
                yield;
            });

            return 'done';
        });
        $this->flush();

        self::assertInstanceOf(InvalidSuspendException::class, $this->rootFailure);
        self::assertSame(
            'Generator workflow handlers are no longer supported. Call Temporal workflow APIs directly instead of yielding them.',
            $this->rootFailure->getMessage(),
        );
    }

    public function testSuspendingOnCancelHandlerFailsTheCancelCaller(): void
    {
        $gate = new Deferred();
        $this->startRoot(static function () use ($gate): string {
            $child = Workflow::async(static fn() => Workflow::await(static fn(): bool => false));
            $child->onCancel(static function () use ($gate): void {
                Workflow::await($gate->promise());
            });
            $child->cancel();

            return 'done';
        });
        $this->flush();

        self::assertInstanceOf(InvalidSuspendException::class, $this->rootFailure);
        self::assertSame(
            'Temporal workflow APIs that suspend execution cannot be called inside an onCancel handler. '
            . 'Start the cleanup that must wait with Workflow::asyncDetached().',
            $this->rootFailure->getMessage(),
        );
    }

    public function testLateOnCancelHandlerThatSuspendsFailsTheCaller(): void
    {
        FeatureFlags::$propagateCancellationToNewScopes = true;
        $gate = new Deferred();
        $this->startRoot(static function () use ($gate): string {
            $child = Workflow::async(static fn() => Workflow::await(static fn(): bool => false));
            $child->cancel();
            $child->onCancel(static function () use ($gate): void {
                Workflow::await($gate->promise());
            });

            return 'done';
        });
        $this->flush();

        self::assertInstanceOf(InvalidSuspendException::class, $this->rootFailure);
        self::assertSame(
            'Temporal workflow APIs that suspend execution cannot be called inside an onCancel handler. '
            . 'Start the cleanup that must wait with Workflow::asyncDetached().',
            $this->rootFailure->getMessage(),
        );
    }

    public function testOnCancelHandlerStartsDetachedScopeThatSuspends(): void
    {
        $this->startRoot(static function (): string {
            $child = Workflow::async(static fn() => Workflow::await(static fn(): bool => false));
            $child->onCancel(static function (): void {
                Workflow::asyncDetached(static fn() => Workflow::timer(5));
            });
            $child->cancel();

            return 'done';
        });
        $this->flush();

        self::assertNull($this->rootFailure);
        self::assertSame(['NewTimer'], $this->queuedCommandNames());
    }

    public function testScopeStartedAfterCancelRunsByDefault(): void
    {
        $child = null;
        $this->startRoot(static function () use (&$child): void {
            $child = Workflow::async(static function (): void {
                try {
                    Workflow::await(static fn(): bool => false);
                } catch (CanceledFailure) {
                    Workflow::async(static fn() => Workflow::timer(7))->await();
                }
            });
            Workflow::await(static fn(): bool => false);
        });
        $this->flush();

        $child->cancel();
        $this->flush();

        self::assertSame(['NewTimer'], $this->queuedCommandNames());
    }

    public function testCancelOfFinishedScopeLeavesNoCycle(): void
    {
        FeatureFlags::$isolateScopeContexts = true;
        $child = null;
        $this->startRoot(static function () use (&$child): void {
            $child = Workflow::async(static fn(): string => 'finished');
            Workflow::await(static fn(): bool => false);
        });
        $this->flush();

        $child->cancel();
        $released = \WeakReference::create($child);
        $child = null;

        self::assertNull($released->get());
    }

    public function testScopeBodyStartsInTheContextThatTheConditionsLeft(): void
    {
        FeatureFlags::$readOnlyWorkflowCallbacks = false;
        $this->startRoot(static function (): void {
            $trigger = false;
            $done = false;
            Workflow::async(static function () use (&$trigger, &$done): void {
                Workflow::await(static function () use (&$trigger, &$done): bool {
                    if ($trigger && !$done) {
                        $done = true;
                        Workflow::asyncDetached(static fn() => Workflow::timer(100));
                    }

                    return false;
                });
            });
            $trigger = true;
            Workflow::async(static fn() => Workflow::timer(50))->cancel();
            Workflow::await(static fn(): bool => false);
        });
        $this->flush();

        self::assertSame(['NewTimer', 'NewTimer'], $this->queuedCommandNames());
    }

    public function testAsyncLeavesTheDeepestContextOfItsStartCurrent(): void
    {
        $this->startRoot(static function (): void {
            Workflow::async(static function (): void {
                Workflow::asyncDetached(static fn() => Workflow::timer(100));
                Workflow::timer(200);
            });
            Workflow::getCurrentContext()->timer(300);
            Workflow::await(static fn(): bool => false);
        });
        $this->flush();
        $this->root->cancel();
        $this->flush();

        self::assertSame(
            [['NewTimer', ['ms' => 100000]], ['NewTimer', ['ms' => 200000]], ['NewTimer', ['ms' => 300000]]],
            $this->queuedCommands(),
        );
    }

    public function testOnCancelOfACancelledScopeLeavesItsContextCurrent(): void
    {
        FeatureFlags::$propagateCancellationToNewScopes = true;
        $this->startRoot(static function (): void {
            $scope = Workflow::async(static fn() => Workflow::timer(100));
            Workflow::timer(1);
            $scope->cancel();
            $scope->onCancel(static fn() => null);
            Workflow::getCurrentContext()->timer(300);
            Workflow::await(static fn(): bool => false);
        });
        $this->flush();
        [$scopeTimer, $rootTimer] = $this->queuedCommandIds();
        $this->factory->getClient()->dispatch(new SuccessResponse(
            EncodedValues::fromValues([null]),
            $rootTimer,
            new TickInfo(new \DateTimeImmutable()),
        ));
        $this->flush();

        self::assertSame([['Cancel', ['ids' => [$scopeTimer]]]], $this->queuedCommands());
        self::assertSame('Attempt to send request to cancelled scope', $this->rootFailure?->getMessage());
    }

    public function testBlockingCallbackOfAPromiseThatAnotherFiberResolvesPanicsTheTask(): void
    {
        $this->startRoot(static function (): void {
            $gate = new Deferred();
            $gate->promise()->then(static fn() => Workflow::timer(3));
            Workflow::async(static fn() => $gate->resolve(null));
        });
        $this->flush();

        self::assertSame([['Panic', InvalidSuspendException::class, self::CALLBACK_SUSPENSION]], $this->queuedCommandsWithFailures());
    }

    public function testBlockingCallbackPanicsTheTaskWhenTheResolverScopeIsCancelled(): void
    {
        $this->startRoot(static function (): void {
            $gate = new Deferred();
            $gate->promise()->then(static fn() => Workflow::timer(3));
            Workflow::async(static fn() => $gate->resolve(null))->cancel();
        });
        $this->flush();

        self::assertSame([['Panic', InvalidSuspendException::class, self::CALLBACK_SUSPENSION]], $this->queuedCommandsWithFailures());
    }

    public function testBlockingCallbackOfAMutexThatAnotherFiberUnlocksPanicsTheTask(): void
    {
        $this->startRoot(static function (): void {
            $mutex = new Mutex();
            $mutex->tryLock();
            $mutex->lockAsync()->then(static fn() => Workflow::timer(3));
            Workflow::async(static fn() => $mutex->unlock());
        });
        $this->flush();

        self::assertSame([['Panic', InvalidSuspendException::class, self::CALLBACK_SUSPENSION]], $this->queuedCommandsWithFailures());
    }

    public function testBlockingCallbackOfASettledPromisePanicsTheTask(): void
    {
        $this->startRoot(static function (): void {
            \React\Promise\resolve(null)->then(static fn() => Workflow::timer(3));
        });
        $this->flush();

        self::assertSame([['Panic', InvalidSuspendException::class, self::CALLBACK_SUSPENSION]], $this->queuedCommandsWithFailures());
    }

    public function testScopeAwaitInACallbackPanicsTheTask(): void
    {
        $this->startRoot(static function (): void {
            $scope = Workflow::async(static fn() => Workflow::await(static fn(): bool => false));
            \React\Promise\resolve(null)->then(static fn() => $scope->await());
        });
        $this->flush();

        self::assertSame([['Panic', InvalidSuspendException::class, self::CALLBACK_SUSPENSION]], $this->queuedCommandsWithFailures());
    }

    #[DataProvider('readOnlyCallbacksProvider')]
    public function testConditionThatSuspendsFailsTheWorkflow(bool $readOnlyCallbacks): void
    {
        FeatureFlags::$readOnlyWorkflowCallbacks = $readOnlyCallbacks;
        $this->startRoot(static function (): void {
            Workflow::await(static function (): bool {
                Workflow::timer(3);
                return true;
            });
        });
        $this->flush();

        self::assertInstanceOf(\Throwable::class, $this->rootFailure);
        self::assertSame(
            $readOnlyCallbacks
                ? 'Workflow calls that send commands are not allowed inside read-only callbacks.'
                : self::UNMANAGED_SUSPENSION,
            $this->rootFailure->getMessage(),
        );
    }

    protected function setUp(): void
    {
        $this->readOnlyCallbacksBackup = FeatureFlags::$readOnlyWorkflowCallbacks;
        $this->propagateCancellationBackup = FeatureFlags::$propagateCancellationToNewScopes;
        $this->factory = new WorkerFactoryMock(DataConverter::createDefault());
        $services = ServiceContainer::fromWorkerFactory(
            $this->factory,
            ExceptionInterceptor::createDefault(),
            new SimplePipelineProvider(),
            new StderrLogger(),
        );

        $workflow = new \stdClass();
        $prototype = new WorkflowPrototype('runtime-guard', null, new \ReflectionClass($workflow));
        $instance = $this->createMockForIntersectionOfInterfaces([
            WorkflowInstanceInterface::class,
            Destroyable::class,
        ]);
        $instance->method('getQueryDispatcher')->willReturn(new QueryDispatcher($prototype, $workflow));
        $instance->method('getSignalDispatcher')->willReturn(new SignalDispatcher($prototype, $workflow));
        $instance->method('getUpdateDispatcher')->willReturn(new UpdateDispatcher($prototype, $workflow));

        $context = new WorkflowContext($services, $services->client, $instance, new Input(), EncodedValues::empty());
        $context->setReadonly(false);
        $this->root = new RuntimeGuardRootScope($services);
        $this->root->bind($context);
        $this->root->catch(function (\Throwable $e): void {
            $this->rootFailure = $e;
        });
    }

    protected function tearDown(): void
    {
        FeatureFlags::$readOnlyWorkflowCallbacks = $this->readOnlyCallbacksBackup;
        FeatureFlags::$propagateCancellationToNewScopes = $this->propagateCancellationBackup;
        FeatureFlags::$isolateScopeContexts = false;
        Workflow::setCurrentContext(null);
    }

    private function startRoot(callable $handler): void
    {
        $this->root->start(static fn(ValuesInterface $values): mixed => $handler(), EncodedValues::empty(), false);
    }

    private function queuedCommandNames(): array
    {
        $names = [];
        foreach ($this->factory->getQueue() as $command) {
            $names[] = $command->getName();
        }

        return $names;
    }

    private function queuedCommands(): array
    {
        $commands = [];
        foreach ($this->factory->getQueue() as $command) {
            $commands[] = [$command->getName(), $command->getOptions()];
        }

        return $commands;
    }

    private function queuedCommandsWithFailures(): array
    {
        $commands = [];
        foreach ($this->factory->getQueue() as $command) {
            $commands[] = [$command->getName(), $command->getFailure()::class, $command->getFailure()->getMessage()];
        }

        return $commands;
    }

    private function queuedCommandIds(): array
    {
        $ids = [];
        foreach ($this->factory->getQueue() as $command) {
            $ids[] = $command->getID();
        }

        return $ids;
    }

    private function flush(): void
    {
        for ($i = 0; $i < 8; ++$i) {
            $this->factory->tick();
        }
    }
}

final class RuntimeGuardRootScope extends Scope
{
    public function bind(WorkflowContext $context): void
    {
        $this->setContext($context);
    }
}
