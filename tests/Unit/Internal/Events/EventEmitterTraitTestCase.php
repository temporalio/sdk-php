<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Events;

use PHPUnit\Framework\TestCase;
use Temporal\Internal\Events\EventEmitterTrait;
use Temporal\Worker\FeatureFlags;

final class EventEmitterTraitTestCase extends TestCase
{
    private bool $flatWorkflowLoop;

    protected function setUp(): void
    {
        $this->flatWorkflowLoop = FeatureFlags::$flatWorkflowLoop;
    }

    protected function tearDown(): void
    {
        FeatureFlags::$flatWorkflowLoop = $this->flatWorkflowLoop;
    }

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

        self::assertSame(['a', 'b', 'c'], $seen);
    }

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

        self::assertSame(['first', 'late'], $seen);
    }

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

        self::assertSame(['outer', 'nested', 'after nested'], $seen);
    }

    public function testEmittingAnUnknownEventIsANoOp(): void
    {
        $this->emitter()->emit('nothing', ['argument']);

        self::assertTrue(true);
    }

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

        self::assertSame([[42, 'x'], [42, 'x']], $seen);
    }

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

        self::assertSame($count, $ran);
        self::assertLessThan(
            1.0,
            $elapsed,
            \sprintf('Draining %d callbacks took %.2f s; the queue is not drained in linear time.', $count, $elapsed),
        );
    }

    public function testATickCalledFromACallbackRunsNestedWhenTheFlatLoopIsOff(): void
    {
        FeatureFlags::$flatWorkflowLoop = false;

        self::assertSame(['a', 'signal', 'b', 'a after tick'], $this->runTickCalledFromACallback());
    }

    public function testATickCalledFromACallbackRestartsTheLayersAfterTheCallbackWhenTheFlatLoopIsOn(): void
    {
        FeatureFlags::$flatWorkflowLoop = true;

        self::assertSame(['a', 'a after tick', 'signal', 'b'], $this->runTickCalledFromACallback());
    }

    public function testACallbackForAnEarlierLayerWaitsForTheNextTickWhenNoTickIsCalled(): void
    {
        FeatureFlags::$flatWorkflowLoop = true;
        $loop = $this->layeredLoop();
        $seen = [];

        $loop->once('tick', static function () use ($loop, &$seen): void {
            $seen[] = 'tick';
            $loop->once('signal', static function () use (&$seen): void {
                $seen[] = 'signal';
            });
        });

        $loop->tick();
        $afterFirstTick = $seen;
        $loop->tick();

        self::assertSame(['tick'], $afterFirstTick);
        self::assertSame(['tick', 'signal'], $seen);
    }

    public function testChainedTicksKeepTheStackDepthConstantWhenTheFlatLoopIsOn(): void
    {
        FeatureFlags::$flatWorkflowLoop = true;
        $loop = $this->layeredLoop();
        $depths = [];
        $chain = static function (int $left) use ($loop, &$depths, &$chain): void {
            $depths[] = \count(\debug_backtrace(\DEBUG_BACKTRACE_IGNORE_ARGS));
            if ($left === 0) {
                return;
            }
            $loop->once('tick', static fn() => $chain($left - 1));
            $loop->tick();
        };

        $loop->once('tick', static fn() => $chain(1_000));
        $loop->tick();

        self::assertCount(1_001, $depths);
        self::assertSame([$depths[0]], \array_values(\array_unique($depths)));
    }

    /**
     * @return list<string>
     */
    private function runTickCalledFromACallback(): array
    {
        $loop = $this->layeredLoop();
        $seen = [];

        $loop->once('tick', static function () use ($loop, &$seen): void {
            $seen[] = 'a';
            $loop->once('signal', static function () use (&$seen): void {
                $seen[] = 'signal';
            });
            $loop->tick();
            $seen[] = 'a after tick';
        });
        $loop->once('tick', static function () use (&$seen): void {
            $seen[] = 'b';
        });

        $loop->tick();

        return $seen;
    }

    private function layeredLoop(): object
    {
        return new class {
            use EventEmitterTrait;

            public function tick(): void
            {
                $this->emitLayers('signal', 'tick');
            }
        };
    }

    private function emitter(): object
    {
        return new class {
            use EventEmitterTrait;
        };
    }
}
