<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Promise;

use React\Promise\Internal\RejectedPromise;
use React\Promise\PromiseInterface;
use Temporal\Internal\Support\Facade;
use Temporal\Internal\Workflow\Process\CallbackFiber;
use Temporal\Internal\Workflow\Process\Scope;
use Temporal\Internal\Workflow\ScopeContext;
use Temporal\Worker\FeatureFlags;

use function React\Promise\_checkTypehint;
use function React\Promise\reject;

/**
 * @internal
 * @psalm-internal Temporal
 * @template T
 * @implements PromiseInterface<T>
 */
final class WorkflowPromise implements PromiseInterface
{
    /**
     * @param PromiseInterface<T> $promise
     */
    private function __construct(
        private readonly PromiseInterface $promise,
    ) {}

    /**
     * @template TValue
     * @param PromiseInterface<TValue> $promise
     * @return PromiseInterface<TValue>
     */
    public static function of(PromiseInterface $promise): PromiseInterface
    {
        if (!FeatureFlags::$allowBlockingPromiseCallbacks || $promise instanceof self || $promise instanceof Scope) {
            return $promise;
        }

        return new self($promise);
    }

    /**
     * @template TValue
     * @param TValue $value
     * @return TValue|PromiseInterface
     */
    public static function unwrap(mixed $value): mixed
    {
        return $value instanceof self ? $value->promise : $value;
    }

    public static function raw(mixed $value): mixed
    {
        if ($value instanceof Scope) {
            return $value->promise();
        }

        return $value instanceof self ? $value->promise : $value;
    }

    public static function callback(callable $callback): callable
    {
        $owner = self::owner();

        if (!FeatureFlags::$allowBlockingPromiseCallbacks || $owner === null) {
            return $callback;
        }

        return static fn(mixed ...$arguments): mixed => CallbackFiber::run($callback, $arguments, $owner);
    }

    public static function onValue(callable $callback): callable
    {
        $owner = self::owner();

        if (!FeatureFlags::$allowBlockingPromiseCallbacks || $owner === null) {
            return $callback;
        }

        return self::byReference($callback, $owner);
    }

    public function then(?callable $onFulfilled = null, ?callable $onRejected = null): PromiseInterface
    {
        $context = Facade::getCurrentContext();
        $owner = $context instanceof ScopeContext ? $context : null;

        if ($onFulfilled !== null) {
            $callback = $onFulfilled;
            $onFulfilled = static fn(mixed &$value): mixed => CallbackFiber::run($callback, [&$value], $owner);
        }

        if ($onRejected !== null) {
            $callback = $onRejected;
            $onRejected = static fn(mixed &$value): mixed => CallbackFiber::run($callback, [&$value], $owner);
        }

        $promise = $this->promise->then($onFulfilled, $onRejected);

        return $promise === $this->promise ? $this : new self($promise);
    }

    public function catch(callable $onRejected): PromiseInterface
    {
        /** @psalm-suppress InternalFunction */
        if ($this->promise instanceof RejectedPromise && !_checkTypehint($onRejected, self::reasonOf($this->promise))) {
            return $this;
        }

        $owner = self::owner();

        return $this->derive($this->promise->catch(
            static function (\Throwable $reason) use ($onRejected, $owner): mixed {
                /** @psalm-suppress InternalFunction */
                if (!_checkTypehint($onRejected, $reason)) {
                    return reject($reason);
                }

                return CallbackFiber::run($onRejected, [$reason], $owner);
            },
        ));
    }

    public function finally(callable $onFulfilledOrRejected): PromiseInterface
    {
        return $this->derive($this->promise->finally(self::callback($onFulfilledOrRejected)));
    }

    public function cancel(): void
    {
        $this->promise->cancel();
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

    private static function byReference(callable $callback, ?ScopeContext $owner): \Closure
    {
        return static fn(mixed &$value): mixed => CallbackFiber::run($callback, [&$value], $owner);
    }

    private static function reasonOf(RejectedPromise $promise): \Throwable
    {
        $reason = (new \ReflectionProperty(RejectedPromise::class, 'reason'))->getValue($promise);
        \assert($reason instanceof \Throwable);

        return $reason;
    }

    private static function owner(): ?ScopeContext
    {
        $context = Facade::getCurrentContext();

        return $context instanceof ScopeContext ? $context : null;
    }

    private function derive(PromiseInterface $promise): PromiseInterface
    {
        return $promise === $this->promise ? $this : new self($promise);
    }
}
