<?php

declare(strict_types=1);

namespace App\Game;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OpenRoundsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $stock = Stock::activities();
        $first = yield $stock->first();
        $count = 0;
        while ($count < $first) {
            $count++;
            yield $stock->count(1);
        }
        if ($count < 3) {
            yield $stock->drop();
        }
    }
}
