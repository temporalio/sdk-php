<?php

declare(strict_types=1);

namespace App\Game;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HalfStandingWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $stock = Stock::activities();
        $first = yield $stock->first();
        if ($first > 1) {
            yield Workflow::await(static fn() => false);
        }
    }
}
