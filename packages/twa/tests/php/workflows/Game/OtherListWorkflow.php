<?php

declare(strict_types=1);

namespace App\Game;

use Temporal\Promise;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OtherListWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $stock = Stock::activities();
        $first = yield $stock->first();
        $waits = [];
        if ($first > 1) {
            $waits[] = $stock->count(1);
        }
        yield Promise::all($waits);
        $waits = [];
        $drops[] = $stock->drop();
        yield Promise::all($waits);
    }
}
