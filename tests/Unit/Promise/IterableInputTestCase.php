<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Promise;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use React\Promise\Deferred;
use React\Promise\PromiseInterface;
use Temporal\Promise;
use Temporal\Tests\Unit\Framework\RestoresFeatureFlags;
use Temporal\Worker\FeatureFlags;

final class IterableInputTestCase extends TestCase
{
    use RestoresFeatureFlags;

    protected function setUp(): void
    {
        parent::setUp();
        FeatureFlags::$aggregateNonArrayIterables = true;
    }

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
            'map' => ['first' => 4, 7 => 6],
            'some' => [7 => 3, 'first' => 2],
            'reduce' => 6,
            default => ['first' => 2, 7 => 3],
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
    public function testKeepOldBehaviorWhenFlagIsDisabled(string $operation, bool $generator): void
    {
        FeatureFlags::$aggregateNonArrayIterables = false;
        $started = false;
        $input = (static function () use (&$started): \Generator {
            $started = true;
            yield Promise::resolve(2);
        })();
        if (!$generator) {
            $input = new \ArrayIterator([(new Deferred())->promise()]);
        }
        $result = null;

        self::aggregate($operation, $input)->then(static function (mixed $value) use (&$result): void {
            $result = $value;
        });

        self::assertFalse($started);
        self::assertSame($operation === 'reduce' ? 1 : [], $result);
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
