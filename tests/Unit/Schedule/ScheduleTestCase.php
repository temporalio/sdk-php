<?php

declare(strict_types=1);

namespace Schedule;

use Temporal\Client\Schedule\Action\StartWorkflowAction;
use Temporal\Client\Schedule\Policy\SchedulePolicies;
use Temporal\Client\Schedule\Schedule;
use Temporal\Client\Schedule\Spec\ScheduleSpec;
use Temporal\Client\Schedule\Spec\ScheduleState;

#[\Testo\Codecov\Covers(\Temporal\Client\Schedule\Schedule::class)]
class ScheduleTestCase
{
    #[\Testo\Test]
    public function testWithAction(): void
    {
        $init = Schedule::new();

        $new = $init->withAction($a = StartWorkflowAction::new('test-workflow'));

        \Testo\Assert::notSame($new, $init);
        \Testo\Assert::same($new->action, $a);
    }

    #[\Testo\Test]
    public function testWithSpec(): void
    {
        $init = Schedule::new();

        $new = $init->withSpec($s = ScheduleSpec::new());

        \Testo\Assert::notSame($new, $init);
        \Testo\Assert::same($new->spec, $s);
    }

    #[\Testo\Test]
    public function testWithPolicies(): void
    {
        $init = Schedule::new();

        $new = $init->withPolicies($p = SchedulePolicies::new());

        \Testo\Assert::notSame($new, $init);
        \Testo\Assert::same($new->policies, $p);
    }

    #[\Testo\Test]
    public function testWithState(): void
    {
        $init = Schedule::new();

        $new = $init->withState($s = ScheduleState::new());

        \Testo\Assert::notSame($new, $init);
        \Testo\Assert::same($new->state, $s);
    }
}
