<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DoWhileWorkflow
{
    #[WorkflowMethod]
    public function run(Order $order)
    {
        $count = 0;
        do {
            $count += mt_rand(1, 2);
        } while ($count < $order->items);

        return $count;
    }
}
