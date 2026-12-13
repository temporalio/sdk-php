<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Schedule\Spec;

use Temporal\Client\Schedule\Spec\IntervalSpec;

#[\Testo\Codecov\Covers(\Temporal\Client\Schedule\Spec\IntervalSpec::class)]
class IntervalSpecTestCase
{
    #[\Testo\Test]
    public function testWithIntervalInt(): void
    {
        $init = IntervalSpec::new(10, 0);

        $new = $init->withInterval(5);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->interval->format('%y/%h/%i/%s'), '0/0/0/10', 'default value was not changed');
        \Testo\Assert::same($new->interval->format('%y/%h/%i/%s'), '0/0/0/5');
    }

    #[\Testo\Test]
    public function testWithIntervalString(): void
    {
        $init = IntervalSpec::new('P1Y', 0);

        $new = $init->withInterval('P2Y');

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->interval->format('%y/%h/%i/%s'), '1/0/0/0', 'default value was not changed');
        \Testo\Assert::same($new->interval->format('%y/%h/%i/%s'), '2/0/0/0');
    }

    #[\Testo\Test]
    public function testWithIntervalDateInterval(): void
    {
        $init = IntervalSpec::new(new \DateInterval('P5Y'));

        $new = $init->withInterval(new \DateInterval('P2Y'));

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->interval->format('%y/%h/%i/%s'), '5/0/0/0', 'default value was not changed');
        \Testo\Assert::same($new->interval->format('%y/%h/%i/%s'), '2/0/0/0');
        \Testo\Assert::same($init->phase->format('%y/%h/%i/%s'), '0/0/0/0', 'default value was not changed');
    }

    #[\Testo\Test]
    public function testWithPhaseInt(): void
    {
        $init = IntervalSpec::new(5, 10);

        $new = $init->withPhase(5);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->phase->format('%y/%h/%i/%s'), '0/0/0/10', 'default value was not changed');
        \Testo\Assert::same($new->phase->format('%y/%h/%i/%s'), '0/0/0/5');
    }

    #[\Testo\Test]
    public function testWithPhaseString(): void
    {
        $init = IntervalSpec::new(10, 'PT20S');

        $new = $init->withPhase('P2Y');

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->phase->format('%y/%h/%i/%s'), '0/0/0/20', 'default value was not changed');
        \Testo\Assert::same($new->phase->format('%y/%h/%i/%s'), '2/0/0/0');
    }

    #[\Testo\Test]
    public function testWithPhaseDateInterval(): void
    {
        $init = IntervalSpec::new(10, new \DateInterval('PT20S'));

        $new = $init->withPhase(new \DateInterval('P2Y'));

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->phase->format('%y/%h/%i/%s'), '0/0/0/20', 'default value was not changed');
        \Testo\Assert::same($new->phase->format('%y/%h/%i/%s'), '2/0/0/0');
    }
}
