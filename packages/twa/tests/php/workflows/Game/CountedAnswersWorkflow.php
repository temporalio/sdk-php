<?php

declare(strict_types=1);

namespace App\Game;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CountedAnswersWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $stock = Stock::activities();
        $first = yield $stock->first();
        $second = yield $stock->second();
        $count = 0;
        if ($first > 1) {
            $count++;
        }
        if ($second > 1) {
            $count++;
        }
        if ($count !== 1) {
            yield $stock->drop();
        }
    }
}
