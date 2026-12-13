<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Schedule\Spec;

use Temporal\Client\Schedule\Spec\Range;

#[\Testo\Codecov\Covers(\Temporal\Client\Schedule\Spec\Range::class)]
class RangeTestCase
{
    #[\Testo\Test]
    public function testWithStart(): void
    {
        $init = Range::new(0, 50, 2);

        $new = $init->withStart(5);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($new->step, 2);
        \Testo\Assert::same($init->start, 0, 'init value was not changed');
        \Testo\Assert::same($new->start, 5);
    }

    #[\Testo\Test]
    public function testWithEnd(): void
    {
        $init = Range::new(0, 50, 1);

        $new = $init->withEnd(5);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->end, 50, 'init value was not changed');
        \Testo\Assert::same($new->end, 5);
    }

    #[\Testo\Test]
    public function testWithStep(): void
    {
        $init = Range::new(0, 50);

        $new = $init->withStep(5);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->step, 1, 'init value was not changed');
        \Testo\Assert::same($new->step, 5);
    }
}
