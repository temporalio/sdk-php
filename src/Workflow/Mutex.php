<?php

declare(strict_types=1);

namespace Temporal\Workflow;

use React\Promise\Deferred;
use Temporal\Internal\Workflow\Process\Awaiter;
use Temporal\Promise;

/**
 * Use the mutex as an await condition when the Workflow should continue only
 * after the current owner releases it.
 *
 * ```
 *  $this->mutex = new Mutex();
 *
 *  // Continue only when the lock is released
 *  Workflow::await($this->mutex);
 * ```
 */
final class Mutex
{
    private bool $locked = false;

    /** @var Deferred[] */
    private array $waiters = [];

    /**
     * Lock the mutex.
     *
     * ```
     *  // Continue only when the lock is acquired
     *  $this->mutex->lock();
     * ```
     *
     * @return self The acquired mutex.
     */
    public function lock(): self
    {
        Awaiter::assertManaged();

        if ($this->tryLock()) {
            Awaiter::await(Promise::resolve($this));
            return $this;
        }

        $waiter = new Deferred();
        $this->waiters[] = $waiter;
        Awaiter::await($waiter->promise());

        return $this;
    }

    /**
     * Try to lock the mutex.
     *
     * @return bool Returns true if the mutex was successfully locked, false otherwise.
     */
    public function tryLock(): bool
    {
        if ($this->locked) {
            return false;
        }

        $this->locked = true;
        return true;
    }

    /**
     * Release the lock.
     */
    public function unlock(): void
    {
        if ($this->waiters === []) {
            $this->locked = false;
            return;
        }

        \array_shift($this->waiters)->resolve($this);
    }

    /**
     * Check if the mutex is locked.
     */
    public function isLocked(): bool
    {
        return $this->locked;
    }
}
