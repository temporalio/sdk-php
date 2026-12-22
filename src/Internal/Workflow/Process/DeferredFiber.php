<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Workflow\Process;

use React\Promise\PromiseInterface;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Exception\InvalidSuspendException;
use Temporal\Internal\Declaration\MethodHandler;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowContextInterface;

/**
 * @internal
 * @psalm-internal Temporal
 * @psalm-suppress PropertyNotSetInConstructor
 */
final class DeferredFiber
{
    private const IDLE_FIBER_LIMIT = 8;

    /** @var list<\Fiber> */
    private static array $idleFibers = [];

    private \Closure $task;
    private ?\Fiber $fiber = null;
    private bool $started = false;
    private bool $returned = false;
    private mixed $return = null;

    /** @var list<\Closure(\Throwable): mixed> */
    private array $catchers = [];

    private function __construct() {}

    /**
     * @param MethodHandler|\Closure(ValuesInterface): mixed $handler
     */
    public static function fromHandler(
        MethodHandler|\Closure $handler,
        ValuesInterface $values,
        WorkflowContextInterface $context,
    ): self {
        $self = new self();
        /** @psalm-suppress UnsupportedPropertyReferenceUsage */
        $returned = &$self->returned;
        /** @psalm-suppress UnsupportedPropertyReferenceUsage */
        $return = &$self->return;
        $self->task = static function () use ($handler, $values, $context, &$returned, &$return): void {
            Workflow::setCurrentContext($context);

            try {
                $result = $handler($values);

                if ($result instanceof \Generator) {
                    throw new InvalidSuspendException(
                        'Generator workflow handlers are no longer supported. '
                        . 'Call Temporal workflow APIs directly instead of yielding them.',
                    );
                }

                if ($result instanceof PromiseInterface) {
                    throw new InvalidSuspendException(
                        'Promise-returning workflow handlers are not supported. '
                        . 'Call direct workflow APIs, or await an async scope explicitly.',
                    );
                }

                $return = $result;
                $returned = true;
            } finally {
                Workflow::setCurrentContext(null);
            }
        };

        return $self;
    }

    public function start(): mixed
    {
        if ($this->started) {
            throw new \LogicException('Cannot start a workflow Fiber more than once.');
        }

        $this->started = true;
        $fiber = \array_pop(self::$idleFibers) ?? self::createFiber();
        $this->fiber = $fiber;

        Awaiter::enter($fiber);

        try {
            return $this->collect($fiber, $fiber->resume($this->task));
        } catch (\Throwable $e) {
            $this->handleException($e);
        } finally {
            Awaiter::leave();
            $this->unregisterIfTerminated();
        }
    }

    public function resume(mixed $value): mixed
    {
        $fiber = $this->fiber;

        if ($fiber === null || !$fiber->isSuspended()) {
            throw new \LogicException('Cannot resume a workflow Fiber that is not suspended.');
        }

        Awaiter::enter($fiber);

        try {
            return $this->collect($fiber, $fiber->resume($value));
        } catch (\Throwable $e) {
            $this->handleException($e);
        } finally {
            Awaiter::leave();
            $this->unregisterIfTerminated();
        }
    }

    public function throw(\Throwable $exception): mixed
    {
        $fiber = $this->fiber;

        if ($fiber === null || !$fiber->isSuspended()) {
            throw new \LogicException('Cannot throw an exception into a workflow Fiber that is not suspended.');
        }

        Awaiter::enter($fiber);

        try {
            return $this->collect($fiber, $fiber->throw($exception));
        } catch (\Throwable $e) {
            $this->handleException($e);
        } finally {
            Awaiter::leave();
            $this->unregisterIfTerminated();
        }
    }

    public function isStarted(): bool
    {
        return $this->started;
    }

    public function isSuspended(): bool
    {
        return $this->fiber !== null && $this->fiber->isSuspended();
    }

    public function isTerminated(): bool
    {
        return $this->fiber === null ? $this->started : $this->fiber->isTerminated();
    }

    public function getReturn(): mixed
    {
        if (!$this->isTerminated()) {
            throw new \LogicException('Cannot get the return value of a workflow Fiber that has not terminated.');
        }

        return $this->return;
    }

    /**
     * @param \Closure(\Throwable): mixed $handler
     */
    public function catch(callable $handler): self
    {
        $this->catchers[] = $handler(...);
        return $this;
    }

    public function __destruct()
    {
        if ($this->fiber === null) {
            return;
        }

        Awaiter::enter($this->fiber);

        try {
            $this->fiber = null;
        } finally {
            Awaiter::leave();
        }
    }

    private static function createFiber(): \Fiber
    {
        $fiber = new \Fiber(static function (): void {
            $task = \Fiber::suspend();

            while (true) {
                $task();
                unset($task);
                $task = \Fiber::suspend();
            }
        });
        $fiber->start();

        Awaiter::register($fiber);

        return $fiber;
    }

    private function collect(\Fiber $fiber, mixed $suspended): mixed
    {
        if (!$this->returned) {
            Awaiter::countSuspension($fiber);
            return $suspended;
        }

        if (\count(self::$idleFibers) < self::IDLE_FIBER_LIMIT) {
            self::$idleFibers[] = $fiber;
        }

        $this->fiber = null;

        return null;
    }

    private function unregisterIfTerminated(): void
    {
        if ($this->fiber !== null && $this->fiber->isTerminated()) {
            Awaiter::unregister($this->fiber);
        }
    }

    private function handleException(\Throwable $e): never
    {
        foreach ($this->catchers as $catcher) {
            try {
                $catcher($e);
            } catch (\Throwable) {
            }
        }

        $this->catchers = [];

        throw $e;
    }
}
