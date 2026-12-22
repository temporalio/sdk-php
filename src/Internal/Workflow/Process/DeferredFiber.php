<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Workflow\Process;

use Temporal\DataConverter\ValuesInterface;
use Temporal\Exception\InvalidSuspendException;
use Temporal\Internal\Declaration\MethodHandler;
use Temporal\Internal\Support\Facade;
use Temporal\Workflow;

/**
 * @internal
 * @psalm-internal Temporal
 * @psalm-suppress PropertyNotSetInConstructor
 */
final class DeferredFiber
{
    private const IDLE_FIBER_LIMIT = 1024;
    private const MIN_IDLE_FIBERS = 8;

    /** @var list<\Fiber> */
    private static array $idleFibers = [];

    private static int $fibersTakenInBatch = 0;
    private static int $fibersReturnedInBatch = 0;
    private static int $fiberDemand = 0;
    private \Closure $task;
    private ?\Fiber $fiber = null;
    private bool $started = false;
    private bool $returned = false;
    private mixed $return = null;
    private ?object $exitContext = null;

    /** @var list<\Closure(\Throwable): mixed> */
    private array $catchers = [];

    private function __construct() {}

    /**
     * @param MethodHandler|\Closure(ValuesInterface): mixed $handler
     */
    public static function fromHandler(
        MethodHandler|\Closure $handler,
        ValuesInterface $values,
    ): self {
        $self = new self();
        /** @psalm-suppress UnsupportedPropertyReferenceUsage */
        $returned = &$self->returned;
        /** @psalm-suppress UnsupportedPropertyReferenceUsage */
        $return = &$self->return;
        /** @psalm-suppress UnsupportedPropertyReferenceUsage */
        $exitContext = &$self->exitContext;
        $self->task = static function () use ($handler, $values, &$returned, &$return, &$exitContext): void {
            try {
                $result = $handler($values);

                if ($result instanceof \Generator) {
                    throw new InvalidSuspendException(
                        'Generator workflow handlers are no longer supported. '
                        . 'Call Temporal workflow APIs directly instead of yielding them.',
                    );
                }

                $return = $result;
                $returned = true;
            } finally {
                $exitContext = Facade::getCurrentContext();
                Workflow::setCurrentContext(null);
            }
        };

        return $self;
    }

    public static function releaseIdleFibers(): void
    {
        self::$idleFibers = [];
        self::$fiberDemand = 0;
        self::$fibersTakenInBatch = 0;
        self::$fibersReturnedInBatch = 0;
    }

    public static function trimIdleFibers(): void
    {
        self::$fiberDemand = match (true) {
            self::$fibersReturnedInBatch > self::$fibersTakenInBatch => \max(self::$fiberDemand, \count(self::$idleFibers)),
            self::$fibersTakenInBatch > self::$fibersReturnedInBatch => \max(self::$fibersTakenInBatch, self::$fiberDemand),
            default => \max(self::$fibersTakenInBatch, self::$fiberDemand - \max(1, self::$fiberDemand >> 8)),
        };
        self::$fibersTakenInBatch = 0;
        self::$fibersReturnedInBatch = 0;
        $keep = \max(self::MIN_IDLE_FIBERS, self::$fiberDemand);

        if (\count(self::$idleFibers) > $keep) {
            self::$idleFibers = \array_slice(self::$idleFibers, 0, $keep);
        }
    }

    public function start(): mixed
    {
        if ($this->started) {
            throw new \LogicException('Cannot start a workflow Fiber more than once.');
        }

        $this->started = true;
        ++self::$fibersTakenInBatch;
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

    public function getExitContext(): ?object
    {
        return $this->exitContext;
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
            ++self::$fibersReturnedInBatch;
        }

        $this->fiber = null;
        Awaiter::popStaleErrorHandlers();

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
