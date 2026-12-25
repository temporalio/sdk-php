<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownIncrementWorkflow
{
    #[WorkflowMethod('UnknownIncrement')]
    public function run()
    {
        $count = yield Workflow::sideEffect(static fn(): int => \random_int(1, 5));
        $count++;
        $before = $count--;

        return [$count, $before];
    }
}
