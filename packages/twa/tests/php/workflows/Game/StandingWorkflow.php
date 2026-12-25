<?php

declare(strict_types=1);

namespace App\Game;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StandingWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $stock = Stock::activities();
        $first = yield $stock->first();
        if ($first > 1) {
            yield $stock->count(1);
        }
        yield Workflow::await(static fn() => false);
    }
}
