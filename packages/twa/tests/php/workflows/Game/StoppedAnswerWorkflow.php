<?php

declare(strict_types=1);

namespace App\Game;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StoppedAnswerWorkflow
{
    #[WorkflowMethod]
    public function run(int $items)
    {
        $stock = Stock::activities();
        $first = yield $stock->first();
        if ($first > 1) {
            yield $stock->drop();
        } else {
            yield $stock->count(1);
            yield $stock->count($items * 2);
            yield $stock->drop();
        }
    }
}
