<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StackWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $stack = yield $shop->rows();
        while ($stack !== []) {
            $order = array_pop($stack);
            yield $shop->ship($order);
        }
    }
}
