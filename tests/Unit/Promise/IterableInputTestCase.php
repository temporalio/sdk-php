<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Promise;

use PHPUnit\Framework\TestCase;
use React\Promise\Deferred;
use Temporal\Promise;

final class IterableInputTestCase extends TestCase
{
    public function testAllWaitsForGenerator(): void
    {
        $first = new Deferred();
        $second = new Deferred();
        $result = null;

        Promise::all(self::generate($first->promise(), $second->promise()))
            ->then(static function (array $value) use (&$result): void {
                $result = $value;
            });

        $first->resolve(2);
        self::assertNull($result);
        $second->resolve(3);

        self::assertSame([2, 3], $result);
    }

    public function testAllWaitsForIterator(): void
    {
        $first = new Deferred();
        $second = new Deferred();
        $result = null;

        Promise::all(new \ArrayIterator([$first->promise(), $second->promise()]))
            ->then(static function (array $value) use (&$result): void {
                $result = $value;
            });

        $first->resolve(2);
        self::assertNull($result);
        $second->resolve(3);

        self::assertSame([2, 3], $result);
    }

    public function testMapWaitsForGenerator(): void
    {
        $first = new Deferred();
        $second = new Deferred();
        $result = null;

        Promise::map(self::generate($first->promise(), $second->promise()), static fn(int $value): int => $value * 10)
            ->then(static function (array $value) use (&$result): void {
                $result = $value;
            });

        $first->resolve(2);
        self::assertNull($result);
        $second->resolve(3);

        self::assertSame([20, 30], $result);
    }

    public function testSomeWaitsForGenerator(): void
    {
        $first = new Deferred();
        $second = new Deferred();
        $result = null;

        Promise::some(self::generate($first->promise(), $second->promise()), 2)
            ->then(static function (array $value) use (&$result): void {
                $result = $value;
            });

        $first->resolve(2);
        self::assertNull($result);
        $second->resolve(3);

        self::assertSame([2, 3], $result);
    }

    public function testReduceWaitsForGenerator(): void
    {
        $first = new Deferred();
        $second = new Deferred();
        $result = null;

        Promise::reduce(
            self::generate($first->promise(), $second->promise()),
            static fn(int $carry, int $value): int => $carry + $value,
            1,
        )->then(static function (int $value) use (&$result): void {
            $result = $value;
        });

        $first->resolve(2);
        self::assertNull($result);
        $second->resolve(3);

        self::assertSame(6, $result);
    }

    public function testAllWaitsForGeneratorWithRepeatedKeys(): void
    {
        $first = new Deferred();
        $second = new Deferred();
        $result = null;

        Promise::all((static function () use ($first, $second): \Generator {
            yield from [$first->promise()];
            yield from [$second->promise()];
        })())->then(static function (array $value) use (&$result): void {
            $result = $value;
        });

        $first->resolve(2);
        self::assertNull($result);
        $second->resolve(3);

        self::assertSame([2, 3], $result);
    }

    public function testAllRejectsWhenGeneratorThrows(): void
    {
        $failure = new \RuntimeException('Iteration failed.');
        $error = null;

        Promise::all((static function () use ($failure): \Generator {
            yield Promise::resolve(2);
            throw $failure;
        })())->then(null, static function (\Throwable $reason) use (&$error): void {
            $error = $reason;
        });

        self::assertSame($failure, $error);
    }

    private static function generate(mixed ...$promises): \Generator
    {
        yield from $promises;
    }
}
