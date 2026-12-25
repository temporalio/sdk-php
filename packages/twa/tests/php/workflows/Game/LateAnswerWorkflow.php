<?php

declare(strict_types=1);

namespace App\Game;

use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LateAnswerWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $stock = Stock::activities();
        $first = yield $stock->first();
        $order = 0;
        $timer = Workflow::timer(5)->then(static function () use (&$order) {
            $order = $order === 0 ? 1 : $order;
        });
        $count = $stock->count(1)->then(static function () use (&$order) {
            $order = $order === 0 ? 2 : $order;
        });
        yield Promise::all([$timer, $count]);
        if ($first > 1) {
            if ($order === 1) {
                yield $stock->drop();
            }
        } elseif ($order === 2) {
            yield $stock->drop();
        }
    }
}
