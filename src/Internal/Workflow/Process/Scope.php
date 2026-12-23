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
use Temporal\Interceptor\WorkflowInbound\UpdateInput;
use Temporal\Internal\Declaration\MethodHandler;
use Temporal\Internal\Promise\Abandoned;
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
 * Unlike Java implementation, PHP has merged coroutine and cancellation scope into a single instance.
 *
 * @internal CoroutineScope is an internal library class, please do not use it in your code.
 * @psalm-internal Temporal\Internal
 * @implements CancellationScopeInterface<mixed>
 */
class Scope implements CancellationScopeInterface, Destroyable
{
    protected ServiceContainer $services;

    /**
     * Workflow context.
     *
     * @psalm-suppress PropertyNotSetInConstructor
     */
    protected WorkflowContext $context;

    /**
     * Coroutine scope context.
     *
     * @psalm-suppress PropertyNotSetInConstructor
     */
    protected ScopeContext $scopeContext;

    protected Deferred $deferred;

    /**
     * Worker handler generator that yields promises and requests that are processed in the {@see self::next()} method.
     */
    protected DeferredGenerator $coroutine;

    /**
     * Every coroutine runs on its own loop layer.
     *
     * @var non-empty-string
     */
    private string $layer = LoopInterface::ON_TICK;

    /**
     * Each onCancel receives unique ID.
     */
    private int $cancelID = 0;

    /**
     * @var array<callable>
     */
    private array $onCancel = [];

    /**
     * @var array<callable(mixed): mixed>
     */
    private array $onClose = [];

    private bool $detached = false;
    private bool $cancelled = false;
    private bool $closed = false;
    private ?\Throwable $cancelReason = null;
    private ?PromiseInterface $awaiting = null;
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
        // Create a coroutine generator
        $this->coroutine = DeferredGenerator::fromHandler($handler, $values)
            ->catch($this->onException(...));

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
        // Update handler counter
        $id = $this->context->getHandlerState()->addUpdate($input->updateId, $input->updateName);
        $this->then(
            fn() => $this->context->getHandlerState()->removeUpdate($id),
            fn() => $this->context->getHandlerState()->removeUpdate($id),
        );

        $this->then(
            $resolver->resolve(...),
            function (\Throwable $error) use ($resolver): void {
                $this->services->exceptionInterceptor->isRetryable($error)
                    ? $this->scopeContext->panic($error)
                    : $resolver->reject($error);
            },
        );

        // Create a coroutine generator
        $this->coroutine = DeferredGenerator::fromHandler($handler(...), $input->arguments)
            ->catch($this->onException(...));
        $this->next();
    }

    /**
     * @param callable(ValuesInterface): mixed $handler
     * @param non-empty-string $name
     */
    public function startSignal(callable $handler, ValuesInterface $values, string $name): void
    {
        // Update handler counter
        $id = $this->context->getHandlerState()->addSignal($name);
        $this->then(
            fn() => $this->context->getHandlerState()->removeSignal($id),
            fn() => $this->context->getHandlerState()->removeSignal($id),
        );

        // Create a coroutine generator
        $this->coroutine = $this->callSignalHandler($handler, $values);
        $this->next();
    }

    /**
     * @return $this
     */
    public function attach(\Generator $generator): self
    {
        $this->coroutine = DeferredGenerator::fromGenerator($generator)
            ->catch($this->onException(...));

        $this->next();
        return $this;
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
        if ($this->detached || $this->isEvicted()) {
            return;
        }

        if ($this->cancelled) {
            return;
        }

        $this->cancelled = true;
        $this->cancelReason = $reason;

        Facade::usingContext($this->scopeContext, function () use ($reason): void {
            foreach ($this->onCancel as $i => $handler) {
                $this->makeCurrent();
                unset($this->onCancel[$i]);
                $handler($reason);
            }
        });
    }

    /**
     * @param non-empty-string|null $layer
     */
    public function startScope(callable $handler, bool $detached, ?string $layer = null): CancellationScopeInterface
    {
        if ($this->isEvicted()) {
            return new self($this->services);
        }

        $scope = $this->createScope($detached, $layer);
        $scope->start($handler(...), EncodedValues::empty(), false);

        return $scope;
    }

    public function promise(): PromiseInterface
    {
        return $this->deferred->promise();
    }

    public function then(
        ?callable $onFulfilled = null,
        ?callable $onRejected = null,
        ?callable $onProgress = null,
    ): PromiseInterface {
        return $this->deferred->promise()->then($onFulfilled, $onRejected);
    }

    public function catch(callable $onRejected): PromiseInterface
    {
        return $this->deferred->promise()->catch($onRejected);
    }

    public function finally(callable $onFulfilledOrRejected): PromiseInterface
    {
        return $this->deferred->promise()->finally($onFulfilledOrRejected);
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

        // do not cancel already complete promises
        $cleanup = function () use ($cancelID): void {
            Facade::usingContext($this->scopeContext, function () use ($cancelID): void {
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

        // A Destroyable workflow instance may use the Workflow facade from its destroy().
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
        $scope->scopes = $this->scopes;
        $scope->owned = $this->owned;
        $this->scopes[$scope] = true;

        if ($layer !== null) {
            $scope->layer = $layer;
        }

        $cancelID = $this->addOnCancel($scope->cancel(...));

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
     * Call a Signal method. In this case deserialization errors are skipped.
     *
     * @param callable(ValuesInterface): mixed $handler
     */
    protected function callSignalHandler(callable $handler, ValuesInterface $values): DeferredGenerator
    {
        return DeferredGenerator::fromHandler(static function (ValuesInterface $values) use ($handler): mixed {
            try {
                return $handler($values);
            } catch (InvalidArgumentException) {
                // Skip deserialization errors
                return null;
            }
        }, $values)->catch($this->onException(...));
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
                // non-cancellable request
                if ($request instanceof RejectedOnCancelInterface) {
                    $client->request(new Cancel($request->getID()), $this->scopeContext);
                    $client->reject($request, new CanceledFailure('nexus operation cancelled'));
                }

                return;
            }

            $client->request(new Cancel($request->getID()), $this->scopeContext);
        }, $cancellable);

        // do not cancel already complete promises
        $cleanup = function () use ($cancelID): void {
            Facade::usingContext($this->scopeContext, function () use ($cancelID): void {
                $this->context->resolveConditions();
                unset($this->onCancel[$cancelID]);
            });
        };

        $promise->then($cleanup, $cleanup);
    }

    protected function makeCurrent(): void
    {
        Workflow::setCurrentContext($this->scopeContext);
    }

    protected function next(): void
    {
        $this->makeCurrent();
        begin:
        $this->context->resolveConditions();

        try {
            if (!$this->coroutine->valid()) {
                $this->onResult($this->coroutine->getReturn());
                return;
            }
        } catch (\Throwable) {
            $this->onResult(null);
            return;
        }

        $current = $this->coroutine->current();
        $this->context->resolveConditions();

        switch (true) {
            case $current instanceof Workflow\Mutex:
                $this->nextPromise($this->context->await($current));
                break;

            case $current instanceof PromiseInterface:
                $this->nextPromise($current);
                break;

            case $current instanceof Deferred:
                $this->nextPromise($current->promise());
                break;

                // todo ->context or ->scopeContext?
            case $current instanceof RequestInterface:
                $this->nextPromise($this->context->getClient()->request($current, $this->scopeContext));
                break;

            case $current instanceof \Generator:
                $this->nextPromise($this->createScope(false)->attach($current));
                break;

            default:
                try {
                    $this->coroutine->send($current);
                } catch (\Throwable) {
                    // Ignore
                }
                goto begin;
        }
    }

    private static function keysOf(\WeakMap $map): array
    {
        $keys = [];
        foreach ($map as $key => $_) {
            $keys[] = $key;
        }

        return $keys;
    }

    private function addOnCancel(callable $handler, bool $cancellable = true): int
    {
        $id = ++$this->cancelID;

        if (FeatureFlags::$propagateCancellationToNewScopes && $this->cancelled && $cancellable) {
            $this->makeCurrent();
            $handler($this->cancelReason);
            return $id;
        }

        $this->onCancel[$id] = $handler;
        return $id;
    }

    private function nextPromise(PromiseInterface $promise): void
    {
        if ($promise instanceof CancellationScopeInterface && $promise->isCancelled()) {
            $reason = FeatureFlags::$propagateCancellationToNewScopes && $promise instanceof self
                ? $promise->cancelReason
                : null;
            $this->handleError($reason ?? new CanceledFailure(''));
            return;
        }

        $onFulfilled = function (mixed $result): mixed {
            $this->defer(
                function () use ($result): void {
                    $this->makeCurrent();
                    try {
                        $this->coroutine->send($result);
                        $this->next();
                    } catch (\Throwable $e) {
                        $this->onException($e);
                        return;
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

        $this->awaiting = $promise
            ->then($onFulfilled, $onRejected)
            // Handle last error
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
            $this->coroutine->throw($e);
        } catch (\Throwable $e) {
            $this->onException($e);
            return;
        }

        $this->next();
    }

    private function onException(\Throwable $e): void
    {
        if ($this->closed) {
            return;
        }

        $this->closed = true;
        $this->deferred->reject($e);

        $this->makeCurrent();
        $this->context->resolveConditions();

        foreach ($this->onClose as $close) {
            $close($e);
        }
    }

    private function onResult(mixed $result): void
    {
        if ($this->closed) {
            return;
        }

        $this->closed = true;
        $this->deferred->resolve($result);

        $this->makeCurrent();
        $this->context->resolveConditions();

        foreach ($this->onClose as $close) {
            $close($result);
        }
    }

    private function defer(\Closure $tick): void
    {
        $this->services->loop->once(
            $this->layer,
            fn(): mixed => $this->isEvicted() ? null : Facade::usingContext($this->scopeContext, $tick),
        );
        $this->services->queue->count() === 0 and $this->services->loop->tick();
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
        Facade::usingContext($this->scopeContext, function (): void {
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
