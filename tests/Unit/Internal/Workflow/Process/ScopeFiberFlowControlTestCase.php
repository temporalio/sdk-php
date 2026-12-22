<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow\Process;

use Internal\Destroy\Destroyable;
use PHPUnit\Framework\TestCase;
use React\Promise\Deferred;
use React\Promise\PromiseInterface;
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
use Temporal\Internal\Workflow\ScopeContext;
use Temporal\Internal\Workflow\WorkflowContext;
use Temporal\Tests\Unit\Framework\WorkerFactoryMock;
use Temporal\Worker\FeatureFlags;
use Temporal\Worker\Logger\StderrLogger;
use Temporal\Worker\LoopInterface;
use Temporal\Workflow;
use Temporal\Workflow\CancellationScopeInterface;
use Temporal\Workflow\Saga;

use function React\Promise\resolve;

final class ScopeFiberFlowControlTestCase extends TestCase
{
    private WorkerFactoryMock $factory;
    private ScopeLifecycleRootScope $root;
    private WorkflowContext $context;
    private ScopeContext $scopeContext;

    public function testCancellationUnwindsASuspendedScopeThroughItsFinallyBlock(): void
    {
        $log = [];

        $this->startRoot(static function () use (&$log): string {
            $child = Workflow::async(static function () use (&$log): void {
                try {
                    $log[] = 'child suspended';
                    Workflow::await(static fn(): bool => false);
                } finally {
                    $log[] = 'child cleanup';
                }
            });

            $child->cancel();

            try {
                $child->await();
            } catch (CanceledFailure) {
                $log[] = 'parent observed cancellation';
            }

            return 'done';
        });
        $this->flush();

        self::assertSame(
            ['child suspended', 'parent observed cancellation', 'child cleanup'],
            $log,
        );
    }

    public function testSuspendingInsideFinallyOfACancelledScopeWaitsForThePromise(): void
    {
        $log = [];
        $gate = new Deferred();
        $cleanupFailure = null;

        $this->startRoot(static function () use (&$log, $gate, &$cleanupFailure): string {
            $child = Workflow::async(static function () use (&$log, $gate, &$cleanupFailure): void {
                try {
                    Workflow::await(static fn(): bool => false);
                } finally {
                    $log[] = 'cleanup started';

                    try {
                        Workflow::await($gate->promise());
                        $log[] = 'cleanup awaited';
                    } catch (\Throwable $error) {
                        $cleanupFailure = $error;
                    }

                    $log[] = 'cleanup finished';
                }
            });

            $child->cancel();

            return 'done';
        });
        $this->flush();

        $gate->resolve(null);
        $this->flush();

        self::assertSame(['cleanup started', 'cleanup awaited', 'cleanup finished'], $log);
        self::assertNull($cleanupFailure);
    }

    public function testForeignFiberSuspensionFailsTheScope(): void
    {
        $failure = null;

        $this->root->catch(static function (\Throwable $error) use (&$failure): void {
            $failure = $error;
        });

        $this->startRoot(static function (): void {
            \Fiber::suspend('not a workflow suspension');
        });
        $this->flush();

        self::assertInstanceOf(InvalidSuspendException::class, $failure);
        self::assertSame(
            'A workflow Fiber suspended with a value of type `string` that is not part of the workflow suspension protocol. This usually means a non-workflow asynchronous API was called inside the workflow body. Use the Temporal workflow API instead.',
            $failure->getMessage(),
        );
    }

    public function testForeignFiberSuspensionFailsTheScopeWhenItsFinallyBlockSuspends(): void
    {
        $log = [];
        $failure = null;

        $this->startRoot(static function () use (&$log, &$failure): void {
            try {
                Workflow::async(static function (): void {
                    try {
                        \Fiber::suspend('not a workflow suspension');
                    } finally {
                        Workflow::timer(1);
                    }
                });
            } catch (InvalidSuspendException $error) {
                $failure = $error;
            }
            $log[] = 'after async';
        });
        $this->flush();

        self::assertSame(['after async'], $log);
        self::assertInstanceOf(InvalidSuspendException::class, $failure);
        self::assertSame(
            'A workflow Fiber suspended with a value of type `string` that is not part of the workflow suspension protocol. This usually means a non-workflow asynchronous API was called inside the workflow body. Use the Temporal workflow API instead.',
            $failure->getMessage(),
        );
    }

    public function testSuspendingFromAPromiseCallbackIsRejected(): void
    {
        $gate = new Deferred();
        $callbackFailure = null;

        $this->startRoot(static function () use ($gate, &$callbackFailure): string {
            $gate->promise()->then(static function () use (&$callbackFailure): void {
                try {
                    Workflow::await(static fn(): bool => true);
                } catch (\Throwable $error) {
                    $callbackFailure = $error;
                }
            });

            Workflow::await(static fn(): bool => true);

            return 'done';
        });

        $gate->resolve(null);
        $this->flush();

        self::assertInstanceOf(InvalidSuspendException::class, $callbackFailure);
    }

    public function testSagaAwaitsACompensationThatReturnsAScope(): void
    {
        $gate = new Deferred();
        $log = [];

        $this->startRoot(static function () use ($gate, &$log): string {
            $saga = new Saga();
            $saga->addCompensation(static function () use (&$log): void {
                $log[] = 'older';
            });
            $saga->addCompensation(static function () use ($gate, &$log): CancellationScopeInterface {
                return Workflow::asyncDetached(static function () use ($gate, &$log): void {
                    Workflow::await($gate->promise());
                    $log[] = 'refund';
                });
            });

            $saga->compensateAsync()->await();
            $log[] = 'compensated';

            return 'done';
        });
        $gate->resolve(null);
        $this->flush();

        self::assertSame(['refund', 'older', 'compensated'], $log);
    }

    public function testSagaWaitsForACancelledScopeThatACompensationReturns(): void
    {
        $gate = new Deferred();
        $log = [];

        $this->startRoot(static function () use ($gate, &$log): void {
            $saga = new Saga();
            $saga->addCompensation(static function () use (&$log): void {
                $log[] = 'older';
            });
            $saga->addCompensation(static function () use ($gate): CancellationScopeInterface {
                $job = Workflow::async(static fn(): mixed => Workflow::await($gate->promise()));
                $job->cancel();

                return $job;
            });

            $saga->compensateAsync()->await();
            $log[] = 'compensated';
        });
        $this->flush();
        $gate->resolve(42);
        $this->flush();

        self::assertSame(['older', 'compensated'], $log);
    }

    public function testSagaStartsTheOlderCompensationInTheTurnThatSettlesAReturnedPromise(): void
    {
        $this->startRoot(static function (): void {
            $context = Workflow::getCurrentContext();
            $context->timer(9);

            $saga = new Saga();
            $saga->addCompensation(static function (): void {
                Workflow::getCurrentContext()->timer(2);
            });
            $saga->addCompensation(static fn(): PromiseInterface => resolve(42));
            $compensation = $saga->compensateAsync();

            Workflow::async(static function (): void {
                Workflow::await(resolve(1));
                Workflow::getCurrentContext()->timer(3);
            });

            $compensation->await();
        });
        $this->flush();

        $timers = [];
        foreach ($this->factory->getQueue() as $command) {
            $timers[] = $command->getOptions()['ms'];
        }

        self::assertSame([9000, 2000, 3000], $timers);
    }

    public function testConditionThatThrowsAfterTheWorkflowReturnsRejectsTheWorkflow(): void
    {
        $gate = new Deferred();
        $failing = false;
        $failure = null;
        $this->root->catch(static function (\Throwable $error) use (&$failure): void {
            $failure = $error;
        });

        $this->startRoot(static function () use ($gate, &$failing): string {
            Workflow::async(static function () use (&$failing): void {
                Workflow::await(static function () use (&$failing): bool {
                    if ($failing) {
                        throw new \RuntimeException('condition failed');
                    }

                    return false;
                });
            });

            Workflow::await($gate->promise());
            $failing = true;

            return 'done';
        });

        $gate->resolve(null);

        self::assertInstanceOf(\RuntimeException::class, $failure);
        self::assertSame('condition failed', $failure->getMessage());
    }

    public function testSuspendingFromACancelHookIsRejected(): void
    {
        $pending = new Deferred();
        $hookFailure = null;
        $log = [];

        $this->startRoot(static function () use ($pending, &$hookFailure, &$log): string {
            $child = Workflow::async(static fn() => Workflow::await(static fn(): bool => false));
            $child->onCancel(static function () use ($pending, &$hookFailure): void {
                try {
                    Workflow::await($pending->promise());
                } catch (\Throwable $error) {
                    $hookFailure = $error;
                }
            });

            $child->cancel();
            $log[] = 'after cancel';

            return 'done';
        });
        $this->flush();

        self::assertInstanceOf(InvalidSuspendException::class, $hookFailure);
        self::assertSame(['after cancel'], $log);
    }

    public function testSuspendingFromACancelHookAddedAfterCancellationIsRejected(): void
    {
        $pending = new Deferred();
        $hookFailure = null;
        $log = [];

        $this->startRoot(static function () use ($pending, &$hookFailure, &$log): string {
            $child = Workflow::async(static fn() => Workflow::await(static fn(): bool => false));
            $child->cancel();
            $child->onCancel(static function () use ($pending, &$hookFailure): void {
                try {
                    Workflow::await($pending->promise());
                } catch (\Throwable $error) {
                    $hookFailure = $error;
                }
            });
            $log[] = 'after onCancel';

            return 'done';
        });
        $this->flush();

        self::assertInstanceOf(InvalidSuspendException::class, $hookFailure);
        self::assertSame(['after onCancel'], $log);
    }

    public function testPromiseCallbackStartsAScope(): void
    {
        $gate = new Deferred();
        $log = [];

        $this->startRoot(static function () use ($gate, &$log): string {
            $gate->promise()->then(static function () use (&$log): void {
                Workflow::async(static function () use (&$log): void {
                    $log[] = 'scope started';
                });
            });

            Workflow::await(static fn(): bool => false);

            return 'done';
        });
        Workflow::setCurrentContext($this->scopeContext);

        $gate->resolve(null);

        self::assertSame(['scope started'], $log);
    }

    public function testSuspendingFromACallbackThatRunsInsideAnotherFiberIsRejected(): void
    {
        $resumeOwner = new Deferred();
        $gate = new Deferred();
        $callbackFailure = null;

        $this->startRoot(static function () use ($resumeOwner, $gate): void {
            Workflow::getCurrentContext()->timer(9);
            Workflow::async(static function () use ($gate): void {
                Workflow::await($gate->promise());
            });
            Workflow::async(static function () use ($resumeOwner, $gate): void {
                Workflow::await($resumeOwner->promise());
                $gate->resolve(null);
            });
        });
        $resumeOwner->resolve(null);
        $this->factory->once(LoopInterface::ON_TICK, static function () use (&$callbackFailure): void {
            try {
                Workflow::await(static fn(): bool => true);
            } catch (\Throwable $error) {
                $callbackFailure = $error;
            }
        });
        $this->sendQueuedCommands();
        $this->factory->tick();

        self::assertInstanceOf(InvalidSuspendException::class, $callbackFailure);
        self::assertSame(
            'Temporal workflow APIs that suspend execution can only be called inside a managed workflow Fiber. This one was called from a promise callback or another unmanaged context.',
            $callbackFailure->getMessage(),
        );
    }

    public function testAsyncDetachedInsideACatchCallbackStartsAScope(): void
    {
        $gate = new Deferred();

        $this->startRoot(static function () use ($gate): void {
            Workflow::async(static function () use ($gate): void {
                Workflow::await($gate->promise());
                throw new \RuntimeException('failed');
            })->catch(static fn(): CancellationScopeInterface => Workflow::asyncDetached(
                static fn() => Workflow::timer(9),
            ));
        });
        $this->flush();
        $gate->resolve(null);
        $this->flush();

        $options = [];
        foreach ($this->factory->getQueue() as $command) {
            $options[] = [$command->getName(), $command->getOptions()];
        }

        self::assertSame([['NewTimer', ['ms' => 9000]]], $options);
    }

    public function testAsyncInsideAThenCallbackStartsAScope(): void
    {
        $gate = new Deferred();

        $this->startRoot(static function () use ($gate): void {
            Workflow::async(static fn(): mixed => Workflow::await($gate->promise()))->then(static fn(): CancellationScopeInterface => Workflow::async(
                static fn() => Workflow::timer(9),
            ));
        });
        $this->flush();
        $gate->resolve(null);
        $this->flush();

        $options = [];
        foreach ($this->factory->getQueue() as $command) {
            $options[] = [$command->getName(), $command->getOptions()];
        }

        self::assertSame([['NewTimer', ['ms' => 9000]]], $options);
    }

    public function testSagaCompensateWaitsForTheCompensations(): void
    {
        $gate = new Deferred();
        $log = [];

        $this->startRoot(static function () use ($gate, &$log): void {
            $saga = new Saga();
            $saga->addCompensation(static function () use ($gate, &$log): void {
                Workflow::await($gate->promise());
                $log[] = 'compensated';
            });
            $saga->compensate();
            $log[] = 'after compensate';
        });
        $this->flush();

        self::assertSame([], $log);

        $gate->resolve(null);
        $this->flush();

        self::assertSame(['compensated', 'after compensate'], $log);
    }

    public function testSagaCompensateAsyncReturnsTheScopeBeforeTheCompensationsComplete(): void
    {
        $gate = new Deferred();
        $log = [];

        $this->startRoot(static function () use ($gate, &$log): void {
            $saga = new Saga();
            $saga->addCompensation(static function () use ($gate, &$log): void {
                Workflow::await($gate->promise());
                $log[] = 'compensated';
            });
            $log[] = $saga->compensateAsync() instanceof CancellationScopeInterface;
        });
        $this->flush();

        self::assertSame([true], $log);

        $gate->resolve(null);
        $this->flush();

        self::assertSame([true, 'compensated'], $log);
    }

    public function testAsyncLeavesTheChildContextCurrentByDefault(): void
    {
        $gate = new Deferred();
        $second = null;

        $this->startRoot(static function () use ($gate, &$second): void {
            $first = Workflow::async(static fn(): mixed => Workflow::await($gate->promise()));
            $second = Workflow::async(static fn(): mixed => Workflow::await($gate->promise()));
            $first->cancel();
        });
        $this->flush();

        self::assertTrue($second->isCancelled());
    }

    public function testAsyncRestoresTheCallerContextWhenScopeContextsAreIsolated(): void
    {
        FeatureFlags::$isolateScopeContexts = true;
        $gate = new Deferred();
        $second = null;

        $this->startRoot(static function () use ($gate, &$second): void {
            $first = Workflow::async(static fn(): mixed => Workflow::await($gate->promise()));
            $second = Workflow::async(static fn(): mixed => Workflow::await($gate->promise()));
            $first->cancel();
        });
        $this->flush();

        self::assertFalse($second->isCancelled());
    }

    public function testResumeMakesTheOwnScopeContextCurrentByDefault(): void
    {
        $gate = new Deferred();
        $resume = new Deferred();
        $second = null;

        $this->startRoot(static function () use ($gate, $resume, &$second): void {
            $first = Workflow::async(static fn(): mixed => Workflow::await($gate->promise()));
            Workflow::await($resume->promise());
            $second = Workflow::async(static fn(): mixed => Workflow::await($gate->promise()));
            $first->cancel();
        });
        $this->flush();
        $resume->resolve(null);
        $this->flush();

        self::assertFalse($second->isCancelled());
    }

    public function testFailureInsideNestedScopesPropagatesToTheOutermostAwait(): void
    {
        $expected = new \RuntimeException('inner failed');
        $observed = null;
        $innerCleanupRan = false;

        $this->startRoot(static function () use ($expected, &$observed, &$innerCleanupRan): string {
            $outer = Workflow::async(static function () use ($expected, &$innerCleanupRan): void {
                $inner = Workflow::async(static function () use ($expected, &$innerCleanupRan): void {
                    try {
                        throw $expected;
                    } finally {
                        $innerCleanupRan = true;
                    }
                });

                $inner->await();
            });

            try {
                $outer->await();
            } catch (\Throwable $error) {
                $observed = $error;
            }

            return 'done';
        });
        $this->flush();

        self::assertTrue($innerCleanupRan);
        self::assertSame($expected, $observed);
    }

    public function testCancellingAnOuterScopeUnwindsItsNestedChild(): void
    {
        $log = [];

        $this->startRoot(static function () use (&$log): string {
            $outer = Workflow::async(static function () use (&$log): void {
                $inner = Workflow::async(static function () use (&$log): void {
                    try {
                        Workflow::await(static fn(): bool => false);
                    } finally {
                        $log[] = 'inner cleanup';
                    }
                });

                try {
                    $inner->await();
                } finally {
                    $log[] = 'outer cleanup';
                }
            });

            $outer->cancel();

            try {
                $outer->await();
            } catch (CanceledFailure) {
                $log[] = 'parent observed cancellation';
            }

            return 'done';
        });
        $this->flush();

        self::assertSame(['parent observed cancellation', 'inner cleanup', 'outer cleanup'], $log);
    }

    public function testExplicitCancelOfADetachedScopeDoesNothingByDefault(): void
    {
        $log = [];
        $detached = null;

        $this->startRoot(static function () use (&$log, &$detached): string {
            $detached = Workflow::asyncDetached(static function () use (&$log): void {
                try {
                    Workflow::await(static fn(): bool => false);
                } finally {
                    $log[] = 'detached cleanup';
                }
            });

            return 'done';
        });
        $this->flush();

        self::assertInstanceOf(CancellationScopeInterface::class, $detached);

        $detached->cancel();
        $this->flush();

        self::assertFalse($detached->isCancelled());
        self::assertSame([], $log);
    }

    public function testDetachedScopeIgnoresParentCancellationButHonoursItsOwn(): void
    {
        FeatureFlags::$cancelDetachedScopesExplicitly = true;
        $log = [];
        $detached = null;

        $this->startRoot(static function () use (&$log, &$detached): string {
            $outer = Workflow::async(static function () use (&$log, &$detached): void {
                $detached = Workflow::asyncDetached(static function () use (&$log): void {
                    try {
                        Workflow::await(static fn(): bool => false);
                    } finally {
                        $log[] = 'detached cleanup';
                    }
                });

                Workflow::await(static fn(): bool => false);
            });

            $outer->cancel();
            $log[] = 'outer cancelled';

            return 'done';
        });
        $this->flush();

        self::assertSame(['outer cancelled'], $log);
        self::assertInstanceOf(CancellationScopeInterface::class, $detached);
        self::assertTrue($detached->isDetached());
        self::assertFalse($detached->isCancelled());

        $detached->cancel();
        $this->flush();

        self::assertSame(['outer cancelled', 'detached cleanup'], $log);
    }

    public function testDetachedCleanupStartedInsideACancelledScopeStillCompletes(): void
    {
        $log = [];
        $gate = new Deferred();
        $cleanup = null;

        $this->startRoot(static function () use (&$log, $gate, &$cleanup): string {
            $child = Workflow::async(static function () use (&$log, $gate, &$cleanup): void {
                try {
                    Workflow::await(static fn(): bool => false);
                } finally {
                    $cleanup = Workflow::asyncDetached(static function () use (&$log, $gate): void {
                        Workflow::await($gate->promise());
                        $log[] = 'compensated';
                    });
                }
            });

            $child->cancel();

            return 'done';
        });
        $this->flush();

        self::assertSame([], $log);
        self::assertInstanceOf(CancellationScopeInterface::class, $cleanup);
        self::assertFalse($cleanup->isCancelled());

        $gate->resolve(null);
        $this->flush();

        self::assertSame(['compensated'], $log);
    }

    public function testDetachedScopeOutlivesTheScopeThatStartedIt(): void
    {
        $log = [];
        $gate = new Deferred();
        $detached = null;

        $this->startRoot(static function () use (&$log, $gate, &$detached): string {
            $owner = Workflow::async(static function () use (&$log, $gate, &$detached): void {
                $detached = Workflow::asyncDetached(static function () use (&$log, $gate): void {
                    Workflow::await($gate->promise());
                    $log[] = 'detached finished';
                });

                $log[] = 'owner finished';
            });

            $owner->await();

            return 'done';
        });
        $this->flush();

        self::assertSame(['owner finished'], $log);

        $gate->resolve(null);
        $this->flush();

        self::assertSame(['owner finished', 'detached finished'], $log);
        self::assertInstanceOf(CancellationScopeInterface::class, $detached);
    }

    public function testReadonlyContextReportsUninitializedWorkflowRatherThanSuspendMisuse(): void
    {
        $this->context->setReadonly(true);
        Workflow::setCurrentContext($this->scopeContext);

        try {
            Workflow::await(static fn(): bool => true);
            self::fail('Expected a suspending call to be rejected.');
        } catch (\Throwable $error) {
            self::assertInstanceOf(\RuntimeException::class, $error);
            self::assertNotInstanceOf(InvalidSuspendException::class, $error);
            self::assertSame('Workflow is not initialized.', $error->getMessage());
        }
    }

    public function testDestroyUnwindsThreeLevelsDeepestFirst(): void
    {
        $torndown = [];
        $gcWasEnabled = \gc_enabled();
        \gc_disable();

        try {
            $this->startRoot(static function () use (&$torndown): void {
                Workflow::async(static function () use (&$torndown): void {
                    Workflow::async(static function () use (&$torndown): void {
                        try {
                            Workflow::await(static fn(): bool => false);
                        } finally {
                            $torndown[] = 'grandchild';
                        }
                    });

                    try {
                        Workflow::await(static fn(): bool => false);
                    } finally {
                        $torndown[] = 'child';
                    }
                });

                try {
                    Workflow::await(static fn(): bool => false);
                } finally {
                    $torndown[] = 'root';
                }
            });

            self::assertSame([], $torndown);

            $this->root->destroy();

            self::assertSame(['grandchild', 'child', 'root'], $torndown);
        } finally {
            if ($gcWasEnabled) {
                \gc_enable();
            }
        }
    }

    public function testDestroyDoesNotThrowIntoWorkflowCode(): void
    {
        $caught = null;
        $gcWasEnabled = \gc_enabled();
        \gc_disable();

        try {
            $this->startRoot(static function () use (&$caught): void {
                try {
                    Workflow::await(static fn(): bool => false);
                } catch (\Throwable $error) {
                    $caught = $error;
                }
            });

            $this->root->destroy();

            self::assertNull($caught);
        } finally {
            if ($gcWasEnabled) {
                \gc_enable();
            }
        }
    }

    public function testDestroyLetsAFinallyBlockStartAScope(): void
    {
        $started = null;

        $this->startRoot(static function () use (&$started): void {
            try {
                Workflow::await(static fn(): bool => false);
            } finally {
                $started = Workflow::async(static fn(): null => null) instanceof CancellationScopeInterface;
            }
        });

        $this->root->destroy();

        self::assertTrue($started);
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
        $prototype = new WorkflowPrototype('scope-fiber-flow-control-test', null, new \ReflectionClass($workflow));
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

        $context = new WorkflowContext(
            $services,
            $services->client,
            $instance,
            new Input(),
            EncodedValues::empty(),
        );
        $context->setReadonly(false);
        $this->context = $context;
        $this->root = new ScopeLifecycleRootScope($services);
        $this->scopeContext = $this->root->bind($context);
    }

    protected function tearDown(): void
    {
        FeatureFlags::$readOnlyWorkflowCallbacks = true;
        FeatureFlags::$cancelDetachedScopesExplicitly = false;
        FeatureFlags::$isolateScopeContexts = false;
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

    private function sendQueuedCommands(): void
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

    private function flush(): void
    {
        for ($i = 0; $i < 8; ++$i) {
            $this->factory->tick();
        }
    }
}
