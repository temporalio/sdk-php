<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Events;

use Temporal\Internal\Events\EventEmitterTrait;

final class EventEmitterTraitTestCase
{
    #[\Testo\Test]
    public function testCallbacksRunInRegistrationOrderAndOnlyOnce(): void
    {
        $emitter = $this->emitter();
        $seen = [];

        foreach (['a', 'b', 'c'] as $name) {
            $emitter->once('tick', static function () use ($name, &$seen): void {
                $seen[] = $name;
            });
        }

        $emitter->emit('tick');
        $emitter->emit('tick');

        \Testo\Assert::same($seen, ['a', 'b', 'c']);
    }

    #[\Testo\Test]
    public function testACallbackRegisteredWhileTheEventIsEmittedRunsInTheSameEmit(): void
    {
        $emitter = $this->emitter();
        $seen = [];

        $emitter->once('tick', static function () use ($emitter, &$seen): void {
            $seen[] = 'first';
            $emitter->once('tick', static function () use (&$seen): void {
                $seen[] = 'late';
            });
        });

        $emitter->emit('tick');

        \Testo\Assert::same($seen, ['first', 'late']);
    }

    #[\Testo\Test]
    public function testACallbackRegisteredAfterANestedEmitIsNotDropped(): void
    {
        $emitter = $this->emitter();
        $seen = [];

        $emitter->once('tick', static function () use ($emitter, &$seen): void {
            $seen[] = 'outer';
            $emitter->emit('tick');
            $emitter->once('tick', static function () use (&$seen): void {
                $seen[] = 'after nested';
            });
        });
        $emitter->once('tick', static function () use (&$seen): void {
            $seen[] = 'nested';
        });

        $emitter->emit('tick');

        \Testo\Assert::same($seen, ['outer', 'nested', 'after nested']);
    }

    #[\Testo\Test]
    public function testEmittingAnUnknownEventIsANoOp(): void
    {
        $this->emitter()->emit('nothing', ['argument']);

        \Testo\Assert::true(true);
    }

    #[\Testo\Test]
    public function testArgumentsArePassedToEveryCallback(): void
    {
        $emitter = $this->emitter();
        $seen = [];

        $emitter->once('tick', static function (int $a, string $b) use (&$seen): void {
            $seen[] = [$a, $b];
        });
        $emitter->once('tick', static function (int $a, string $b) use (&$seen): void {
            $seen[] = [$a, $b];
        });

        $emitter->emit('tick', [42, 'x']);

        \Testo\Assert::same($seen, [[42, 'x'], [42, 'x']]);
    }

    #[\Testo\Test]
    public function testDrainingALargeQueueIsLinear(): void
    {
        $emitter = $this->emitter();
        $count = 60_000;
        $ran = 0;

        for ($i = 0; $i < $count; ++$i) {
            $emitter->once('tick', static function () use (&$ran): void {
                ++$ran;
            });
        }

        $started = \microtime(true);
        $emitter->emit('tick');
        $elapsed = \microtime(true) - $started;

        \Testo\Assert::same($ran, $count);
        \Testo\Assert::numeric($elapsed)->lessThan(1.0, \sprintf('Draining %d callbacks took %.2f s; the queue is not drained in linear time.', $count, $elapsed));
    }

    private function emitter(): object
    {
        return new class {
            use EventEmitterTrait;
        };
    }
}
