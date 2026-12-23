<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class BaseClock
{
    public static function tick() { return time(); }
}

class FirstClock extends BaseClock {}
class SecondClock extends BaseClock {}

#[WorkflowInterface]
final class ShortestWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [$this->longer(), SecondClock::tick()];
    }

    private function longer()
    {
        return FirstClock::tick();
    }
}
