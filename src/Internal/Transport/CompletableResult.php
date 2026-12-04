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
    private Deferred $deferred;
    private string $layer;

    /**
     * @var \Closure(): void
     */
    private \Closure $onSettled;

    /**
     * CompletableResult constructor.
     *
     * @param \Closure(): void $onSettled
     */
    public function __construct(
        WorkflowContextInterface $context,
        LoopInterface $loop,
        PromiseInterface $promise,
        string $layer,
        \Closure $onSettled,
    ) {
        $this->context = $context;
        $this->loop = $loop;
        $this->deferred = new Deferred();
        $this->layer = $layer;
        $this->onSettled = $onSettled;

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
        return $this->deferred->promise();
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
        try {
            ($this->onSettled)();
        } finally {
            $this->resolved = true;
            $this->value = $result;

            $this->loop->once(
                $this->layer,//LoopInterface::ON_CALLBACK,
                function (): void {
                    Facade::usingContext($this->context, fn() => $this->deferred->resolve($this->value));
                },
            );
        }
    }

    private function onRejected(\Throwable $e): void
    {
        try {
            ($this->onSettled)();
        } finally {
            $this->resolved = true;

            $this->loop->once(
                $this->layer,//  LoopInterface::ON_CALLBACK,
                function () use ($e): void {
                    Facade::usingContext($this->context, fn() => $this->deferred->reject($e));
                },
            );
        }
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
