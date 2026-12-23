<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Workflow\Process;

use React\Promise\Promise;
use React\Promise\PromiseInterface;
use Temporal\Exception\Failure\TemporalFailure;
use Temporal\Internal\Promise\Abandoned;
use Temporal\Internal\Promise\WorkflowPromise;
use Temporal\Internal\Support\Facade;
use Temporal\Internal\Workflow\ScopeContext;
use Temporal\Internal\Workflow\WorkflowContext;

/**
 * @internal
 * @psalm-internal Temporal
 */
final class CallbackFiber
{
    private const MAX_NESTED_CALLBACKS = 64;

    private static int $nested = 0;

    /** @var list<int> */
    private static array $running = [];

    private ?\Fiber $fiber;
    private bool $done = false;
    private mixed $return = null;
    private ?\Throwable $failure = null;
    private ?PromiseInterface $awaiting = null;
    private WorkflowContext $context;

    private function __construct(
        \Fiber $fiber,
        private ScopeContext $host,
        private ScopeContext $owner,
    ) {
        $this->fiber = $fiber;
        $this->context = $host;
    }

    /**
     * @param array<array-key, mixed> $arguments
     */
    public static function run(callable $callback, array $arguments, ?ScopeContext $owner): mixed
    {
        $context = Facade::getCurrentContext();

        if (!$context instanceof ScopeContext || $context->isReadonly() || Awaiter::isReadOnly()) {
            return WorkflowPromise::raw($callback(...$arguments));
        }

        if (self::$nested >= self::MAX_NESTED_CALLBACKS || Awaiter::forbidsCallbackFibers()) {
            return self::callInline($callback, $arguments);
        }

        $fiber = DeferredFiber::takeIdleFiber();
        $done = false;
        $return = null;
        $failure = null;
        $suspended = null;
        $task = static function () use ($callback, $arguments, &$done, &$return, &$failure): void {
            try {
                $return = $callback(...$arguments);
            } catch (\Throwable $e) {
                $failure = $e;
            }

            $done = true;
        };

        self::$running[] = self::loopId($fiber);
        Awaiter::enter($fiber);
        ++self::$nested;
        try {
            $suspended = $fiber->resume($task);
        } catch (\FiberError) {
            $done = null;
        } finally {
            --self::$nested;
            \array_pop(self::$running);
            Awaiter::leave();
        }

        if ($done === null) {
            DeferredFiber::returnIdleFiber($fiber);
            return self::callInline($callback, $arguments);
        }

        if ($done) {
            DeferredFiber::returnIdleFiber($fiber);
            if ($failure !== null) {
                throw $failure;
            }

            return WorkflowPromise::raw($return);
        }

        Awaiter::countSuspension($fiber);
        $context->resolveConditions();
        $self = new self($fiber, $context, $owner ?? $context);
        /** @psalm-suppress UnsupportedPropertyReferenceUsage */
        $self->done = &$done;
        /** @psalm-suppress UnsupportedPropertyReferenceUsage */
        $self->return = &$return;
        /** @psalm-suppress UnsupportedPropertyReferenceUsage */
        $self->failure = &$failure;

        $promise = new Promise(static function (callable $resolve, callable $reject) use ($self, $suspended): void {
            $self->park($suspended, $resolve, $reject);
        });
        Facade::setCurrentContext($context);

        return $promise;
    }

    public static function isRunning(): bool
    {
        $fiber = \Fiber::getCurrent();

        return $fiber !== null && \end(self::$running) === \spl_object_id($fiber);
    }

    public function close(): void
    {
        $fiber = $this->fiber;
        $this->fiber = null;

        if ($fiber !== null) {
            Facade::usingContext($this->context, static function () use (&$fiber): void {
                \assert($fiber instanceof \Fiber);
                Awaiter::enter($fiber);
                try {
                    $fiber = null;
                } catch (\Throwable) {
                } finally {
                    Awaiter::leave();
                }
            });
        }

        if ($this->awaiting !== null) {
            Abandoned::dissolve($this->awaiting);
        }

        unset($this->context, $this->host, $this->owner);
    }

    private static function loopId(\Fiber $fiber): int
    {
        return Awaiter::isManaged() && !self::isRunning() ? 0 : \spl_object_id($fiber);
    }

    /**
     * @param array<array-key, mixed> $arguments
     */
    private static function callInline(callable $callback, array $arguments): mixed
    {
        Awaiter::enterInlineCallback();
        try {
            return WorkflowPromise::raw($callback(...$arguments));
        } finally {
            Awaiter::leave();
        }
    }

    private function park(mixed $suspended, callable $resolve, callable $reject): void
    {
        if (!$suspended instanceof FiberSuspension) {
            $this->owner->ownCallback($this);
            $reject(FiberSuspension::unsupported($suspended));
            return;
        }

        $context = Facade::getCurrentContext();
        \assert($context instanceof WorkflowContext);
        $this->context = $context;
        $this->owner->ownCallback($this);

        $cancellation = Scope::cancellationOf($suspended->promise);
        if ($cancellation !== null) {
            $this->resume(fn(): mixed => $this->fiber?->throw($cancellation), $resolve, $reject);
            return;
        }

        $this->awaiting = WorkflowPromise::raw($suspended->promise)
            ->then(
                function (mixed $value) use ($resolve, $reject): mixed {
                    $this->host->deferCallback(
                        fn() => $this->resume(fn(): mixed => $this->fiber?->resume($value), $resolve, $reject),
                    );

                    return $value;
                },
                function (\Throwable $e) use ($resolve, $reject): void {
                    $this->host->deferCallback(function () use ($e, $resolve, $reject): void {
                        if ($e instanceof TemporalFailure && !$e->hasOriginalStackTrace()) {
                            $e->setOriginalStackTrace($this->context->getStackTrace());
                        }

                        $this->resume(fn(): mixed => $this->fiber?->throw($e), $resolve, $reject);
                    });

                    throw $e;
                },
            )
            ->then(null, static fn() => null);
    }

    /**
     * @param \Closure(): mixed $switch
     */
    private function resume(\Closure $switch, callable $resolve, callable $reject): void
    {
        $fiber = $this->fiber;
        if ($fiber === null) {
            return;
        }

        Facade::setCurrentContext($this->context);
        self::$running[] = 0;
        Awaiter::enter($fiber);
        ++self::$nested;
        $suspended = null;
        $switchFailure = null;
        try {
            $suspended = $switch();
        } catch (\Throwable $e) {
            $switchFailure = $e;
        } finally {
            --self::$nested;
            \array_pop(self::$running);
            Awaiter::leave();
        }

        if ($this->fiber === null) {
            return;
        }

        $this->context->resolveConditions();

        if ($switchFailure !== null) {
            $this->owner->disownCallback($this);
            $this->close();
            $reject($switchFailure);
            return;
        }

        if (!$this->done) {
            Awaiter::countSuspension($fiber);
            $this->park($suspended, $resolve, $reject);
            return;
        }

        DeferredFiber::returnIdleFiber($fiber);
        $this->fiber = null;
        $this->owner->disownCallback($this);
        $this->awaiting = null;

        if ($this->failure !== null) {
            $reject($this->failure);
            return;
        }

        $resolve(WorkflowPromise::raw($this->return));
    }
}
