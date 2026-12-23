<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Workflow\Process;

use Internal\Destroy\Destroyable;
use React\Promise\Deferred;
use React\Promise\PromiseInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\TemporalFailure;
use Temporal\Exception\InvalidArgumentException;
use Temporal\Exception\InvalidSuspendException;
use Temporal\Interceptor\WorkflowInbound\UpdateInput;
use Temporal\Internal\Declaration\Dispatcher\AutowiredPayloads;
use Temporal\Internal\Declaration\MethodHandler;
use Temporal\Internal\Promise\Abandoned;
use Temporal\Internal\Promise\WorkflowPromise;
use Temporal\Internal\ServiceContainer;
use Temporal\Internal\Support\Facade;
use Temporal\Internal\Transport\CompletableResult;
use Temporal\Internal\Transport\Request\Cancel;
use Temporal\Internal\Transport\Request\RejectedOnCancelInterface;
use Temporal\Internal\Workflow\ScopeContext;
use Temporal\Internal\Workflow\WorkflowContext;
use Temporal\Worker\FeatureFlags;
use Temporal\Worker\LoopInterface;
use Temporal\Worker\Transport\Command\RequestInterface;
use Temporal\Workflow;
use Temporal\Workflow\CancellationScopeInterface;

/**
 * @internal CoroutineScope is an internal library class, please do not use it in your code.
 * @psalm-internal Temporal\Internal
 * @implements CancellationScopeInterface<mixed>
 */
class Scope implements CancellationScopeInterface, Destroyable
{
    protected ServiceContainer $services;

    /** @psalm-suppress PropertyNotSetInConstructor */
    protected WorkflowContext $context;

    /** @psalm-suppress PropertyNotSetInConstructor */
    protected ScopeContext $scopeContext;

    protected Deferred $deferred;
    protected DeferredFiber $coroutine;
    private ?PromiseInterface $callbackPromise = null;

    /** @var non-empty-string */
    private string $layer = LoopInterface::ON_TICK;

    private int $cancelID = 0;

    /** @var array<callable> */
    private array $onCancel = [];

    /** @var array<callable(mixed): mixed> */
    private array $onClose = [];

    private bool $detached = false;
    private bool $cancelled = false;
    private bool $closed = false;
    private bool $ownsContext = true;
    private bool $skipInvalidArguments = false;
    private ?\Throwable $cancelReason = null;
    private ?PromiseInterface $awaiting = null;

    /** @var \WeakReference<ScopeContext>|null */
    private ?\WeakReference $releasedScopeContext = null;

    private \WeakMap $scopes;
    private \WeakMap $owned;

    public function __construct(
        ServiceContainer $services,
    ) {
        $this->services = $services;
        $this->deferred = new Deferred();
        $this->scopes = new \WeakMap();
        $this->owned = new \WeakMap();
    }

    public static function cancellationOf(PromiseInterface $promise): ?\Throwable
    {
        if (!$promise instanceof CancellationScopeInterface || !$promise->isCancelled()) {
            return null;
        }

        $reason = FeatureFlags::$propagateCancellationToNewScopes && $promise instanceof self
            ? $promise->cancelReason
            : null;

        return $reason ?? new CanceledFailure('');
    }

    /**
     * @return non-empty-string
     */
    public function getLayer(): string
    {
        return $this->layer;
    }

    public function isDetached(): bool
    {
        return $this->detached;
    }

    public function isCancelled(): bool
    {
        return $this->cancelled;
    }

    public function getContext(): WorkflowContext
    {
        return $this->context;
    }

    /**
     * @param MethodHandler|\Closure(ValuesInterface): mixed $handler
     */
    public function start(MethodHandler|\Closure $handler, ValuesInterface $values, bool $deferred): void
    {
        $this->coroutine = DeferredFiber::fromHandler($handler, $values)
            ->catch($this->onCoroutineException(...));

        $deferred
            ? $this->services->loop->once($this->layer, fn(): mixed => Facade::usingContext($this->scopeContext, $this->next(...)))
            : $this->next();
    }

    /**
     * @param callable(ValuesInterface): mixed $handler Update method handler.
     * @param Deferred $resolver Update method promise resolver.
     */
    public function startUpdate(callable $handler, UpdateInput $input, Deferred $resolver): void
    {
        $id = $this->context->getHandlerState()->addUpdate($input->updateId, $input->updateName);
        $this->deferred->promise()->then(
            fn() => $this->context->getHandlerState()->removeUpdate($id),
            fn() => $this->context->getHandlerState()->removeUpdate($id),
        );

        $this->deferred->promise()->then(
            $resolver->resolve(...),
            function (\Throwable $error) use ($resolver): void {
                $this->services->exceptionInterceptor->isRetryable($error)
                    ? $this->scopeContext()->panic($error)
                    : $resolver->reject($error);
            },
        );

        $this->coroutine = $this->callSignalOrUpdateHandler($handler, $input->arguments);
        $this->next();
    }

    /**
     * @param callable(ValuesInterface): mixed $handler
     * @param non-empty-string $name
     */
    public function startSignal(callable $handler, ValuesInterface $values, string $name): void
    {
        $id = $this->context->getHandlerState()->addSignal($name);
        $this->deferred->promise()->then(
            fn() => $this->context->getHandlerState()->removeSignal($id),
            fn() => $this->context->getHandlerState()->removeSignal($id),
        );

        $this->coroutine = $this->callSignalOrUpdateHandler($handler, $values);
        $this->next();
    }

    public function onCancel(callable $then): self
    {
        $this->addOnCancel($then);
        return $this;
    }

    /**
     * @param callable(mixed): mixed $then An exception instance is passed in case of error.
     * @return $this
     */
    public function onClose(callable $then): self
    {
        $this->onClose[] = $then;
        return $this;
    }

    public function cancel(?\Throwable $reason = null): void
    {
        if ($this->isEvicted()) {
            return;
        }

        if ($this->detached && !FeatureFlags::$cancelDetachedScopesExplicitly) {
            return;
        }

        if ($this->cancelled) {
            return;
        }

        $this->cancelled = true;
        $this->cancelReason = $reason;

        Awaiter::enterCancelHandlers();

        try {
            Facade::usingContext($this->scopeContext(), function () use ($reason): void {
                foreach ($this->onCancel as $i => $handler) {
                    $this->makeCurrent();
                    unset($this->onCancel[$i]);
                    $handler($reason);
                }
            });
        } finally {
            Awaiter::leaveCancelHandlers();
        }
    }

    /**
     * @param non-empty-string|null $layer
     */
    public function startScope(callable $handler, bool $detached, ?string $layer = null): CancellationScopeInterface
    {
        if ($this->isEvicted()) {
            return new self($this->services);
        }

        $savedContext = Facade::getCurrentContext();
        $scope = $this->createScope($detached, $layer);

        try {
            $scope->start($handler(...), EncodedValues::empty(), false);
        } finally {
            if (FeatureFlags::$isolateScopeContexts) {
                Workflow::setCurrentContext($savedContext);
            }
        }

        if ($scope->closed) {
            self::rethrowInvalidSuspend($scope);
        }

        return $scope;
    }

    public function promise(): PromiseInterface
    {
        return $this->deferred->promise();
    }

    public function await(): mixed
    {
        Awaiter::assertManaged();
        return Awaiter::await($this);
    }

    public function then(
        ?callable $onFulfilled = null,
        ?callable $onRejected = null,
        ?callable $onProgress = null,
    ): PromiseInterface {
        return $this->callbackPromise()->then($onFulfilled, $onRejected);
    }

    public function catch(callable $onRejected): PromiseInterface
    {
        return $this->callbackPromise()->catch($onRejected);
    }

    public function finally(callable $onFulfilledOrRejected): PromiseInterface
    {
        return $this->callbackPromise()->finally($onFulfilledOrRejected);
    }

    /**
     * @deprecated use {@see catch()} instead
     */
    public function otherwise(callable $onRejected): PromiseInterface
    {
        return $this->catch($onRejected);
    }

    /**
     * @deprecated use {@see finally()} instead
     */
    public function always(callable $onFulfilledOrRejected): PromiseInterface
    {
        return $this->finally($onFulfilledOrRejected);
    }

    public function deferCallback(\Closure $tick): void
    {
        $this->defer($tick);
    }

    public function ownCallback(CallbackFiber $callback): void
    {
        $this->owned[$callback] = true;
    }

    public function disownCallback(CallbackFiber $callback): void
    {
        unset($this->owned[$callback]);
    }

    public function own(PromiseInterface $promise): void
    {
        $this->owned[$promise] = true;
    }

    /**
     * Connects promise to scope context to be cancelled on promise cancel.
     */
    public function onAwait(Deferred $deferred): void
    {
        $cancelID = $this->addOnCancel(static function (?\Throwable $e = null) use ($deferred): void {
            $deferred->reject($e ?? new CanceledFailure(''));
        });

        $cleanup = function () use ($cancelID): void {
            Facade::usingContext($this->scopeContext(), function () use ($cancelID): void {
                $this->context->resolveConditions();
                unset($this->onCancel[$cancelID]);
            });
        };

        $deferred->promise()->then($cleanup, $cleanup);
    }

    public function destroy(): void
    {
        $this->context->evict();

        $scopes = [...\array_reverse(self::keysOf($this->scopes)), $this];

        foreach ($scopes as $scope) {
            $scope->closeCoroutine();
        }

        $owned = self::keysOf($this->owned);

        foreach ($owned as $callback) {
            if ($callback instanceof CallbackFiber) {
                $callback->close();
            }
        }

        foreach ([...\array_column($scopes, 'awaiting'), ...$owned] as $promise) {
            if ($promise instanceof PromiseInterface && !$promise instanceof CompletableResult) {
                Abandoned::dissolve($promise);
            }
        }

        foreach ($owned as $promise) {
            if ($promise instanceof CompletableResult) {
                $promise->abandon();
            }
        }

        Facade::usingContext($this->scopeContext, function (): void {
            $this->context?->destroy();
            $this->scopeContext?->destroy();
        });

        foreach ($scopes as $scope) {
            $scope->release();
        }
    }

    /**
     * @param non-empty-string|null $layer
     */
    protected function createScope(
        bool $detached,
        ?string $layer = null,
        ?WorkflowContext $context = null,
        ?Workflow\UpdateContext $updateContext = null,
    ): self {
        $scope = new Scope($this->services);
        $scope->setContext($context ?? $this->context, $updateContext);
        $scope->detached = $detached;
        $scope->ownsContext = false;
        $scope->scopes = $this->scopes;
        $scope->owned = $this->owned;
        $this->scopes[$scope] = true;

        if ($layer !== null) {
            $scope->layer = $layer;
        }

        $cancelID = $this->addOnCancel($scope->cancelFromParent(...));

        $scope->onClose(
            function () use ($cancelID): void {
                unset($this->onCancel[$cancelID]);
            },
        );

        return $scope;
    }

    protected function setContext(WorkflowContext $ctx, ?Workflow\UpdateContext $updateContext = null): void
    {
        $this->context = $ctx;
        $this->scopeContext = ScopeContext::fromWorkflowContext(
            $this->context,
            $this,
            $this->onRequest(...),
            $updateContext,
        );
    }

    /**
     * Call a Signal or Update method. In this case deserialization errors are skipped.
     *
     * @param callable(ValuesInterface): mixed $handler
     */
    protected function callSignalOrUpdateHandler(callable $handler, ValuesInterface $values): DeferredFiber
    {
        $this->skipInvalidArguments = true;

        return DeferredFiber::fromHandler($handler(...), $values)
            ->catch($this->onSignalOrUpdateException(...));
    }

    protected function onRequest(RequestInterface $request, PromiseInterface $promise, bool $cancellable = true): void
    {
        $cancelID = $this->addOnCancel(function () use ($request, $cancellable): void {
            $client = $this->context->getClient();
            if ($client->isQueued($request)) {
                $client->cancel($request);
                return;
            }

            if (!$cancellable) {
                if ($request instanceof RejectedOnCancelInterface) {
                    $client->request(new Cancel($request->getID()), $this->scopeContext());
                    $client->reject($request, new CanceledFailure('nexus operation cancelled'));
                }

                return;
            }

            $client->request(new Cancel($request->getID()), $this->scopeContext());
        }, $cancellable);

        $cleanup = function () use ($cancelID): void {
            Facade::usingContext($this->scopeContext(), function () use ($cancelID): void {
                $this->context->resolveConditions();
                unset($this->onCancel[$cancelID]);
            });
        };

        $promise->then($cleanup, $cleanup);
    }

    protected function makeCurrent(): void
    {
        Workflow::setCurrentContext($this->scopeContext());
    }

    protected function next(): void
    {
        $this->makeCurrent();
        $this->context->resolveConditions();

        try {
            $suspended = $this->coroutine->start();
        } catch (\Throwable) {
            return;
        }

        if (FeatureFlags::$isolateScopeContexts) {
            $this->makeCurrent();
        }

        if ($this->coroutine->isTerminated()) {
            $this->settleReturn();
            return;
        }

        $this->advance($suspended);
    }

    private static function keysOf(\WeakMap $map): array
    {
        $keys = [];
        foreach ($map as $key => $_) {
            $keys[] = $key;
        }

        return $keys;
    }

    private static function rethrowInvalidSuspend(self $scope): void
    {
        $invalidSuspend = null;
        $scope->deferred->promise()->catch(static function (\Throwable $e) use (&$invalidSuspend): void {
            if ($e instanceof InvalidSuspendException) {
                $invalidSuspend = $e;
            }
        });

        if ($invalidSuspend !== null) {
            throw $invalidSuspend;
        }
    }

    private function callbackPromise(): PromiseInterface
    {
        return $this->callbackPromise ??= WorkflowPromise::of($this->deferred->promise());
    }

    private function advance(mixed $suspended): void
    {
        $this->skipInvalidArguments = false;
        $this->context->resolveConditions();

        if ($this->coroutine->isTerminated()) {
            $this->settleReturn();
            return;
        }

        if (!$suspended instanceof FiberSuspension) {
            $this->onException(FiberSuspension::unsupported($suspended));
            return;
        }

        $this->nextPromise($suspended->promise);
    }

    private function settleReturn(): void
    {
        $this->restoreExitContext();

        try {
            $this->onResult($this->coroutine->getReturn());
        } catch (\Throwable $e) {
            $this->onException($e);
        }
    }

    private function addOnCancel(callable $handler, bool $cancellable = true): int
    {
        $id = ++$this->cancelID;

        if (FeatureFlags::$propagateCancellationToNewScopes && $this->cancelled && $cancellable) {
            $savedContext = Facade::getCurrentContext();
            Awaiter::enterCancelHandlers();

            try {
                $this->makeCurrent();
                $handler($this->cancelReason);
            } finally {
                Awaiter::leaveCancelHandlers();
                if (FeatureFlags::$isolateScopeContexts) {
                    Workflow::setCurrentContext($savedContext);
                }
            }

            return $id;
        }

        $this->onCancel[$id] = $handler;
        return $id;
    }

    private function nextPromise(PromiseInterface $promise): void
    {
        $cancellation = self::cancellationOf($promise);
        if ($cancellation !== null) {
            $this->handleError($cancellation);
            return;
        }

        $onFulfilled = function (mixed $result): mixed {
            $this->defer(
                function () use ($result): void {
                    $this->makeCurrent();

                    try {
                        $suspended = $this->coroutine->resume($result);
                    } catch (\Throwable) {
                        return;
                    }

                    $this->makeCurrent();

                    try {
                        $this->advance($suspended);
                    } catch (\Throwable $e) {
                        $this->onException($e);
                    }
                },
            );

            return $result;
        };

        $onRejected = function (\Throwable $e): void {
            $this->defer(
                function () use ($e): void {
                    if ($e instanceof TemporalFailure && !$e->hasOriginalStackTrace()) {
                        $e->setOriginalStackTrace($this->context->getStackTrace());
                    }

                    $this->handleError($e);
                },
            );

            throw $e;
        };

        $this->awaiting = ($promise instanceof self ? $promise->deferred->promise() : $promise)
            ->then($onFulfilled, $onRejected)
            ->then(null, static fn(\Throwable $e) => null);
    }

    /**
     * Send error into the coroutine. If the code inside handles exception
     * we continue the flow. If the exception is bubbled up - the scope
     * itself handles it.
     */
    private function handleError(\Throwable $e): void
    {
        $this->makeCurrent();

        try {
            $suspended = $this->coroutine->throw($e);
        } catch (\Throwable) {
            return;
        }

        $this->makeCurrent();
        $this->advance($suspended);
    }

    private function onSignalOrUpdateException(\Throwable $e): void
    {
        $this->restoreExitContext();

        if ($this->skipInvalidArguments && $this->isSkippedHandlerError($e)) {
            $this->skipInvalidArguments = false;
            $this->onResult(null);
            return;
        }

        $this->onException($e);
    }

    private function isSkippedHandlerError(\Throwable $e): bool
    {
        if (FeatureFlags::$keepHandlerBodyErrors) {
            return AutowiredPayloads::isArgumentError($e);
        }

        return $e instanceof InvalidArgumentException;
    }

    private function onCoroutineException(\Throwable $e): void
    {
        $this->restoreExitContext();
        $this->onException($e);
    }

    private function restoreExitContext(): void
    {
        if (!FeatureFlags::$isolateScopeContexts) {
            Workflow::setCurrentContext($this->coroutine->getExitContext());
        }
    }

    private function onException(\Throwable $e): void
    {
        if ($this->closed) {
            return;
        }

        $this->closed = true;
        $this->settle(fn() => $this->deferred->reject($e));
        $this->context->resolveConditions();

        $this->releaseExecutionState($e);
    }

    private function onResult(mixed $result): void
    {
        if ($this->closed) {
            return;
        }

        $this->closed = true;
        $this->settle(fn() => $this->deferred->resolve(
            FeatureFlags::$allowBlockingPromiseCallbacks && $result instanceof PromiseInterface
                ? WorkflowPromise::raw($result)
                : $result,
        ));
        $this->context->resolveConditions();

        $this->releaseExecutionState($result);
    }

    private function settle(\Closure $settle): void
    {
        if (FeatureFlags::$isolateScopeContexts) {
            $this->makeCurrent();
        }

        Awaiter::enterSettle();
        try {
            $settle();
        } finally {
            Awaiter::leave();
        }

        if (!FeatureFlags::$isolateScopeContexts) {
            $this->makeCurrent();
        }
    }

    private function releaseExecutionState(mixed $result): void
    {
        $onClose = $this->onClose;
        $this->onClose = [];

        try {
            unset($this->coroutine);
        } catch (\Throwable) {
        }

        try {
            foreach ($onClose as $close) {
                $close($result);
            }
        } finally {
            if (!$this->ownsContext) {
                $this->releasedScopeContext = \WeakReference::create($this->scopeContext);
                unset($this->scopeContext);
            }
        }
    }

    /**
     * @psalm-suppress RedundantPropertyInitializationCheck
     */
    private function scopeContext(): ScopeContext
    {
        $scopeContext = $this->scopeContext ?? $this->releasedScopeContext?->get();
        if ($scopeContext !== null) {
            return $scopeContext;
        }

        $this->setContext($this->context);
        $scopeContext = $this->scopeContext;

        if ($this->closed && !$this->ownsContext) {
            $this->releasedScopeContext = \WeakReference::create($scopeContext);
            unset($this->scopeContext);
        }

        return $scopeContext;
    }

    private function defer(\Closure $tick): void
    {
        $this->services->loop->once(
            $this->layer,
            fn(): mixed => $this->isEvicted() ? null : Facade::usingContext($this->scopeContext(), $tick),
        );

        if ($this->services->queue->count() === 0) {
            Awaiter::enter(null);

            try {
                $this->services->loop->tick();
            } finally {
                Awaiter::leave();
            }
        }
    }

    private function cancelFromParent(?\Throwable $reason = null): void
    {
        if ($this->detached) {
            return;
        }

        $this->cancel($reason);
    }

    /**
     * @psalm-suppress TypeDoesNotContainType
     */
    private function isEvicted(): bool
    {
        return !isset($this->context) || $this->context->isEvicted();
    }

    private function closeCoroutine(): void
    {
        Facade::usingContext($this->scopeContext(), function (): void {
            try {
                unset($this->coroutine);
            } catch (\Throwable) {
            }
        });
    }

    private function release(): void
    {
        unset(
            $this->coroutine,
            $this->context,
            $this->scopeContext,
            $this->deferred,
            $this->services,
            $this->onCancel,
            $this->onClose,
        );
        $this->awaiting = null;
    }
}
