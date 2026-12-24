<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class BatchWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $queue = yield $shop->rows();
        while ($batch = array_splice($queue, 0, 10)) {
            yield $shop->ship($batch);
        }
    }
}
