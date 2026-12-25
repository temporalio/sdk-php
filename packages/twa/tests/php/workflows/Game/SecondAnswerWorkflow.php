<?php

declare(strict_types=1);

namespace App\Game;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SecondAnswerWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $stock = Stock::activities();
        $first = yield $stock->first();
        $second = yield $stock->second();
        if ($first > 1) {
            yield $stock->drop();
        } elseif ($second > 1) {
            yield $stock->drop();
        }
    }
}
