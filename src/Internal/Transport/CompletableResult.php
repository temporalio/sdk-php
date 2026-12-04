<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Transport;

use React\Promise\Deferred;
use React\Promise\PromiseInterface;
use Temporal\Worker\LoopInterface;
use Temporal\Internal\Support\Facade;
use Temporal\Workflow\WorkflowContextInterface;

use function React\Promise\reject;
use function React\Promise\resolve;

/**
 * @template T of mixed
 * @implements CompletableResultInterface<T>
 */
class CompletableResult implements CompletableResultInterface
{
    private bool $resolved = false;

    /**
     * @var mixed
     */
    private $value;

    private WorkflowContextInterface $context;
    private LoopInterface $loop;
    private PromiseInterface $promise;
    private ?\Throwable $error = null;
    private ?Deferred $deferred = null;
    private ?PromiseInterface $settled = null;
    private string $layer;

    /**
     * @var list<array{callable(mixed): mixed, callable(\Throwable): mixed}>
     */
    private array $awaiters = [];

    /**
     * CompletableResult constructor.
     */
    public function __construct(
        WorkflowContextInterface $context,
        LoopInterface $loop,
        PromiseInterface $promise,
        string $layer,
    ) {
        $this->context = $context;
        $this->loop = $loop;
        $this->layer = $layer;

        $this->promise = $promise->then(
            $this->onFulfilled(...),
            $this->onRejected(...),
        );
    }

    public function isComplete(): bool
    {
        return $this->resolved;
    }

    /**
     * @return mixed
     */
    public function getValue()
    {
        return $this->value;
    }

    /**
     * @param (callable(mixed): mixed)|null $onFulfilled
     * @param (callable(\Throwable): mixed)|null $onRejected
     */
    public function then(
        ?callable $onFulfilled = null,
        ?callable $onRejected = null,
        ?callable $onProgress = null,
    ): PromiseInterface {
        return $this->promise()
            ->then($this->wrapContext($onFulfilled), $this->wrapContext($onRejected));
        //return new Future($promise, $this->worker);
    }

    /**
     * @return PromiseInterface<T>
     */
    public function promise(): PromiseInterface
    {
        if ($this->deferred === null) {
            $this->deferred = new Deferred();

            foreach ($this->awaiters as [$onFulfilled, $onRejected]) {
                $this->then($onFulfilled, $onRejected);
            }

            $this->awaiters = [];

            if ($this->settled !== null) {
                $this->deferred->resolve($this->settled);
            }
        }

        return $this->deferred->promise();
    }

    /**
     * @param callable(mixed): mixed $onFulfilled
     * @param callable(\Throwable): mixed $onRejected
     */
    public function addAwaiter(callable $onFulfilled, callable $onRejected): void
    {
        if ($this->deferred !== null) {
            $this->then($onFulfilled, $onRejected);
            return;
        }

        if ($this->settled !== null) {
            $this->notify($this->settled, $onFulfilled, $onRejected);
            return;
        }

        $this->awaiters[] = [$onFulfilled, $onRejected];
    }

    public function catch(callable $onRejected): PromiseInterface
    {
        return $this->promise()
            ->catch($this->wrapContext($onRejected));
    }

    public function finally(callable $onFulfilledOrRejected): PromiseInterface
    {
        return $this->promise()
            ->finally($this->wrapContext($onFulfilledOrRejected));
    }

    public function cancel(): void
    {
        Facade::usingContext($this->context, $this->promise()->cancel(...));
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

    private function onFulfilled(mixed $result): void
    {
        $this->resolved = true;
        $this->value = $result;

        $this->loop->once(
            $this->layer,//LoopInterface::ON_CALLBACK,
            $this->settle(...),
        );
    }

    private function onRejected(\Throwable $e): void
    {
        $this->resolved = true;
        $this->error = $e;

        $this->loop->once(
            $this->layer,//  LoopInterface::ON_CALLBACK,
            $this->settle(...),
        );
    }

    private function settle(): void
    {
        $deferred = $this->deferred;
        if ($deferred !== null) {
            Facade::usingContext($this->context, function () use ($deferred): void {
                if ($this->error === null) {
                    $deferred->resolve($this->value);
                    return;
                }

                $deferred->reject($this->error);
            });
            return;
        }

        $settled = $this->settled = $this->error === null ? resolve($this->value) : reject($this->error);
        $awaiters = $this->awaiters;
        $this->awaiters = [];

        foreach ($awaiters as [$onFulfilled, $onRejected]) {
            $this->notify($settled, $onFulfilled, $onRejected);
        }
    }

    private function notify(PromiseInterface $settled, callable $onFulfilled, callable $onRejected): void
    {
        Facade::usingContext($this->context, static fn(): PromiseInterface => $settled->then($onFulfilled, $onRejected));
    }

    /**
     * @template TParam of mixed
     * @template TReturn of mixed
     * @param (callable(TParam): TReturn)|null $callback
     * @return ($callback is null ? null : (callable(TParam): TReturn))
     */
    private function wrapContext(?callable $callback): ?callable
    {
        if ($callback === null) {
            return null;
        }

        return fn(mixed $value = null): mixed => Facade::usingContext(
            $this->context,
            static fn(): mixed => $callback($value),
        );
    }
}
