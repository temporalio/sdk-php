<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Support;

use Temporal\Internal\Support\GarbageCollector;

#[\Testo\Codecov\Covers(\Temporal\Internal\Support\GarbageCollector::class)]
final class GarbageCollectorTestCase
{
    #[\Testo\Data\DataProvider('provideCheck')]
    #[\Testo\Test]
    public function testCheckTicks(int $counter, int $iterations, bool $result): void
    {
        $gc = new GarbageCollector($counter, 3600);

        for ($i = 1; $i < $iterations; ++$i) {
            \Testo\Assert::false($gc->check());
        }

        \Testo\Assert::same($gc->check(), $result);
    }

    #[\Testo\Test]
    public function testCheckOverticked(): void
    {
        $gc = new GarbageCollector(5, 3600);

        \Testo\Assert::false($gc->check());
        \Testo\Assert::false($gc->check());
        \Testo\Assert::false($gc->check());
        \Testo\Assert::false($gc->check());
        \Testo\Assert::true($gc->check());
        \Testo\Assert::true($gc->check());
        \Testo\Assert::true($gc->check());
        \Testo\Assert::true($gc->check());
    }

    #[\Testo\Test]
    public function testCheckTimeout(): void
    {
        $gc = new GarbageCollector(100, 2);

        \Testo\Assert::false($gc->check());
    }

    #[\Testo\Test]
    public function testCheckTriggerTimeout(): void
    {
        $gc = new GarbageCollector(100, 1, \time() - 2);

        \Testo\Assert::true($gc->check());
    }

    public static function provideCheck(): iterable
    {
        yield [1, 1, true];
        yield [2, 1, false];
        yield [3, 2, false];
        yield [10, 9, false];
        yield [10, 10, true];
    }
}
