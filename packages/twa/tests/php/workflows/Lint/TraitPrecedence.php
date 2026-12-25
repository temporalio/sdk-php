<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TraitPrecedence
{
    use FixedClock, LiveClock { LiveClock::now insteadof FixedClock; }

    #[WorkflowMethod]
    public function run()
    {
        return $this->now();
    }
}
