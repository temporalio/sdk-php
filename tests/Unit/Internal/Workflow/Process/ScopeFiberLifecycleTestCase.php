<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow\Process;

use Internal\Destroy\Destroyable;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use React\Promise\Deferred;
use React\Promise\PromiseInterface;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Exception\ExceptionInterceptor;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\InvalidArgumentException;
use Temporal\Exception\InvalidSuspendException;
use Temporal\Interceptor\Header;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Interceptor\WorkflowInbound\UpdateInput;
use Temporal\Internal\Declaration\MethodHandler;
use Temporal\Internal\Declaration\Prototype\WorkflowPrototype;
use Temporal\Internal\Declaration\WorkflowInstance\QueryDispatcher;
use Temporal\Internal\Declaration\WorkflowInstance\SignalDispatcher;
use Temporal\Internal\Declaration\WorkflowInstance\UpdateDispatcher;
use Temporal\Internal\Declaration\WorkflowInstanceInterface;
use Temporal\Internal\ServiceContainer;
use Temporal\Internal\Transport\Request\CompleteWorkflow;
use Temporal\Internal\Workflow\Input;
use Temporal\Internal\Workflow\Process\Awaiter;
use Temporal\Internal\Workflow\Process\Scope;
use Temporal\Internal\Workflow\ScopeContext;
use Temporal\Internal\Workflow\WorkflowContext;
use Temporal\Tests\Unit\Framework\WorkerFactoryMock;
use Temporal\Worker\FeatureFlags;
use Temporal\Worker\Logger\StderrLogger;
use Temporal\Worker\Transport\Command\Server\SuccessResponse;
use Temporal\Worker\Transport\Command\Server\TickInfo;
use Temporal\Workflow;
use Temporal\Workflow\CancellationScopeInterface;

final class ScopeFiberLifecycleTestCase extends TestCase
{
    private WorkerFactoryMock $factory;
    private ScopeLifecycleRootScope $root;
    private ScopeContext $scopeContext;

    /**
     * @return array<string, array{\Closure(): never}>
     */
    public static function pendingSuspensionProvider(): array
    {
        return [
            'bare Deferred promise' => [
                static function (): never {
                    $pending = new Deferred();
                    Workflow::await($pending->promise());
                    throw new \LogicException('Unreachable');
                },
            ],
            'empty Workflow race' => [
                static function (): never {
                    Workflow::race([]);
                    throw new \LogicException('Unreachable');
                },
            ],
        ];
    }

    public function testWorkflowHandlerThatReturnsAScopeCompletesWithItsResult(): void
    {
        $result = 'pending';
        $this->root->then(static function (mixed $value) use (&$result): void {
            $result = $value;
        });

        $this->startRoot(static fn(): CancellationScopeInterface => Workflow::async(static fn(): int => 42));
        $this->flush();

        self::assertSame(42, $result);
    }

    public function testWorkflowHandlerThatReturnsACancelledCompletedScopeCompletesWithItsResult(): void
    {
        $result = 'pending';
        $this->root->then(static function (mixed $value) use (&$result): void {
            $result = $value;
        });

        $this->startRoot(static function (): CancellationScopeInterface {
            $scope = Workflow::async(static fn(): int => 42);
            $scope->cancel();

            return $scope;
        });
        $this->flush();

        self::assertSame(42, $result);
    }

    public function testSignalHandlerThatReturnsAPromiseWaitsForIt(): void
    {
        $pending = new Deferred();
        $result = 'pending';
        $this->root->then(static function (mixed $value) use (&$result): void {
            $result = $value;
        });

        $this->root->startSignal(static fn(): PromiseInterface => $pending->promise(), EncodedValues::empty(), 'signal');
        self::assertSame('pending', $result);

        $pending->resolve('done');
        $this->flush();

        self::assertSame('done', $result);
    }

    public function testUpdateHandlerThatReturnsAPromiseResolvesWithItsValue(): void
    {
        $pending = new Deferred();
        $resolver = new Deferred();
        $result = 'pending';
        $resolver->promise()->then(static function (mixed $value) use (&$result): void {
            $result = $value;
        });

        $this->root->startUpdate(static fn(): PromiseInterface => $pending->promise(), $this->updateInput(), $resolver);
        self::assertSame('pending', $result);

        $pending->resolve(42);
        $this->flush();

        self::assertSame(42, $result);
    }

    public function testGeneratorReturningHandlerFailsImmediately(): void
    {
        $failure = null;

        $this->root->catch(static function (\Throwable $error) use (&$failure): void {
            $failure = $error;
        });

        $this->startRoot(static fn(): \Generator => (static function (): \Generator {
            yield 1;
        })());

        self::assertInstanceOf(InvalidSuspendException::class, $failure);
        self::assertSame(
            'Generator workflow handlers are no longer supported. Call Temporal workflow APIs directly instead of yielding them.',
            $failure->getMessage(),
        );
    }

    public function testSynchronousFailureCanStageTerminalCommandFromRejectionCallback(): void
    {
        $expected = new \RuntimeException('root workflow failed');
        $observedContext = null;

        $this->root->catch(function (\Throwable $error) use (&$observedContext): void {
            $observedContext = Workflow::getCurrentContext();
            $this->scopeContext->complete([], $error);
        });

        $this->startRoot(static fn() => throw $expected);

        $commands = \iterator_to_array($this->factory->getQueue());

        self::assertSame($this->scopeContext, $observedContext);
        self::assertCount(1, $commands);
        self::assertInstanceOf(CompleteWorkflow::class, $commands[0]);
        self::assertSame($expected, $commands[0]->getFailure());
    }

    /**
     * @param \Closure(): never $suspend
     */
    #[DataProvider('pendingSuspensionProvider')]
    public function testCancelledPendingScopeStaysPendingAndAwaitReceivesCanceledFailure(
        \Closure $suspend,
    ): void {
        $child = null;
        $childFailure = null;
        $awaitFailure = null;
        $rootResult = null;

        $this->root->then(static function (mixed $value) use (&$rootResult): void {
            $rootResult = $value;
        });

        $this->startRoot(
            static function () use (
                $suspend,
                &$child,
                &$childFailure,
                &$awaitFailure,
            ): string {
                $child = Workflow::async($suspend);
                $child->catch(
                    static function (\Throwable $error) use (&$childFailure): void {
                        $childFailure = $error;
                    },
                );

                $child->cancel();

                try {
                    $child->await();
                } catch (CanceledFailure $error) {
                    $awaitFailure = $error;
                }

                return 'root completed';
            },
        );
        $this->flush();

        self::assertInstanceOf(CancellationScopeInterface::class, $child);
        self::assertTrue($child->isCancelled());
        self::assertNull($childFailure);
        self::assertInstanceOf(CanceledFailure::class, $awaitFailure);
        self::assertSame('root completed', $rootResult);
    }

    public function testCancelCompletedScopeRunsItsCancelHandlers(): void
    {
        $child = null;
        $childResult = null;
        $cancelFired = false;

        $this->startRoot(static function () use (&$child): void {
            $child = Workflow::async(static fn(): string => 'completed');
        });

        self::assertInstanceOf(CancellationScopeInterface::class, $child);
        $child->then(static function (mixed $value) use (&$childResult): void {
            $childResult = $value;
        });
        $child->onCancel(static function () use (&$cancelFired): void {
            $cancelFired = true;
        });

        self::assertSame('completed', $childResult);
        self::assertFalse($child->isCancelled());

        $child->cancel();
        $this->flush();

        self::assertTrue($child->isCancelled());
        self::assertTrue($cancelFired);
        self::assertSame('completed', $childResult);
    }

    public function testCallbackOfACompletedScopeCanSendARequest(): void
    {
        $this->startRoot(static function (): void {
            Workflow::async(static function (): void {
                Workflow::getCurrentContext()->timer(1)->then(static function (): void {
                    Workflow::getCurrentContext()->timer(2);
                });
            });
            Workflow::await(static fn(): bool => false);
        });
        $this->flush();

        $timerIds = [];
        foreach ($this->factory->getQueue() as $command) {
            $timerIds[] = $command->getID();
        }
        foreach ($timerIds as $id) {
            $this->factory->getQueue()->pull($id);
        }

        $this->factory->getClient()->dispatch(
            new SuccessResponse(null, $timerIds[0], new TickInfo(new \DateTimeImmutable())),
        );
        $this->flush();

        $options = [];
        foreach ($this->factory->getQueue() as $command) {
            $options[] = $command->getOptions();
        }

        self::assertSame([['ms' => 2000]], $options);
    }

    public function testCompletedChildScopeIsReleasedWithoutCycleCollection(): void
    {
        $child = null;
        $gcWasEnabled = \gc_enabled();
        \gc_disable();

        try {
            $this->startRoot(static function () use (&$child): void {
                $child = Workflow::async(static fn(): string => 'completed');
            });

            self::assertInstanceOf(CancellationScopeInterface::class, $child);
            $reference = \WeakReference::create($child);
            unset($child);

            self::assertNull($reference->get());
        } finally {
            if ($gcWasEnabled) {
                \gc_enable();
            }
        }
    }

    public function testSignalThatReturnsAtOnceFinishesBeforeConditionsAreChecked(): void
    {
        $ready = false;
        $finishedWhenReady = null;
        $this->scopeContext->async(static function () use (&$ready, &$finishedWhenReady): void {
            Workflow::await(static function () use (&$ready, &$finishedWhenReady): bool {
                if ($ready) {
                    $finishedWhenReady ??= Workflow::allHandlersFinished();
                }

                return $ready;
            });
        });

        $this->root->startSignal(static function () use (&$ready): void {
            $ready = true;
        }, EncodedValues::empty(), 'signal');

        self::assertTrue($finishedWhenReady);
    }

    public function testSignalHandlerSkipsInvalidArgumentExceptionFromItsBodyByDefault(): void
    {
        $result = 'pending';
        $this->root->then(static function (mixed $value) use (&$result): void {
            $result = $value;
        });

        $this->root->startSignal(static function (): never {
            throw new InvalidArgumentException('rejected by the handler body');
        }, EncodedValues::empty(), 'signal');

        self::assertNull($result);
    }

    public function testSignalHandlerSkipsTypeErrorFromItsBodyByDefault(): void
    {
        $result = 'pending';
        $this->root->then(static function (mixed $value) use (&$result): void {
            $result = $value;
        });

        $this->root->startSignal(
            new MethodHandler(new class {}, new \ReflectionFunction(static fn(int $value): int => \strlen([]))),
            EncodedValues::fromValues([1]),
            'signal',
        );

        self::assertNull($result);
    }

    public function testUpdateHandlerSkipsInvalidArgumentExceptionFromItsBodyByDefault(): void
    {
        $resolver = new Deferred();
        $result = 'pending';
        $resolver->promise()->then(static function (mixed $value) use (&$result): void {
            $result = $value;
        });

        $entered = false;

        $this->root->startUpdate(static function () use (&$entered): never {
            $entered = true;
            throw new InvalidArgumentException('rejected by the handler body');
        }, $this->updateInput(), $resolver);

        self::assertTrue($entered);
        self::assertNull($result);
    }

    public function testUpdateHandlerSkipsTypeErrorFromItsBodyByDefault(): void
    {
        $resolver = new Deferred();
        $result = 'pending';
        $resolver->promise()->then(static function (mixed $value) use (&$result): void {
            $result = $value;
        });

        $entered = false;

        $this->root->startUpdate(
            new MethodHandler(new class {}, new \ReflectionFunction(static function () use (&$entered): int {
                $entered = true;

                return \strlen([]);
            })),
            $this->updateInput(),
            $resolver,
        );

        self::assertTrue($entered);
        self::assertNull($result);
    }

    public function testSignalHandlerFailsOnInvalidArgumentExceptionFromItsBody(): void
    {
        FeatureFlags::$keepHandlerBodyErrors = true;
        $failure = null;
        $this->root->catch(static function (\Throwable $error) use (&$failure): void {
            $failure = $error;
        });

        $this->root->startSignal(static function (): never {
            throw new InvalidArgumentException('rejected by the handler body');
        }, EncodedValues::empty(), 'signal');

        self::assertInstanceOf(InvalidArgumentException::class, $failure);
        self::assertSame('rejected by the handler body', $failure->getMessage());
    }

    public function testSignalHandlerFailsOnTypeErrorFromItsBody(): void
    {
        FeatureFlags::$keepHandlerBodyErrors = true;
        $failure = null;
        $this->root->catch(static function (\Throwable $error) use (&$failure): void {
            $failure = $error;
        });

        $this->root->startSignal(
            new MethodHandler(new class {}, new \ReflectionFunction(static fn(int $value): int => \strlen([]))),
            EncodedValues::fromValues([1]),
            'signal',
        );

        self::assertInstanceOf(\TypeError::class, $failure);
        self::assertSame(\TypeError::class, $failure::class);
        self::assertSame('strlen(): Argument #1 ($string) must be of type string, array given', $failure->getMessage());
    }

    public function testSignalHandlerDoesNotSkipATypeErrorOutsideItsMethodByDefault(): void
    {
        $failure = null;
        $this->root->catch(static function (\Throwable $error) use (&$failure): void {
            $failure = $error;
        });

        $this->root->startSignal(static fn(): int => \strlen([]), EncodedValues::empty(), 'signal');

        self::assertSame(\TypeError::class, $failure::class);
        self::assertSame('strlen(): Argument #1 ($string) must be of type string, array given', $failure->getMessage());
    }

    public function testWorkflowFailsOnAWrappedTypeErrorFromItsBodyByDefault(): void
    {
        $failure = null;
        $this->root->catch(static function (\Throwable $error) use (&$failure): void {
            $failure = $error;
        });

        $this->root->start(
            new MethodHandler(new class {}, new \ReflectionFunction(static fn(int $value): int => \strlen([]))),
            EncodedValues::fromValues([1]),
            false,
        );

        self::assertSame(InvalidArgumentException::class, $failure::class);
        self::assertSame('strlen(): Argument #1 ($string) must be of type string, array given', $failure->getMessage());
        self::assertSame(\TypeError::class, $failure->getPrevious()::class);
    }

    public function testWorkflowFailsOnTypeErrorFromItsBodyWithTheFlag(): void
    {
        FeatureFlags::$keepHandlerBodyErrors = true;
        $failure = null;
        $this->root->catch(static function (\Throwable $error) use (&$failure): void {
            $failure = $error;
        });

        $this->root->start(
            new MethodHandler(new class {}, new \ReflectionFunction(static fn(int $value): int => \strlen([]))),
            EncodedValues::fromValues([1]),
            false,
        );

        self::assertSame(\TypeError::class, $failure::class);
        self::assertSame('strlen(): Argument #1 ($string) must be of type string, array given', $failure->getMessage());
    }

    public function testAReadOnlyCallbackInsideAWorkflowFiberKeepsTheWrapWithTheFlag(): void
    {
        FeatureFlags::$keepHandlerBodyErrors = true;
        $scopeContext = $this->scopeContext;
        $error = null;

        $this->startRoot(static function () use ($scopeContext, &$error): void {
            try {
                $scopeContext->runReadOnly(static fn(): mixed => (new MethodHandler(
                    new class {},
                    new \ReflectionFunction(static fn(): int => \strlen([])),
                ))(EncodedValues::empty()));
            } catch (\Throwable $caught) {
                $error = $caught;
            }
        });

        self::assertSame(InvalidArgumentException::class, $error::class);
        self::assertSame('strlen(): Argument #1 ($string) must be of type string, array given', $error->getMessage());
    }

    public function testWorkflowFailsOnAWrappedTypeErrorWhenItReadsAChildResultBeforeTheStart(): void
    {
        $failure = null;
        $this->root->catch(static function (\Throwable $error) use (&$failure): void {
            $failure = $error;
        });

        $this->root->start(
            new MethodHandler(new class {}, new \ReflectionFunction(
                static fn(): mixed => Workflow::newUntypedChildWorkflowStub('Child')->getResult(),
            )),
            EncodedValues::empty(),
            false,
        );

        self::assertSame(InvalidArgumentException::class, $failure::class);
        self::assertSame('Child workflow has not been started', $failure->getMessage());
        self::assertSame(\TypeError::class, $failure->getPrevious()::class);
    }

    public function testAWarningInAClosureWorkflowBodyFailsItWithBadMethodCallException(): void
    {
        $failure = null;
        $this->root->catch(static function (\Throwable $error) use (&$failure): void {
            $failure = $error;
        });

        $this->root->start(
            new MethodHandler(new class {}, new \ReflectionFunction(static function (): mixed {
                $values = [];
                return $values['missing'];
            })),
            EncodedValues::empty(),
            false,
        );

        self::assertSame(\BadMethodCallException::class, $failure::class);
        self::assertSame('Undefined array key "missing"', $failure->getMessage());
        self::assertSame(\ErrorException::class, $failure->getPrevious()::class);
    }

    public function testAClosureWorkflowBodyRemovesItsErrorHandlerWhenItSuspends(): void
    {
        $pending = new Deferred();
        $entered = false;
        $outer = static fn(): bool => false;
        \set_error_handler($outer);

        try {
            $this->root->start(
                new MethodHandler(new class {}, new \ReflectionFunction(
                    static function () use ($pending, &$entered): mixed {
                        $entered = true;
                        return Awaiter::await($pending->promise());
                    },
                )),
                EncodedValues::empty(),
                false,
            );
            $current = \set_error_handler(null);
            \restore_error_handler();
        } finally {
            \restore_error_handler();
        }

        self::assertTrue($entered);
        self::assertSame($outer, $current);
    }

    public function testWorkflowCompletionSeesTheLastCurrentScopeContextByDefault(): void
    {
        [$root, $child, $seen] = $this->completeAfterACancelledAsyncScope();

        self::assertNotSame($root, $child);
        self::assertSame($child, $seen);
    }

    public function testWorkflowFailureSeesTheLastCurrentScopeContextByDefault(): void
    {
        $child = null;
        $seen = null;
        $this->root->catch(static function () use (&$seen): void {
            $seen = Workflow::getCurrentContext();
        });

        $this->startRoot(static function () use (&$child): never {
            Workflow::async(static function () use (&$child): int {
                $child = Workflow::getCurrentContext();
                return 42;
            })->cancel();

            throw new \RuntimeException('failed');
        });

        self::assertNotNull($child);
        self::assertSame($child, $seen);
    }

    public function testWorkflowCompletionSeesTheRootContextWithIsolatedScopeContexts(): void
    {
        FeatureFlags::$isolateScopeContexts = true;

        [$root, $child, $seen] = $this->completeAfterACancelledAsyncScope();

        self::assertNotSame($root, $child);
        self::assertSame($root, $seen);
    }

    public function testAUserErrorHandlerInASuspendedClosureHandlerStaysOnTop(): void
    {
        $pending = new Deferred();
        $log = [];
        \set_error_handler(static function () use (&$log): bool {
            $log[] = 'outer';
            return true;
        });

        try {
            $this->root->startSignal(
                new MethodHandler(new class {}, new \ReflectionFunction(static function () use ($pending, &$log): void {
                    \set_error_handler(static function () use (&$log): bool {
                        $log[] = 'inner';
                        return true;
                    });

                    try {
                        Awaiter::await($pending->promise());
                        \trigger_error('resumed', \E_USER_WARNING);
                    } finally {
                        \restore_error_handler();
                    }
                })),
                EncodedValues::empty(),
                'signal',
            );
            \trigger_error('between', \E_USER_WARNING);
            $pending->resolve(null);
            $this->flush();
            \trigger_error('after', \E_USER_WARNING);
        } finally {
            \restore_error_handler();
        }

        self::assertSame(['inner', 'inner', 'outer'], $log);
    }

    public function testAPrivateErrorHandlerMethodKeepsAClosureUpdateBody(): void
    {
        $worker = new class {
            public function install(): void
            {
                \set_error_handler([$this, 'onError']);
            }

            private function onError(): bool
            {
                return true;
            }
        };
        $resolver = new Deferred();
        $result = 'pending';
        $resolver->promise()->then(static function (mixed $value) use (&$result): void {
            $result = $value;
        });
        $worker->install();

        try {
            $this->root->startUpdate(
                new MethodHandler(new class {}, new \ReflectionFunction(static fn(): int => 42)),
                $this->updateInput(),
                $resolver,
            );
        } finally {
            \restore_error_handler();
        }

        self::assertSame(42, $result);
    }

    public function testADestroyedClosureHandlerReleasesItsFiberUnderAUserErrorHandler(): void
    {
        $pending = new Deferred();
        $cleaned = false;
        $outer = static fn(): bool => true;
        \set_error_handler($outer);

        try {
            $this->root->startSignal(
                new MethodHandler(new class {}, new \ReflectionFunction(static function () use ($pending, &$cleaned): void {
                    \set_error_handler(static fn(): bool => true);

                    try {
                        Awaiter::await($pending->promise());
                    } finally {
                        \restore_error_handler();
                        $cleaned = true;
                    }
                })),
                EncodedValues::empty(),
                'signal',
            );
            $this->flush();
            Workflow::setCurrentContext(null);
            $this->root->destroy();
            \gc_collect_cycles();

            self::assertTrue($cleaned);
            self::assertSame($outer, Awaiter::currentErrorHandler());
        } finally {
            \restore_error_handler();
        }
    }

    public function testASuspendedClosureHandlerLeavesNoErrorHandlerAfterItsScopeRestoresItsOwn(): void
    {
        $scopeWait = new Deferred();
        $handlerWait = new Deferred();
        $log = [];
        \set_error_handler(static function () use (&$log): bool {
            $log[] = 'outer';
            return true;
        });

        try {
            $this->root->startSignal(
                new MethodHandler(new class {}, new \ReflectionFunction(static function () use ($scopeWait, $handlerWait): void {
                    Workflow::async(static function () use ($scopeWait): void {
                        \set_error_handler(static fn(): bool => true);
                        Awaiter::await($scopeWait->promise());
                        \restore_error_handler();
                    });
                    Awaiter::await($handlerWait->promise());
                })),
                EncodedValues::empty(),
                'signal',
            );
            $scopeWait->resolve(null);
            $this->flush();
            \trigger_error('after', \E_USER_WARNING);
        } finally {
            \restore_error_handler();
        }

        self::assertSame(['outer'], $log);
    }

    public function testAClosureHandlerThatEndsAfterASuspensionKeepsTheErrorHandlerOfItsSuspendedScope(): void
    {
        $scopeWait = new Deferred();
        $handlerWait = new Deferred();
        $log = [];

        $this->root->startSignal(
            new MethodHandler(new class {}, new \ReflectionFunction(static function () use ($scopeWait, $handlerWait, &$log): void {
                Workflow::async(static function () use ($scopeWait, &$log): void {
                    \set_error_handler(static function () use (&$log): bool {
                        $log[] = 'scope';
                        return true;
                    });

                    try {
                        Awaiter::await($scopeWait->promise());
                        \trigger_error('resumed', \E_USER_WARNING);
                    } finally {
                        \restore_error_handler();
                    }
                });
                Awaiter::await($handlerWait->promise());
            })),
            EncodedValues::empty(),
            'signal',
        );
        $handlerWait->resolve(null);
        $this->flush();
        $scopeWait->resolve(null);
        $this->flush();

        self::assertSame(['scope'], $log);
    }

    public function testAKeptBodyErrorGoesOnlyToTheErrorHandlerBeforeTheClosureHandler(): void
    {
        FeatureFlags::$keepHandlerBodyErrors = true;
        $log = [];
        \set_error_handler(static function () use (&$log): void {
            $log[] = 'outer';
        });
        \error_clear_last();

        try {
            $this->root->startSignal(
                new MethodHandler(new class {}, new \ReflectionFunction(static function (): void {
                    \trigger_error('kept', \E_USER_WARNING);
                })),
                EncodedValues::empty(),
                'signal',
            );
        } finally {
            \restore_error_handler();
        }

        self::assertSame(['outer'], $log);
        self::assertNull(\error_get_last());
    }

    public function testAClosureHandlerReleasesThePreviousErrorHandlerWithoutCycleCollection(): void
    {
        $token = new \stdClass();
        $reference = \WeakReference::create($token);
        $gcWasEnabled = \gc_enabled();
        \gc_disable();
        \set_error_handler(static fn(): bool => $token instanceof \stdClass);

        try {
            $this->root->startSignal(
                new MethodHandler(new class {}, new \ReflectionFunction(static function (): void {})),
                EncodedValues::empty(),
                'signal',
            );
        } finally {
            \restore_error_handler();
            unset($token);
            if ($gcWasEnabled) {
                \gc_enable();
            }
        }

        self::assertNull($reference->get());
    }

    public function testAChainingUserErrorHandlerOverASuspendedClosureHandlerStaysOnTop(): void
    {
        $pending = new Deferred();
        $log = [];
        \set_error_handler(static function () use (&$log): bool {
            $log[] = 'base';
            return true;
        });

        try {
            $this->root->startSignal(
                new MethodHandler(new class {}, new \ReflectionFunction(static function () use ($pending, &$log): void {
                    $previous = null;
                    $previous = \set_error_handler(static function (int $type, string $message, string $file, int $line) use (&$previous, &$log): bool {
                        $log[] = 'chain';
                        return \is_callable($previous) && $previous($type, $message, $file, $line) !== false;
                    });

                    try {
                        Awaiter::await($pending->promise());
                        \trigger_error('first', \E_USER_WARNING);
                        \trigger_error('second', \E_USER_WARNING);
                    } finally {
                        \restore_error_handler();
                    }
                })),
                EncodedValues::empty(),
                'signal',
            );
            $pending->resolve(null);
            $this->flush();
        } finally {
            \restore_error_handler();
        }

        self::assertSame(['chain', 'base', 'chain', 'base'], $log);
    }

    public function testAPlainClosureHandlerRemovesTheTopErrorHandlerWhenItReturns(): void
    {
        $pending = new Deferred();
        $caught = null;

        $this->root->startSignal(
            new MethodHandler(new class {}, new \ReflectionFunction(static function () use ($pending, &$caught): void {
                Workflow::async(static function () use ($pending, &$caught): PromiseInterface {
                    \set_error_handler(static fn(): never => throw new \RuntimeException('converted'));

                    return $pending->promise()->then(static function () use (&$caught): void {
                        try {
                            \trigger_error('late', \E_USER_WARNING);
                        } catch (\Throwable $error) {
                            $caught = $error::class;
                        } finally {
                            \restore_error_handler();
                        }
                    });
                });
            })),
            EncodedValues::empty(),
            'signal',
        );
        $pending->resolve(null);
        $this->flush();

        self::assertSame(\BadMethodCallException::class, $caught);
    }

    public function testAStaleClosureHandlerForwardsAnErrorWithCoercedArguments(): void
    {
        $pending = new Deferred();
        $log = [];
        \set_error_handler(static function (string $type) use (&$log): bool {
            $log[] = $type;
            return true;
        });

        try {
            $this->root->startSignal(
                new MethodHandler(new class {}, new \ReflectionFunction(static function () use ($pending): void {
                    \set_error_handler(static fn(): bool => true);
                    Awaiter::await($pending->promise());
                    \restore_error_handler();
                    \trigger_error('forwarded', \E_USER_WARNING);
                })),
                EncodedValues::empty(),
                'signal',
            );
            $pending->resolve(null);
            $this->flush();
        } finally {
            \restore_error_handler();
        }

        self::assertSame([(string) \E_USER_WARNING], $log);
    }

    public function testASuspendedClosureHandlerReleasesThePreviousErrorHandler(): void
    {
        $pending = new Deferred();
        $token = new \stdClass();
        $reference = \WeakReference::create($token);
        \set_error_handler(static fn(): bool => $token instanceof \stdClass);

        try {
            $this->root->startSignal(
                new MethodHandler(new class {}, new \ReflectionFunction(static function () use ($pending): void {
                    Awaiter::await($pending->promise());
                })),
                EncodedValues::empty(),
                'signal',
            );
        } finally {
            \restore_error_handler();
            unset($token);
        }
        \gc_collect_cycles();

        self::assertNull($reference->get());
    }

    public function testAStaleClosureHandlerForwardsAnErrorToAPrivateErrorHandlerMethod(): void
    {
        $worker = new class {
            public array $log = [];

            public function install(): void
            {
                \set_error_handler([$this, 'onError']);
            }

            private function onError(int $type, string $message): bool
            {
                $this->log[] = $message;
                return true;
            }
        };
        $this->triggerAWarningAfterASuspensionUnderTheErrorHandlerOf($worker, \Closure::fromCallable([$worker, 'install']));

        self::assertSame(['forwarded'], $worker->log);
    }

    public function testAStaleClosureHandlerThatUserCodeInstallsAgainForwardsAnError(): void
    {
        $pending = new Deferred();
        $log = [];
        \set_error_handler(static function (int $type, string $message) use (&$log): bool {
            $log[] = $message;
            return true;
        });

        try {
            $this->root->startSignal(
                new MethodHandler(new class {}, new \ReflectionFunction(static function () use ($pending): void {
                    $saved = \set_error_handler(static fn(): bool => true);
                    \restore_error_handler();
                    Awaiter::await($pending->promise());
                    \set_error_handler($saved);
                    \trigger_error('reinstalled', \E_USER_WARNING);
                    \restore_error_handler();
                })),
                EncodedValues::empty(),
                'signal',
            );
            $pending->resolve(null);
            $this->flush();
        } finally {
            \restore_error_handler();
        }

        self::assertSame(['reinstalled'], $log);
    }

    public function testAStaleClosureHandlerThatUserCodeInstallsAgainStaysUntilUserCodeRestoresIt(): void
    {
        $first = new Deferred();
        $second = new Deferred();
        $log = [];
        \set_error_handler(static function (int $type, string $message) use (&$log): bool {
            $log[] = $message;
            return true;
        });

        try {
            $this->root->startSignal(
                new MethodHandler(new class {}, new \ReflectionFunction(static function () use ($first, $second): void {
                    $saved = \set_error_handler(static fn(): bool => true);
                    \restore_error_handler();
                    Awaiter::await($first->promise());
                    \set_error_handler($saved);
                    Awaiter::await($second->promise());
                    \restore_error_handler();
                    \trigger_error('after restore', \E_USER_WARNING);
                })),
                EncodedValues::empty(),
                'signal',
            );
            $first->resolve(null);
            $this->flush();
            $second->resolve(null);
            $this->flush();
        } finally {
            \restore_error_handler();
        }

        self::assertSame(['after restore'], $log);
    }

    public function testAStaleClosureHandlerThatUserCodeInstallsAgainAboveItsOwnHandlerKeepsThatHandler(): void
    {
        $first = new Deferred();
        $second = new Deferred();
        $log = [];
        \set_error_handler(static fn(): bool => true);

        try {
            $this->root->startSignal(
                new MethodHandler(new class {}, new \ReflectionFunction(static function () use ($first, $second, &$log): void {
                    $saved = \set_error_handler(static function (int $type, string $message) use (&$log): bool {
                        $log[] = $message;
                        return true;
                    });
                    Awaiter::await($first->promise());
                    \set_error_handler($saved);
                    Awaiter::await($second->promise());
                    \restore_error_handler();
                    \trigger_error('between', \E_USER_WARNING);
                    \restore_error_handler();
                })),
                EncodedValues::empty(),
                'signal',
            );
            $first->resolve(null);
            $this->flush();
            $second->resolve(null);
            $this->flush();
        } finally {
            \restore_error_handler();
        }

        self::assertSame(['between'], $log);
    }

    public function testAStaleClosureHandlerForwardsAnErrorToAProtectedErrorHandlerMethodOfAClassWithCall(): void
    {
        $worker = new class {
            public array $log = [];

            public function install(): void
            {
                \set_error_handler([$this, 'onError']);
            }

            public function __call(string $name, array $arguments): bool
            {
                $this->log[] = '__call:' . $arguments[1];
                return true;
            }

            protected function onError(int $type, string $message): bool
            {
                $this->log[] = $message;
                return true;
            }
        };
        $this->triggerAWarningAfterASuspensionUnderTheErrorHandlerOf($worker, \Closure::fromCallable([$worker, 'install']));

        self::assertSame(['forwarded'], $worker->log);
    }

    public function testAStaleClosureHandlerForwardsAnErrorToCallForAProtectedErrorHandlerMethodOfAnotherClass(): void
    {
        $logger = new class {
            public array $log = [];

            public function install(): void
            {
                \set_error_handler([$this, 'onError']);
            }

            public function __call(string $name, array $arguments): bool
            {
                $this->log[] = '__call:' . $arguments[1];
                return true;
            }

            protected function onError(int $type, string $message): bool
            {
                $this->log[] = $message;
                return true;
            }
        };
        $this->triggerAWarningAfterASuspensionUnderTheErrorHandlerOf(new class {}, \Closure::fromCallable([$logger, 'install']));

        self::assertSame(['__call:forwarded'], $logger->log);
    }

    public function testAStaleClosureHandlerForwardsAnErrorOfAnotherClassToAPrivateErrorHandlerMethodOfThatClass(): void
    {
        $logger = new class {
            public array $log = [];

            public function install(): void
            {
                \set_error_handler([$this, 'onError']);
            }

            public function warn(): void
            {
                \trigger_error('in logger', \E_USER_WARNING);
            }

            private function onError(int $type, string $message): bool
            {
                $this->log[] = $message;
                return true;
            }
        };
        $pending = new Deferred();
        $logger->install();

        try {
            $this->root->startSignal(
                new MethodHandler(new class {}, new \ReflectionFunction(static function () use ($pending, $logger): void {
                    \set_error_handler(static fn(): bool => true);
                    Awaiter::await($pending->promise());
                    \restore_error_handler();
                    $logger->warn();
                })),
                EncodedValues::empty(),
                'signal',
            );
            $pending->resolve(null);
            $this->flush();
        } finally {
            \restore_error_handler();
        }

        self::assertSame(['in logger'], $logger->log);
    }

    public function testAStaleClosureHandlerForwardsAnErrorOfAnInternalClassToAPublicErrorHandlerMethod(): void
    {
        $worker = new class {
            public array $log = [];

            public function onError(int $type, string $message): bool
            {
                $this->log[] = $message;
                return true;
            }
        };
        $pending = new Deferred();
        \set_error_handler([$worker, 'onError']);

        try {
            $this->root->startSignal(
                new MethodHandler(new class {}, new \ReflectionFunction(static function () use ($pending): void {
                    \set_error_handler(static fn(): bool => true);
                    Awaiter::await($pending->promise());
                    \restore_error_handler();
                    (new \ArrayObject([]))->offsetGet('missing');
                })),
                EncodedValues::empty(),
                'signal',
            );
            $pending->resolve(null);
            $this->flush();
        } finally {
            \restore_error_handler();
        }

        self::assertSame(['Undefined array key "missing"'], $worker->log);
    }

    public function testAStaleClosureHandlerForwardsAnErrorOfEvaluatedCodeInTheScopeOfItsCaller(): void
    {
        $worker = new class {
            public array $log = [];

            public function install(): void
            {
                \set_error_handler([$this, 'onError']);
            }

            private function onError(int $type, string $message): bool
            {
                $this->log[] = $message;
                return true;
            }
        };
        $pending = new Deferred();
        $worker->install();

        try {
            $this->root->startSignal(
                new MethodHandler($worker, new \ReflectionFunction(static function () use ($pending): void {
                    \set_error_handler(static fn(): bool => true);
                    Awaiter::await($pending->promise());
                    \restore_error_handler();
                    eval('\\trigger_error("evaluated", \\E_USER_WARNING);');
                })),
                EncodedValues::empty(),
                'signal',
            );
            $pending->resolve(null);
            $this->flush();
        } finally {
            \restore_error_handler();
        }

        self::assertSame(['evaluated'], $worker->log);
    }

    public function testAStaleClosureHandlerForwardsAnErrorThroughTheStaleHandlerOfAnOuterClosureHandler(): void
    {
        $worker = new class {
            public array $log = [];

            public function install(): void
            {
                \set_error_handler([$this, 'onError']);
            }

            private function onError(int $type, string $message): bool
            {
                $this->log[] = $message;
                return true;
            }
        };
        $outer = new Deferred();
        $inner = new Deferred();
        $root = $this->root;
        $worker->install();

        try {
            $root->startSignal(
                new MethodHandler($worker, new \ReflectionFunction(static function () use ($outer, $inner, $root, $worker): void {
                    $root->startSignal(
                        new MethodHandler($worker, new \ReflectionFunction(static function () use ($inner): void {
                            \set_error_handler(static fn(): bool => true);
                            Awaiter::await($inner->promise());
                            \restore_error_handler();
                            \trigger_error('nested', \E_USER_WARNING);
                        })),
                        EncodedValues::empty(),
                        'inner',
                    );
                    Awaiter::await($outer->promise());
                })),
                EncodedValues::empty(),
                'outer',
            );
            $inner->resolve(null);
            $this->flush();
            $outer->resolve(null);
            $this->flush();
        } finally {
            \restore_error_handler();
        }

        self::assertSame(['nested'], $worker->log);
    }

    public function testAStaleClosureHandlerForwardsAnErrorOfAnInternalClassInTheScopeOfItsCaller(): void
    {
        $worker = new class {
            public array $log = [];

            public function install(): void
            {
                \set_error_handler([$this, 'onError']);
            }

            public function read(): void
            {
                (new \ArrayObject([]))->offsetGet('missing');
            }

            private function onError(int $type, string $message): bool
            {
                $this->log[] = $message;
                return true;
            }
        };
        $this->triggerAnErrorAfterASuspensionUnderTheErrorHandlerOf($worker, $worker, static function () use ($worker): void {
            $worker->read();
        });

        self::assertSame(['Undefined array key "missing"'], $worker->log);
    }

    public function testAStaleClosureHandlerForwardsAnErrorOfAMethodNamedIncludeInTheScopeOfItsClass(): void
    {
        $logger = new class {
            public array $log = [];

            public function install(): void
            {
                \set_error_handler([$this, 'onError']);
            }

            public function include(): void
            {
                \trigger_error('in include', \E_USER_WARNING);
            }

            private function onError(int $type, string $message): bool
            {
                $this->log[] = $message;
                return true;
            }
        };
        $this->triggerAnErrorAfterASuspensionUnderTheErrorHandlerOf(new class {}, $logger, static function () use ($logger): void {
            $logger->include();
        });

        self::assertSame(['in include'], $logger->log);
    }

    public function testAStaleClosureHandlerForwardsAnErrorOfAClosureWithoutAScopeAsFromNoClass(): void
    {
        $logger = new class {
            public array $log = [];

            public function install(): void
            {
                \set_error_handler([$this, 'onError']);
            }

            public function warn(): void
            {
                \Closure::bind(fn() => \trigger_error('unscoped', \E_USER_WARNING), $this, null)();
            }

            public function __call(string $name, array $arguments): bool
            {
                $this->log[] = '__call:' . $arguments[1];
                return true;
            }

            private function onError(int $type, string $message): bool
            {
                $this->log[] = $message;
                return true;
            }
        };
        $this->triggerAnErrorAfterASuspensionUnderTheErrorHandlerOf(new class {}, $logger, static function () use ($logger): void {
            $logger->warn();
        });

        self::assertSame(['__call:unscoped'], $logger->log);
    }

    public function testAStaleClosureHandlerForwardsAnErrorToAPrivateStaticErrorHandlerMethod(): void
    {
        $worker = new class {
            public static array $log = [];

            public function install(): void
            {
                \set_error_handler(self::class . '::onError');
            }

            private static function onError(int $type, string $message): bool
            {
                self::$log[] = $message;
                return true;
            }
        };
        $this->triggerAWarningAfterASuspensionUnderTheErrorHandlerOf($worker, \Closure::fromCallable([$worker, 'install']));

        self::assertSame(['forwarded'], $worker::$log);
    }

    public function testAStaleClosureHandlerForwardsAnErrorToAMagicErrorHandlerMethod(): void
    {
        $worker = new class {
            public array $log = [];

            public function __call(string $name, array $arguments): bool
            {
                $this->log[] = $name . ':' . $arguments[1];
                return true;
            }
        };
        $this->triggerAWarningAfterASuspensionUnderTheErrorHandlerOf(new class {}, static function () use ($worker): void {
            \set_error_handler([$worker, 'report']);
        });

        self::assertSame(['report:forwarded'], $worker->log);
    }

    public function testAWarningInAScopeThatAClosureHandlerStartsIsConvertedWithAReusedFiber(): void
    {
        $warm = new Deferred();
        $this->root->startSignal(static fn(): mixed => Awaiter::await($warm->promise()), EncodedValues::empty(), 'warm');
        $warm->resolve(null);
        $this->flush();
        $error = null;

        $this->root->startSignal(
            new MethodHandler(new class {}, new \ReflectionFunction(static function () use (&$error): void {
                Workflow::async(static function (): mixed {
                    $values = [];
                    return $values['missing'];
                })->then(null, static function (\Throwable $e) use (&$error): void {
                    $error = $e;
                });
            })),
            EncodedValues::empty(),
            'signal',
        );
        $this->flush();

        self::assertSame(\BadMethodCallException::class, $error === null ? null : $error::class);
    }

    public function testWorkflowFailsOnTypeErrorFromItsBodyAfterASuspension(): void
    {
        $gate = new Deferred();
        $failure = null;
        $this->root->catch(static function (\Throwable $error) use (&$failure): void {
            $failure = $error;
        });

        $this->root->start(
            new MethodHandler(new class {}, new \ReflectionFunction(static function (int $value) use ($gate): int {
                Workflow::await($gate->promise());

                return \strlen([]);
            })),
            EncodedValues::fromValues([1]),
            false,
        );
        $gate->resolve(null);

        self::assertInstanceOf(\TypeError::class, $failure);
        self::assertSame(\TypeError::class, $failure::class);
        self::assertSame('strlen(): Argument #1 ($string) must be of type string, array given', $failure->getMessage());
    }

    public function testSignalHandlerSkipsArgumentsThatCannotBeDecoded(): void
    {
        $result = 'pending';
        $this->root->then(static function (mixed $value) use (&$result): void {
            $result = $value;
        });
        $converter = DataConverter::createDefault();

        $this->root->startSignal(
            new MethodHandler(new class {}, new \ReflectionFunction(static fn(int $value): int => $value)),
            EncodedValues::fromPayloadCollection(
                EncodedValues::fromValues(['not an integer'], $converter)->toPayloads()->getPayloads(),
                $converter,
            ),
            'signal',
        );

        self::assertNull($result);
    }

    public function testSignalHandlerSkipsArgumentsThatDoNotMatchItsParameters(): void
    {
        $result = 'pending';
        $this->root->then(static function (mixed $value) use (&$result): void {
            $result = $value;
        });

        $this->root->startSignal(
            new MethodHandler(new class {}, new \ReflectionFunction(static fn(int $value): int => $value)),
            EncodedValues::fromValues(['not an integer']),
            'signal',
        );

        self::assertNull($result);
    }

    public function testSignalHandlerOfAnAnonymousClassSkipsMissingArguments(): void
    {
        $result = 'pending';
        $this->root->then(static function (mixed $value) use (&$result): void {
            $result = $value;
        });
        $workflow = new class {
            public function changed(int $value): void {}
        };

        $this->root->startSignal(
            new MethodHandler($workflow, new \ReflectionMethod($workflow, 'changed')),
            EncodedValues::empty(),
            'signal',
        );

        self::assertNull($result);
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
        $prototype = new WorkflowPrototype('scope-fiber-lifecycle-test', null, new \ReflectionClass($workflow));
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
        $this->root = new ScopeLifecycleRootScope($services);
        $this->scopeContext = $this->root->bind($context);
    }

    private function completeAfterACancelledAsyncScope(): array
    {
        $root = null;
        $child = null;
        $seen = null;
        $this->root->then(static function () use (&$seen): void {
            $seen = Workflow::getCurrentContext();
        });

        $this->startRoot(static function () use (&$root, &$child): int {
            $root = Workflow::getCurrentContext();
            Workflow::async(static function () use (&$child): int {
                $child = Workflow::getCurrentContext();
                return 42;
            })->cancel();

            return 1;
        });

        return [$root, $child, $seen];
    }

    private function triggerAnErrorAfterASuspensionUnderTheErrorHandlerOf(object $workflow, object $handler, \Closure $raise): void
    {
        $pending = new Deferred();
        $handler->install();

        try {
            $this->root->startSignal(
                new MethodHandler($workflow, new \ReflectionFunction(static function () use ($pending, $raise): void {
                    \set_error_handler(static fn(): bool => true);
                    Awaiter::await($pending->promise());
                    \restore_error_handler();
                    $raise();
                })),
                EncodedValues::empty(),
                'signal',
            );
            $pending->resolve(null);
            $this->flush();
        } finally {
            \restore_error_handler();
        }
    }

    private function triggerAWarningAfterASuspensionUnderTheErrorHandlerOf(object $workflow, \Closure $install): void
    {
        $pending = new Deferred();
        $install();

        try {
            $this->root->startSignal(
                new MethodHandler($workflow, new \ReflectionFunction(static function () use ($pending): void {
                    \set_error_handler(static fn(): bool => true);
                    Awaiter::await($pending->promise());
                    \restore_error_handler();
                    \trigger_error('forwarded', \E_USER_WARNING);
                })),
                EncodedValues::empty(),
                'signal',
            );
            $pending->resolve(null);
            $this->flush();
        } finally {
            \restore_error_handler();
        }
    }

    protected function tearDown(): void
    {
        FeatureFlags::$keepHandlerBodyErrors = false;
        FeatureFlags::$isolateScopeContexts = false;
        Workflow::setCurrentContext(null);
    }

    private function updateInput(): UpdateInput
    {
        return new UpdateInput('update', 'update-id', $this->scopeContext->getInfo(), EncodedValues::empty(), Header::empty(), false);
    }

    private function startRoot(callable $handler): void
    {
        $this->root->start(
            static fn(ValuesInterface $values): mixed => $handler(),
            EncodedValues::empty(),
            false,
        );
    }

    private function flush(): void
    {
        for ($i = 0; $i < 5; ++$i) {
            $this->factory->tick();
        }
    }
}

final class ScopeLifecycleRootScope extends Scope
{
    public function bind(WorkflowContext $context): ScopeContext
    {
        $this->setContext($context);

        return $this->scopeContext;
    }
}
