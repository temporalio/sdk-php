<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Promise;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use React\Promise\Deferred;
use React\Promise\PromiseInterface;
use Temporal\Promise;

final class IterableInputTestCase extends TestCase
{
    public static function operations(): iterable
    {
        foreach (['all', 'map', 'some', 'reduce'] as $operation) {
            yield $operation . ' generator' => [$operation, true];
            yield $operation . ' iterator' => [$operation, false];
        }
    }

    #[DataProvider('operations')]
    public function testWaitForIterablePromises(string $operation, bool $generator): void
    {
        $first = new Deferred();
        $second = new Deferred();
        $started = false;
        $input = new \ArrayIterator(['first' => $first->promise(), 7 => $second->promise()]);
        if ($generator) {
            $input = (static function () use (&$started, $first, $second): \Generator {
                $started = true;
                yield 'first' => $first->promise();
                yield 7 => $second->promise();
            })();
        }

        $result = null;
        $error = null;
        self::aggregate($operation, $input)->then(
            static function (mixed $value) use (&$result): void {
                $result = $value;
            },
            static function (\Throwable $reason) use (&$error): void {
                $error = $reason;
            },
        );

        if ($generator) {
            self::assertTrue($started);
        }
        self::assertNull($result);
        $second->resolve(3);
        self::assertNull($result);
        $first->resolve(2);

        self::assertNull($error);
        self::assertSame(match ($operation) {
            'map' => ['first' => 4, 0 => 6],
            'some' => [0 => 3, 'first' => 2],
            'reduce' => 6,
            default => ['first' => 2, 0 => 3],
        }, $result);
    }

    #[DataProvider('operations')]
    public function testRejectIterationFailure(string $operation, bool $generator): void
    {
        $failure = new \RuntimeException('Iteration failed.');
        $input = (static function () use ($failure): \Generator {
            yield 'first' => Promise::resolve(2);
            throw $failure;
        })();
        if (!$generator) {
            $input = new \IteratorIterator($input);
        }
        $result = null;
        $error = null;

        self::aggregate($operation, $input)->then(
            static function (mixed $value) use (&$result): void {
                $result = $value;
            },
            static function (\Throwable $reason) use (&$error): void {
                $error = $reason;
            },
        );

        self::assertSame($failure, $error);
        self::assertNull($result);
    }

    #[DataProvider('operations')]
    public function testWaitForPromisesWithRepeatedKeys(string $operation, bool $generator): void
    {
        $first = new Deferred();
        $second = new Deferred();
        $input = (static function () use ($first, $second): \Generator {
            yield from [$first->promise()];
            yield from [$second->promise()];
        })();
        if (!$generator) {
            $input = new \IteratorIterator($input);
        }
        $result = null;

        self::aggregate($operation, $input)->then(static function (mixed $value) use (&$result): void {
            $result = $value;
        });

        $second->resolve(3);
        self::assertNull($result);
        $first->resolve(2);

        self::assertSame(match ($operation) {
            'map' => [4, 6],
            'some' => [1 => 3, 0 => 2],
            'reduce' => 6,
            default => [2, 3],
        }, $result);
    }

    private static function aggregate(string $operation, iterable $input): PromiseInterface
    {
        return match ($operation) {
            'all' => Promise::all($input),
            'map' => Promise::map($input, static fn(int $value): int => $value * 2),
            'some' => Promise::some($input, 2),
            'reduce' => Promise::reduce($input, static fn(int $carry, int $value): int => $carry + $value, 1),
        };
    }
}
