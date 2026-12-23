<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow\Process;

use Internal\Destroy\Destroyable;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use React\Promise\Deferred;
use React\Promise\PromiseInterface;
use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;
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
use Temporal\Internal\Transport\Request\NewTimer;
use Temporal\Internal\Workflow\Input;
use Temporal\Internal\Workflow\Process\DeferredFiber;
use Temporal\Internal\Workflow\Process\Scope;
use Temporal\Internal\Workflow\WorkflowContext;
use Temporal\Tests\Unit\Framework\WorkerFactoryMock;
use Temporal\Worker\FeatureFlags;
use Temporal\Worker\Logger\StderrLogger;
use Temporal\Worker\Transport\Command\Server\FailureResponse;
use Temporal\Worker\Transport\Command\Server\SuccessResponse;
use Temporal\Worker\Transport\Command\Server\TickInfo;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\AwaitOptions;
use Temporal\Workflow\Mutex;


final class ScopeFiberRuntimeGuardTestCase extends TestCase
{
    private const UNMANAGED_SUSPENSION = 'Temporal workflow APIs that suspend execution can only be called inside a managed workflow Fiber. '
        . 'This one was called from a promise callback or another unmanaged context.';
    private const CALLBACK_SUSPENSION = 'Temporal workflow APIs that suspend execution cannot be called inside a promise callback. '
        . 'Use an API that returns a promise, for example an *Async method, '
        . 'or start the code that must wait with Workflow::async().';
    private const LIBRARY_CALLBACK = 'Temporal workflow APIs that suspend execution cannot be called inside a callback '
        . 'of a React\\Promise promise. Wrap the promise with Temporal\\Promise::resolve($promise)->then(...), '
        . 'or start the code that must wait with Workflow::async() inside the callback.';
    private const ENABLE_BLOCKING_CALLBACKS = ' To call it inside a callback of a promise that the SDK returns, '
        . 'set Temporal\\Worker\\FeatureFlags::$allowBlockingPromiseCallbacks to true.';
    private const ON_CANCEL_SUSPENSION = 'Temporal workflow APIs that suspend execution cannot be called inside an onCancel handler. '
        . 'Start the cleanup that must wait with Workflow::asyncDetached().';

    private WorkerFactoryMock $factory;
    private RuntimeGuardRootScope $root;
    private ?\Throwable $rootFailure = null;
    private bool $readOnlyCallbacksBackup;
    private bool $propagateCancellationBackup;
    private bool $allowBlockingPromiseCallbacksBackup;

    public static function isolateScopeContextsProvider(): array
    {
        return [
            'shared contexts' => [false],
            'isolated contexts' => [true],
        ];
    }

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

    public function testBlockingCallbackOfARawPromisePanicsTheTask(): void
    {
        $this->startRoot(static function (): void {
            $gate = new Deferred();
            $gate->promise()->then(static fn() => Workflow::timer(3));
            Workflow::async(static fn() => $gate->resolve(null));
        });
        $this->flush();

        self::assertSame([['Panic', self::LIBRARY_CALLBACK]], \array_values($this->drainRequests()));
    }

    public function testBlockingCallbackOfAMutexThatAnotherFiberUnlocksRuns(): void
    {
        $this->startRoot(static function (): void {
            $mutex = new Mutex();
            $mutex->tryLock();
            $mutex->lockAsync()->then(static fn() => Workflow::timer(3));
            Workflow::async(static fn() => $mutex->unlock());
        });
        $this->flush();

        self::assertSame([['NewTimer', 3000]], \array_values($this->drainRequests()));
    }

    public function testBlockingCallbackThatACancelHandlerSettlesPanicsTheTask(): void
    {
        $this->startRoot(static function (): void {
            $mutex = new Mutex();
            $mutex->tryLock();
            $mutex->lockAsync()->then(static fn() => Workflow::timer(3));
            $scope = Workflow::async(static fn() => Workflow::await(static fn(): bool => false));
            $scope->onCancel(static fn() => $mutex->unlock());
            $scope->cancel();
        });
        $this->flush();

        self::assertSame([['Panic', self::CALLBACK_SUSPENSION]], \array_values($this->drainRequests()));
    }

    public function testBlockingCallbackOfARawRequestThatTheLoopSettlesPanicsTheTask(): void
    {
        $this->startRoot(static function (): void {
            Workflow::getCurrentContext()
                ->request(new NewTimer(AwaitOptions::new(1)))
                ->then(static fn() => Workflow::timer(3));
            Workflow::timer(2);
        });
        $this->flush();
        [$rawTimer] = \array_keys($this->drainRequests());
        $this->respond($rawTimer);
        $this->flush();

        self::assertSame([['Panic', self::UNMANAGED_SUSPENSION]], \array_values($this->drainRequests()));
    }

    public function testBlockingCallbacksOfAnActivityRunWhileTheWorkflowContinues(): void
    {
        $this->startRoot(static function (): void {
            $activities = Workflow::newActivityStub(
                CallbackActivity::class,
                ActivityOptions::new()->withStartToCloseTimeout(10),
            );
            self::activity()->then(static function () use ($activities): void {
                Workflow::timer(5);
                $activities->second();
            });
            Workflow::timer(1);
            Workflow::timer(2);
        });
        $this->flush();
        [$activity, $rootTimer] = \array_keys($this->drainRequests());
        $this->respond($activity);
        $this->respond($rootTimer);
        $this->flush();
        [$callbackTimer, $secondTimer] = \array_keys($this->drainRequests());
        $this->respond($callbackTimer);
        $this->flush();

        self::assertSame([['ExecuteActivity', 'CallbackActivity.second']], \array_values($this->drainRequests()));
        self::assertNotSame($callbackTimer, $secondTimer);
    }

    public function testBlockingCallbackWaitsForAConditionThatTheAwaitingWorkflowSets(): void
    {
        $this->startRoot(static function (): void {
            $done = false;
            $activity = self::activity();
            $callback = $activity->then(static function () use (&$done): void {
                Workflow::await(static function () use (&$done): bool {
                    return $done;
                });
            });
            Workflow::await($activity);
            $done = true;
            Workflow::await($callback);
            Workflow::timer(9);
        });
        $this->flush();
        $this->respond(\array_key_first($this->drainRequests()));
        $this->flush();

        self::assertSame([['NewTimer', 9000]], \array_values($this->drainRequests()));
    }

    public function testFlagThatAResumedCallbackSetsWakesTheAwaitingWorkflow(): void
    {
        $this->startRoot(static function (): void {
            $done = false;
            (new Mutex())->lockAsync()->then(static function () use (&$done): void {
                Workflow::timer(5);
                $done = true;
            });
            Workflow::await(static function () use (&$done): bool {
                return $done;
            });
            Workflow::timer(9);
        });
        $this->flush();
        $this->respond(\array_key_first($this->drainRequests()));
        $this->flush();

        self::assertSame([['NewTimer', 9000]], \array_values($this->drainRequests()));
    }

    public function testCallbackThatAwaitsACancelledScopeGetsTheCancellation(): void
    {
        $caught = null;
        $this->startRoot(static function () use (&$caught): void {
            $scope = Workflow::async(static function (): void {
                try {
                    Workflow::timer(5);
                } catch (CanceledFailure) {
                    Workflow::await(static fn(): bool => false);
                }
            });
            $scope->cancel();
            Workflow::await((new Mutex())->lockAsync()->then(static function () use ($scope, &$caught): void {
                try {
                    $scope->await();
                } catch (CanceledFailure $e) {
                    $caught = $e::class;
                }
            }));
        });
        $this->flush();

        self::assertSame(CanceledFailure::class, $caught);
    }

    public function testBlockingCallbackRunsAfterManyAwaitsOfNestedScopes(): void
    {
        $this->startRoot(static function (): void {
            for ($i = 0; $i < 70; ++$i) {
                Workflow::async(static fn() => Workflow::async(static fn(): string => 'inner'))->await();
            }
            Promise::resolve(1)->then(static fn() => Workflow::timer(3));
        });
        $this->flush();

        self::assertSame([['NewTimer', 3000]], \array_values($this->drainRequests()));
    }

    public function testSecondCallbackRunsWhileTheFirstCallbackWaits(): void
    {
        $this->startRoot(static function (): void {
            $activity = self::activity();
            $activity->then(static fn() => Workflow::timer(5));
            $activity->then(static fn() => Workflow::getCurrentContext()->timer(6));
        });
        $this->flush();
        $this->respond(\array_key_first($this->drainRequests()));
        $this->flush();

        self::assertSame([['NewTimer', 5000], ['NewTimer', 6000]], \array_values($this->drainRequests()));
    }

    public function testNextCallbackOfAChainGetsTheResultOfABlockingCallback(): void
    {
        $this->startRoot(static function (): void {
            self::activity()
                ->then(static function (): int {
                    Workflow::timer(5);
                    return 7;
                })
                ->then(static fn(int $seconds) => Workflow::getCurrentContext()->timer($seconds));
        });
        $this->flush();
        $this->respond(\array_key_first($this->drainRequests()));
        $this->flush();
        $this->respond(\array_key_first($this->drainRequests()));
        $this->flush();

        self::assertSame([['NewTimer', 7000]], \array_values($this->drainRequests()));
    }

    public function testChainFollowsThePromiseThatABlockingCallbackReturns(): void
    {
        $this->startRoot(static function (): void {
            self::activity()
                ->then(static function (): PromiseInterface {
                    Workflow::timer(5);
                    return Workflow::getCurrentContext()->timer(6);
                })
                ->then(static fn() => Workflow::getCurrentContext()->timer(7));
        });
        $this->flush();
        $this->respond(\array_key_first($this->drainRequests()));
        $this->flush();
        $this->respond(\array_key_first($this->drainRequests()));
        $this->flush();
        $sixSeconds = $this->drainRequests();
        $this->respond(\array_key_first($sixSeconds));
        $this->flush();

        self::assertSame([['NewTimer', 6000]], \array_values($sixSeconds));
        self::assertSame([['NewTimer', 7000]], \array_values($this->drainRequests()));
    }

    public function testBlockingCallbackThatThrowsRejectsTheChainWithItsException(): void
    {
        $thrown = new \RuntimeException('callback failure');
        $caught = null;
        $this->startRoot(static function () use ($thrown, &$caught): void {
            self::activity()
                ->then(static function () use ($thrown): void {
                    Workflow::timer(5);
                    throw $thrown;
                })
                ->catch(static function (\Throwable $e) use (&$caught): void {
                    $caught = $e;
                });
        });
        $this->flush();
        $this->respond(\array_key_first($this->drainRequests()));
        $this->flush();
        $this->respond(\array_key_first($this->drainRequests()));
        $this->flush();

        self::assertSame($thrown, $caught);
    }

    public function testBlockingCallbackOfAScopeRuns(): void
    {
        $this->startRoot(static function (): void {
            Workflow::async(static fn() => Workflow::timer(1))->then(static fn() => Workflow::timer(3));
        });
        $this->flush();
        $this->respond(\array_key_first($this->drainRequests()));
        $this->flush();

        self::assertSame([['NewTimer', 3000]], \array_values($this->drainRequests()));
    }

    public function testCancelOfTheScopeOfAWaitingCallbackCancelsItsRequest(): void
    {
        $caught = null;
        $this->startRoot(static function () use (&$caught): void {
            $scope = Workflow::async(static function () use (&$caught): void {
                self::activity()
                    ->then(static fn() => Workflow::timer(5))
                    ->catch(static function (CanceledFailure $e) use (&$caught): void {
                        $caught = $e->getOriginalMessage();
                    });
                Workflow::await(static fn(): bool => false);
            });
            Workflow::timer(1);
            $scope->cancel();
        });
        $this->flush();
        [$activity, $rootTimer] = \array_keys($this->drainRequests());
        $this->respond($activity);
        $this->flush();
        $callbackTimer = \array_key_first($this->drainRequests());
        $this->respond($rootTimer);
        $this->flush();
        $cancel = $this->drainRequests();
        $this->factory->getClient()->dispatch(new FailureResponse(
            new CanceledFailure('timer canceled'),
            $callbackTimer,
            new TickInfo(new \DateTimeImmutable()),
        ));
        $this->flush();

        self::assertSame([['Cancel', [$callbackTimer]]], \array_values($cancel));
        self::assertSame('timer canceled', $caught);
    }

    public function testCallbackThatAGarbageCollectedDestructorAddsRuns(): void
    {
        DeferredFiber::releaseIdleFibers();
        $ran = false;
        $this->startRoot(static function () use (&$ran): void {
            $settled = (new Mutex())->lockAsync();
            $object = new CallbackInDestructor(static function () use ($settled, &$ran): void {
                $settled->then(static function () use (&$ran): void {
                    $ran = true;
                });
            });
            $object->cycle = $object;
            unset($object);
            \gc_collect_cycles();
        });

        self::assertNull($this->rootFailure);
        self::assertTrue($ran);
    }

    #[DataProvider('readOnlyCallbacksProvider')]
    public function testCallbackInAQueryRunsInlineAndThrows(bool $readOnlyCallbacks): void
    {
        FeatureFlags::$readOnlyWorkflowCallbacks = $readOnlyCallbacks;
        $caught = null;
        $this->startRoot(static function () use (&$caught): void {
            $settled = (new Mutex())->lockAsync();
            Workflow::getCurrentContext()->runReadOnly(static function () use ($settled, &$caught): void {
                $settled->then(static function () use (&$caught): void {
                    try {
                        Workflow::timer(3);
                    } catch (\Throwable $e) {
                        $caught = $e->getMessage();
                    }
                });
            });
        });
        $this->flush();

        self::assertSame([], $this->drainRequests());
        self::assertSame(
            $readOnlyCallbacks
                ? 'Workflow calls that send commands are not allowed inside read-only callbacks.'
                : self::UNMANAGED_SUSPENSION,
            $caught,
        );
    }

    public function testBlockingCallbackAfterAFinallyRuns(): void
    {
        $this->startRoot(static function (): void {
            Workflow::async(static fn(): int => 1)
                ->finally(static fn() => null)
                ->then(static fn() => Workflow::timer(2));
        });
        $this->flush();

        self::assertSame([['NewTimer', 2000]], \array_values($this->drainRequests()));
    }

    public function testBlockingCallbackAfterACatchOfAnotherTypeRuns(): void
    {
        $this->startRoot(static function (): void {
            Workflow::async(static function (): never {
                throw new \UnexpectedValueException('scope failure');
            })
                ->catch(static fn(\LogicException $e) => null)
                ->catch(static fn() => Workflow::timer(2));
        });
        $this->flush();

        self::assertSame([['NewTimer', 2000]], \array_values($this->drainRequests()));
    }

    public function testBlockingReducerRuns(): void
    {
        $this->startRoot(static function (): void {
            Promise::reduce([Workflow::async(static fn(): int => 1)], static function (int $carry, int $value): int {
                Workflow::timer(3);
                return $carry + $value;
            }, 0);
        });
        $this->flush();

        self::assertSame([['NewTimer', 3000]], \array_values($this->drainRequests()));
    }

    public function testResolverThatHandlesBothResultsFulfillsWithTheReason(): void
    {
        $failure = new \DomainException('scope failure');
        $result = null;
        $this->startRoot(static function () use ($failure, &$result): void {
            $scope = Workflow::async(static function () use ($failure): never {
                throw $failure;
            });
            (new \React\Promise\Promise(static function (callable $resolve) use ($scope): void {
                $scope->then($resolve, $resolve);
            }))->then(static function (mixed $value) use (&$result): void {
                $result = $value;
            });
        });
        $this->flush();

        self::assertSame($failure, $result);
    }

    public function testRejecterAsTheResultCallbackLeavesThePromisePending(): void
    {
        $state = 'pending';
        $this->startRoot(static function () use (&$state): void {
            (new \React\Promise\Promise(static function (callable $resolve, callable $reject): void {
                (new Mutex())->lockAsync()->then($reject);
            }))->then(
                static function () use (&$state): void {
                    $state = 'fulfilled';
                },
                static function () use (&$state): void {
                    $state = 'rejected';
                },
            );
        });
        $this->flush();

        self::assertSame('pending', $state);
    }

    public function testUnhandledRejectionOfACallbackGoesToTheRejectionHandler(): void
    {
        $reported = [];
        \React\Promise\set_rejection_handler(static function (\Throwable $e) use (&$reported): void {
            $reported[] = $e->getMessage();
        });
        try {
            $this->startRoot(static function (): void {
                Workflow::async(static fn(): int => 1)->then(static function (): never {
                    throw new \DomainException('lost');
                });
            });
            $this->flush();
        } finally {
            \React\Promise\set_rejection_handler(null);
        }

        self::assertSame(['lost'], $reported);
    }

    public function testCallbacksNestedDeeperThanTheLimitRunInTheFiberOfTheDeepestCallback(): void
    {
        $fibers = [];
        $this->startRoot(static function () use (&$fibers): void {
            $settled = (new Mutex())->lockAsync();
            $nest = static function () use (&$nest, &$fibers, $settled): void {
                $fibers[] = \spl_object_id(\Fiber::getCurrent());
                if (\count($fibers) < 70) {
                    $settled->then($nest);
                }
            };
            $settled->then($nest);
        });
        $this->flush();

        self::assertCount(70, $fibers);
        self::assertCount(64, \array_unique($fibers));
    }

    public function testBlockingCallbackNestedDeeperThanTheLimitPanicsTheTask(): void
    {
        $this->startRoot(static function (): void {
            $settled = (new Mutex())->lockAsync();
            $wait = static fn() => Workflow::timer(3);
            $depth = 0;
            $nest = static function () use (&$nest, &$depth, $settled, $wait): void {
                if (++$depth > 64) {
                    $wait();
                    return;
                }
                $settled->then($nest);
            };
            $settled->then($nest);
        });
        $this->flush();

        self::assertSame([['Panic', InvalidSuspendException::class, self::CALLBACK_SUSPENSION]], $this->queuedCommandsWithFailures());
    }

    public function testCallbackThatResolvesAndRejectsWithRejecterRejectsWithTheReason(): void
    {
        $failure = new \DomainException('scope failure');
        $result = null;
        $this->startRoot(static function () use ($failure, &$result): void {
            $scope = Workflow::async(static function () use ($failure): never {
                throw $failure;
            });
            (new \React\Promise\Promise(static function (callable $resolve, callable $reject) use ($scope): void {
                $scope->then($reject, $reject);
            }))->then(null, static function (\Throwable $e) use (&$result): void {
                $result = $e;
            });
        });
        $this->flush();

        self::assertSame($failure, $result);
    }

    public function testResolverInAFinallyLeavesTheOtherCallbacksRunning(): void
    {
        $after = null;
        $this->startRoot(static function () use (&$after): void {
            $scope = Workflow::async(static function (): string {
                Workflow::timer(1);
                return 'value';
            });
            new \React\Promise\Promise(static function (callable $resolve) use ($scope): void {
                $scope->finally($resolve);
            });
            $scope->then(static function (string $value) use (&$after): void {
                $after = $value;
            });
        });
        $this->flush();
        $this->respond(\array_key_first($this->drainRequests()));
        $this->flush();

        self::assertSame('value', $after);
    }

    public function testUnhandledRejectionOfOneOfTwoBranchesGoesToTheRejectionHandler(): void
    {
        $reported = [];
        \React\Promise\set_rejection_handler(static function (\Throwable $e) use (&$reported): void {
            $reported[] = $e->getMessage();
        });
        try {
            $this->startRoot(static function (): void {
                $scope = Workflow::async(static function (): never {
                    Workflow::timer(1);
                    throw new \DomainException('branch');
                });
                $scope->then(static fn() => null);
                $scope->catch(static fn() => null);
            });
            $this->flush();
            $this->respond(\array_key_first($this->drainRequests()));
            $this->flush();
            \gc_collect_cycles();
        } finally {
            \React\Promise\set_rejection_handler(null);
        }

        self::assertSame(['branch'], $reported);
    }

    public function testUnhandledRejectionAfterAFinallyGoesToTheRejectionHandler(): void
    {
        $reported = [];
        \React\Promise\set_rejection_handler(static function (\Throwable $e) use (&$reported): void {
            $reported[] = $e->getMessage();
        });
        try {
            $this->startRoot(static function (): void {
                Workflow::async(static fn(): int => 1)
                    ->then(static function (): never {
                        throw new \DomainException('finally');
                    })
                    ->finally(static fn() => null);
            });
            $this->flush();
        } finally {
            \React\Promise\set_rejection_handler(null);
        }

        self::assertSame(['finally'], $reported);
    }

    public function testBlockingCallbackOfAnActivityThatACancelHandlerTickSettlesRuns(): void
    {
        $this->startRoot(static function (): void {
            $mutex = new Mutex();
            $mutex->tryLock();
            $scope = Workflow::async(static function () use ($mutex): void {
                try {
                    $mutex->lock();
                } catch (\Throwable) {
                }
            });
            $scope->onCancel(static fn() => $mutex->unlock());
            Workflow::asyncDetached(static function (): void {
                self::activity()->then(static fn() => Workflow::timer(3));
                Workflow::await(static fn(): bool => false);
            });
            Workflow::await(static fn(): bool => false);
        });
        $this->flush();
        $this->respond(\array_key_first($this->drainRequests()));
        $this->root->cancel();
        $this->flush();

        self::assertSame([['NewTimer', 3000]], \array_values($this->drainRequests()));
    }

    public function testBlockingCallbackOfARawSettledPromisePanicsTheTask(): void
    {
        $this->startRoot(static function (): void {
            \React\Promise\resolve(null)->then(static fn() => Workflow::timer(3));
            Workflow::timer(4);
        });
        $this->flush();

        self::assertSame(
            [['Panic', self::LIBRARY_CALLBACK], ['NewTimer', 4000]],
            \array_values($this->drainRequests()),
        );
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

    #[DataProvider('isolateScopeContextsProvider')]
    public function testCallbackThatAwaitedAScopeWaitsNextInItsHostScope(bool $isolateScopeContexts): void
    {
        FeatureFlags::$isolateScopeContexts = $isolateScopeContexts;
        $this->startRoot(static function (): void {
            $host = Workflow::async(static function (): void {
                (new Mutex())->lockAsync()->then(static function (): void {
                    Workflow::async(static fn() => Workflow::timer(1))->await();
                    Workflow::timer(2);
                });
                Workflow::await(static fn(): bool => false);
            });
            Workflow::timer(9);
            $host->cancel();
            Workflow::await(static fn(): bool => false);
        });
        $this->flush();
        $timers = \array_flip(\array_map(static fn(array $request): int => $request[1], $this->drainRequests()));
        $this->respond($timers[1000]);
        $this->flush();
        $callbackTimer = \array_key_first($this->drainRequests());
        $this->respond($timers[9000]);
        $this->flush();

        self::assertSame([['Cancel', [$callbackTimer]]], \array_values($this->drainRequests()));
    }

    #[DataProvider('isolateScopeContextsProvider')]
    public function testCallbackThatStartedADetachedScopeWaitsNextInItsHostScope(bool $isolateScopeContexts): void
    {
        FeatureFlags::$isolateScopeContexts = $isolateScopeContexts;
        $this->startRoot(static function (): void {
            $host = Workflow::async(static function (): void {
                (new Mutex())->lockAsync()->then(static function (): void {
                    Workflow::asyncDetached(static fn(): string => 'detached');
                    Workflow::timer(1);
                    Workflow::timer(2);
                });
                Workflow::await(static fn(): bool => false);
            });
            Workflow::timer(9);
            $host->cancel();
            Workflow::await(static fn(): bool => false);
        });
        $this->flush();
        $timers = \array_flip(\array_map(static fn(array $request): int => $request[1], $this->drainRequests()));
        $this->respond($timers[1000]);
        $this->flush();
        $callbackTimer = \array_key_first($this->drainRequests());
        $this->respond($timers[9000]);
        $this->flush();

        self::assertSame([['Cancel', [$callbackTimer]]], \array_values($this->drainRequests()));
    }

    public function testSdkPromiseIsTheLibraryPromiseWithTheFlagOff(): void
    {
        FeatureFlags::$allowBlockingPromiseCallbacks = false;
        $class = null;
        $this->startRoot(static function () use (&$class): void {
            $class = self::activity()::class;
        });

        self::assertSame(\React\Promise\Promise::class, $class);
    }

    public function testCancelOfADeferredThatAdoptsAnSdkPromiseCallsItsCancellerWithTheFlagOff(): void
    {
        FeatureFlags::$allowBlockingPromiseCallbacks = false;
        $cancelled = false;
        $this->startRoot(static function () use (&$cancelled): void {
            $deferred = new Deferred(static function () use (&$cancelled): void {
                $cancelled = true;
            });
            $deferred->resolve(self::activity());
            $deferred->promise()->cancel();
        });

        self::assertTrue($cancelled);
    }

    public function testBlockingCallbackOfAnActivityPanicsTheTaskWithTheFlagOff(): void
    {
        FeatureFlags::$allowBlockingPromiseCallbacks = false;
        $this->startRoot(static function (): void {
            self::activity()->then(static fn() => Workflow::timer(3));
            Workflow::timer(2);
        });
        $this->flush();
        $this->respond(\array_key_first($this->drainRequests()));
        $this->flush();

        self::assertSame(
            [['Panic', self::UNMANAGED_SUSPENSION . self::ENABLE_BLOCKING_CALLBACKS]],
            \array_values($this->drainRequests()),
        );
    }

    public function testBlockingCallbackOfAMutexThatAFiberUnlocksPanicsTheTaskWithTheFlagOff(): void
    {
        FeatureFlags::$allowBlockingPromiseCallbacks = false;
        $this->startRoot(static function (): void {
            $mutex = new Mutex();
            $mutex->tryLock();
            $mutex->lockAsync()->then(static fn() => Workflow::timer(3));
            $mutex->unlock();
        });
        $this->flush();

        self::assertSame(
            [['Panic', self::LIBRARY_CALLBACK . self::ENABLE_BLOCKING_CALLBACKS]],
            \array_values($this->drainRequests()),
        );
    }

    public function testBlockingCallbackOfAScopeThatCompletesInAFiberPanicsTheTaskWithTheFlagOff(): void
    {
        FeatureFlags::$allowBlockingPromiseCallbacks = false;
        $this->startRoot(static function (): void {
            $gate = new Deferred();
            Workflow::async(static fn() => Workflow::await($gate->promise()))
                ->then(static fn() => Workflow::timer(3));
            $gate->resolve(null);
        });
        $this->flush();

        self::assertSame(
            [['Panic', self::UNMANAGED_SUSPENSION . self::ENABLE_BLOCKING_CALLBACKS]],
            \array_values($this->drainRequests()),
        );
    }

    public function testBlockingCallbackOfAConditionPanicsTheTaskWithTheFlagOff(): void
    {
        FeatureFlags::$allowBlockingPromiseCallbacks = false;
        $this->startRoot(static function (): void {
            $ready = false;
            Workflow::getCurrentContext()
                ->await(static function () use (&$ready): bool {
                    return $ready;
                })
                ->then(static fn() => Workflow::timer(3));
            $ready = true;
        });
        $this->flush();

        self::assertSame(
            [['Panic', self::UNMANAGED_SUSPENSION . self::ENABLE_BLOCKING_CALLBACKS]],
            \array_values($this->drainRequests()),
        );
    }

    public function testBlockingCallbackThatACancelHandlerSettlesPanicsTheTaskWithTheFlagOff(): void
    {
        FeatureFlags::$allowBlockingPromiseCallbacks = false;
        $this->startRoot(static function (): void {
            $deferred = new Deferred();
            $deferred->promise()->then(static fn() => Workflow::timer(3));
            $scope = Workflow::async(static fn() => Workflow::await(static fn(): bool => false));
            $scope->onCancel(static fn() => $deferred->resolve(null));
            $scope->cancel();
        });
        $this->flush();

        self::assertSame([['Panic', self::ON_CANCEL_SUSPENSION]], \array_values($this->drainRequests()));
    }

    public static function masterCallbackProvider(): iterable
    {
        yield 'timer after async' => [
            static function (): void {
                Workflow::async(static fn() => 'x')->then(static fn() => Workflow::timer(3));
            },
            [['NewTimer', 3000]],
        ];
        yield 'activity after async' => [
            static function (): void {
                Workflow::async(static fn() => 'x')->then(static fn() => Workflow::newUntypedActivityStub(
                    ActivityOptions::new()->withStartToCloseTimeout(10),
                )->execute('B'));
            },
            [['ExecuteActivity', 'B']],
        ];
        yield 'timer after all' => [
            static function (): void {
                Promise::all([Workflow::async(static fn() => 'x')])->then(static fn() => Workflow::timer(3));
            },
            [['NewTimer', 3000]],
        ];
        yield 'timer in map' => [
            static function (): void {
                Promise::map([1, 2], static fn(int $n) => Workflow::timer($n));
            },
            [['NewTimer', 1000], ['NewTimer', 2000]],
        ];
        yield 'timer after a wrapped deferred' => [
            static function (): void {
                $deferred = new Deferred();
                Promise::resolve($deferred->promise())->then(static fn() => Workflow::timer(3));
                $deferred->resolve(null);
                Workflow::async(static fn() => Workflow::timer(5));
            },
            [['NewTimer', 3000], ['NewTimer', 5000]],
        ];
        yield 'condition after a wrapped deferred' => [
            static function (): void {
                $done = false;
                $deferred = new Deferred();
                Promise::resolve($deferred->promise())
                    ->then(static function () use (&$done): void {
                        Workflow::await(static function () use (&$done): bool {
                            return $done;
                        });
                    })
                    ->then(static fn() => Workflow::timer(3));
                $deferred->resolve(null);
                $done = true;
                Workflow::async(static fn() => Workflow::timer(5));
            },
            [['NewTimer', 5000], ['NewTimer', 3000]],
        ];
        yield 'async in a deferred callback' => [
            static function (): void {
                $deferred = new Deferred();
                $deferred->promise()->then(static fn() => Workflow::async(static fn() => Workflow::timer(3)));
                $deferred->resolve(null);
                Workflow::async(static fn() => Workflow::timer(5));
            },
            [['NewTimer', 3000], ['NewTimer', 5000]],
        ];
    }

    public static function ownDeferredCallbackProvider(): iterable
    {
        yield 'timer' => [
            static function (): void {
                $deferred = new Deferred();
                $deferred->promise()->then(static fn() => Workflow::timer(3));
                $deferred->resolve(null);
                Workflow::async(static fn() => Workflow::timer(5));
            },
        ];
        yield 'condition' => [
            static function (): void {
                $done = false;
                $deferred = new Deferred();
                $deferred->promise()
                    ->then(static function () use (&$done): void {
                        Workflow::await(static function () use (&$done): bool {
                            return $done;
                        });
                    })
                    ->then(static fn() => Workflow::timer(3));
                $deferred->resolve(null);
                $done = true;
                Workflow::async(static fn() => Workflow::timer(5));
            },
        ];
    }

    public function testBlockingCallOfARawCallbackBehindManyHelperFramesPanicsTheTask(): void
    {
        $this->startRoot(static function (): void {
            $deferred = new Deferred();
            $deferred->promise()->then(static fn() => self::timerBehindHelperFrames(20));
            $deferred->resolve(null);
        });
        $this->flush();

        self::assertSame([['Panic', self::LIBRARY_CALLBACK]], \array_values($this->drainRequests()));
    }

    #[DataProvider('masterCallbackProvider')]
    public function testBlockingCallbackSendsTheCommandsOfMaster(\Closure $body, array $commands): void
    {
        $this->startRoot($body);
        $this->flush();

        self::assertSame($commands, \array_values($this->drainRequests()));
    }

    #[DataProvider('ownDeferredCallbackProvider')]
    public function testBlockingCallbackOfAnOwnDeferredPanicsTheTask(\Closure $body): void
    {
        $this->startRoot($body);
        $this->flush();

        self::assertSame(
            [['Panic', self::LIBRARY_CALLBACK], ['NewTimer', 5000]],
            \array_values($this->drainRequests()),
        );
    }

    protected function setUp(): void
    {
        $this->readOnlyCallbacksBackup = FeatureFlags::$readOnlyWorkflowCallbacks;
        $this->propagateCancellationBackup = FeatureFlags::$propagateCancellationToNewScopes;
        $this->allowBlockingPromiseCallbacksBackup = FeatureFlags::$allowBlockingPromiseCallbacks;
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
        FeatureFlags::$allowBlockingPromiseCallbacks = $this->allowBlockingPromiseCallbacksBackup;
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

    private static function timerBehindHelperFrames(int $frames): void
    {
        if ($frames === 0) {
            Workflow::timer(3);
            return;
        }

        self::timerBehindHelperFrames($frames - 1);
    }

    private static function activity(): PromiseInterface
    {
        return Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(10))
            ->executeAsync('First');
    }

    private function drainRequests(): array
    {
        $requests = [];
        foreach ($this->factory->getQueue() as $command) {
            $options = $command->getOptions();
            $requests[$command->getID()] = [
                $command->getName(),
                $options['name'] ?? $options['ms'] ?? $options['ids'] ?? $command->getFailure()?->getMessage(),
            ];
        }

        return $requests;
    }

    private function respond(int $id): void
    {
        $this->factory->getClient()->dispatch(new SuccessResponse(
            EncodedValues::fromValues([null]),
            $id,
            new TickInfo(new \DateTimeImmutable()),
        ));
    }

    private function flush(): void
    {
        for ($i = 0; $i < 8; ++$i) {
            $this->factory->tick();
        }
    }
}

final class CallbackInDestructor
{
    public ?self $cycle = null;

    public function __construct(
        private readonly \Closure $onDestruct,
    ) {}

    public function __destruct()
    {
        ($this->onDestruct)();
    }
}

#[ActivityInterface(prefix: 'CallbackActivity.')]
interface CallbackActivity
{
    #[ActivityMethod]
    public function second(): void;
}

final class RuntimeGuardRootScope extends Scope
{
    public function bind(WorkflowContext $context): void
    {
        $this->setContext($context);
    }
}
