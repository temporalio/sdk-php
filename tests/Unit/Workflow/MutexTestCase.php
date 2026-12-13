<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Workflow;

use Temporal\Workflow\Mutex;

final class MutexTestCase
{
    #[\Testo\Test]
    public function testIsLockedLockUnlock(): void
    {
        $mutex = new Mutex();

        \Testo\Assert::false($mutex->isLocked());
        $mutex->lock();
        \Testo\Assert::true($mutex->isLocked());
        $mutex->unlock();
        \Testo\Assert::false($mutex->isLocked());
    }

    #[\Testo\Test]
    public function testTryLock(): void
    {
        $mutex = new Mutex();

        \Testo\Assert::true($mutex->tryLock());
        \Testo\Assert::false($mutex->tryLock());
        $mutex->unlock();
        \Testo\Assert::true($mutex->tryLock());
    }

    #[\Testo\Test]
    public function testLock(): void
    {
        $result = [false, false, false];

        $mutex = new Mutex();
        \Testo\Assert::true($mutex->tryLock());

        $mutex->lock()->then(function (Mutex $mutex) use (&$result) {
            $result[0] = true;
            $mutex->unlock();
        });
        $mutex->lock()->then(function () use (&$result) {
            $result[1] = true;
        });
        $mutex->lock()->then(function () use (&$result) {
            $result[2] = true;
        });


        \Testo\Assert::same($result, [false, false, false]);

        $mutex->unlock();
        \Testo\Assert::same($result, [true, true, false]);

        $mutex->unlock();
        \Testo\Assert::same($result, [true, true, true]);
    }
}
