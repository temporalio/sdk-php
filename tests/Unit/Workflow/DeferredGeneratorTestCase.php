<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Workflow;

use Temporal\DataConverter\EncodedValues;
use Temporal\Internal\Workflow\Process\DeferredGenerator;

/**
 * @psalm-type Action = 'current'|'send'|'key'|'next'|'valid'|'rewind'|'getReturn'
 */
final class DeferredGeneratorTestCase
{
    #[\Testo\Test]
    public function testSimple(): void
    {
        $this->compare(
            fn() => (function () {
                yield 1;
                yield 42 => 2;
                yield 3;
            })(),
            [
                'current', 'key', 'current', 'key',
                'next',
                'current', 'key', 'current', 'key', 'valid',
                'next',
                ['send', 'foo'],
                'current', 'key', 'current', 'key', 'valid',
            ],
        );
    }

    #[\Testo\Test]
    public function testCompareSendingValues(): void
    {
        $this->compare(
            fn() => (function () {
                $a = yield;
                $b = yield $a;
                $c = yield $b;
                return [$a, $b, $c];
            })(),
            [
                ['send', 'foo'],
                ['send', 'bar'],
                ['send', 'baz'],
                'current', 'key', 'current', 'key', 'valid',
            ],
        );
    }

    #[\Testo\Test]
    public function testCompareThrowingExceptions(): void
    {
        $this->compare(
            fn() => (function () {
                try {
                    yield;
                    throw new \Exception('foo');
                } catch (\Exception $e) {
                    yield $e->getMessage();
                }
            })(),
            [
                'current', 'key', 'current', 'key', 'valid',
                'next',
                'current', 'key', 'current', 'key', 'valid',
                'next',
                'rewind',
            ],
        );
    }

    #[\Testo\Test]
    public function testCompareReturn(): void
    {
        $this->compare(
            fn() => (function () {
                yield 1;
                return 2;
            })(),
            [
                'current', 'key', 'current', 'key', 'valid',
                'next',
            ],
        );
    }

    #[\Testo\Test]
    public function testCompareEmpty(): void
    {
        $this->compare(
            fn() => (function () {
                yield from [];
            })(),
            [
                'current', 'key', 'current', 'key', 'valid',
                'next',
                'rewind',
            ],
        );
    }

    #[\Testo\Test]
    public function testCompareEmptyReturn(): void
    {
        $this->compare(
            fn() => (function () {
                return;
                yield;
            })(),
            [
                'current', 'key', 'current', 'key', 'valid',
                'next',
                'getReturn',
            ],
        );
    }

    #[\Testo\Test]
    public function testCompareEmptyThrow(): void
    {
        $this->compare(
            fn() => (function () {
                throw new \Exception('foo');
                yield;
            })(),
            ['current', 'key', 'current', 'key', 'valid', 'getReturn', 'next', 'rewind'],
        );
    }

    #[\Testo\Test]
    public function testCompareEmptyThrowValid(): void
    {
        $this->compare(
            fn() => (function () {
                throw new \Exception('foo');
                yield;
            })(),
            ['valid', 'valid'],
        );
    }

    #[\Testo\Test]
    public function testCompareEmptyThrowGetKey(): void
    {
        $this->compare(
            fn() => (function () {
                throw new \Exception('foo');
                yield;
            })(),
            ['key', 'key'],
        );
    }

    #[\Testo\Test]
    public function testLazyNotGeneratorValidGetReturn(): void
    {
        $lazy = DeferredGenerator::fromHandler(fn() => 42, EncodedValues::empty());

        \Testo\Assert::false($lazy->valid());
        \Testo\Assert::same($lazy->getReturn(), 42);
    }

    #[\Testo\Test]
    public function testLazyNotGeneratorCurrent(): void
    {
        $lazy = DeferredGenerator::fromHandler(fn() => 42, EncodedValues::empty());

        \Testo\Assert::null($lazy->current());
    }

    #[\Testo\Test]
    public function testLazyNotGeneratorWithException(): void
    {
        $lazy = DeferredGenerator::fromHandler(fn() => throw new \Exception('foo'), EncodedValues::empty());

        \Testo\Expect::exception(\Exception::class)->withMessageContaining('foo');

        $lazy->current();
    }

    #[\Testo\Test]
    public function testLazyNotGeneratorWithException2(): void
    {
        $lazy = DeferredGenerator::fromHandler(fn() => throw new \Exception('foo'), EncodedValues::empty());

        try {
            $lazy->current();
        } catch (\Exception) {
            // ignore
        }

        \Testo\Assert::null($lazy->current());
    }

    #[\Testo\Test]
    public function testLazyOnGeneratorHandler(): void
    {
        $lazy = DeferredGenerator::fromHandler(static function () {
            throw new \LogicException('foo');
            yield;
        }, EncodedValues::empty());

        try {
            $lazy->current();
            \Testo\Assert::fail('Exception was not thrown');
        } catch (\LogicException) {
            // ignore
        }

        \Testo\Assert::null($lazy->current());
    }

    #[\Testo\Test]
    public function testGetResultFromNotStartedGenerator(): void
    {
        $closure = fn() => (function () {
            yield 1;
        });

        $handler = DeferredGenerator::fromHandler($closure, EncodedValues::empty());

        \Testo\Expect::exception(\LogicException::class);
        $handler->getReturn();
    }

    /**
     * @param callable(): \Generator $generatorFactory
     * @param iterable<Action|int, array{Action, mixed}> $actions
     * @return void
     */
    private function compare(
        callable $generatorFactory,
        iterable $actions,
    ): void {
        $c1 = $c2 = null;
        $caught = false;
        $gen = $generatorFactory();
        $def = DeferredGenerator::fromGenerator($generatorFactory());
        $def->catch(function (\Throwable $e) use (&$c1) {
            $c1 = $e;
        });
        $lazy = DeferredGenerator::fromHandler($generatorFactory, EncodedValues::empty());
        $lazy->catch(function (\Throwable $e) use (&$c2) {
            $c2 = $e;
        });


        $i = 0;
        foreach ($actions as $tuple) {
            ++$i;
            $argLess = \is_string($tuple);
            $method = $argLess ? $tuple : $tuple[0];
            $arg = $argLess ? null : $tuple[1];
            $c1 = $c2 = $e = $e2 = $e3 = $result = $result2 = $result3 = null;

            try {
                $result = $argLess ? $gen->$method() : $gen->$method($arg);
            } catch (\Throwable $e) {
                # ignore
            }

            try {
                $result2 = $argLess ? $def->$method() : $def->$method($arg);
            } catch (\Throwable $e2) {
                # ignore
            }

            try {
                $result3 = $argLess ? $lazy->$method() : $lazy->$method($arg);
            } catch (\Throwable $e3) {
                # ignore
            }

            \Testo\Assert::same($result2, $result, "Generator and DeferredGenerator results differ [$i] `$method`");
            \Testo\Assert::same($result3, $result, "Generator and DeferredGenerator results differ [$i] `$method`");
            if ($caught) {
                \Testo\Assert::null($c1, "Error was caught twice [$i] `$method`");
                \Testo\Assert::null($c2, "Error was caught twice [$i] `$method`");
            }
            if ($e !== null) {
                \Testo\Assert::notNull($e2, "Generator and DeferredGenerator exceptions differ [$i] `$method`");
                \Testo\Assert::notNull($e3, "Generator and DeferredGenerator exceptions differ [$i] `$method`");
                if (!$caught && !\in_array($method, ['rewind'], true)) {
                    \Testo\Assert::notNull($c1, "Error was not caught [$i] `$method`");
                    \Testo\Assert::notNull($c2, "Error was not caught [$i] `$method`");
                    $caught = true;
                }
            } else {
                \Testo\Assert::null($e2, "Generator and DeferredGenerator exceptions differ [$i] `$method`");
                \Testo\Assert::null($e3, "Generator and DeferredGenerator exceptions differ [$i] `$method`");
                \Testo\Assert::null($c1, "There must be no error caught [$i] `$method`");
                \Testo\Assert::null($c2, "There must be no error caught [$i] `$method`");
            }
        }
    }
}
