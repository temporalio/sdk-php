<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Schedule\Spec;

use Temporal\Client\Schedule\Spec\ScheduleState;

#[\Testo\Codecov\Covers(\Temporal\Client\Schedule\Spec\ScheduleState::class)]
class ScheduleStateTestCase
{
    #[\Testo\Test]
    public function testWithNotes(): void
    {
        $init = ScheduleState::new();

        $new = $init->withNotes('test');

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->notes, '', 'default value was not changed');
        \Testo\Assert::same($new->notes, 'test');
    }

    #[\Testo\Test]
    public function testWithPaused(): void
    {
        $init = ScheduleState::new();

        $new = $init->withPaused(true);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::false($init->paused, 'default value was not changed');
        \Testo\Assert::true($new->paused);
    }

    #[\Testo\Test]
    public function testWithLimitedActions(): void
    {
        $init = ScheduleState::new();

        $new = $init->withLimitedActions(true);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::false($init->limitedActions, 'default value was not changed');
        \Testo\Assert::true($new->limitedActions);
    }

    #[\Testo\Test]
    public function testWithRemainingActions(): void
    {
        $init = ScheduleState::new();

        $new = $init->withRemainingActions(5);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->remainingActions, 0, 'default value was not changed');
        \Testo\Assert::same($new->remainingActions, 5);
    }
}
