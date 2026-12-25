<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class KnownBatchWorkflow
{
    #[WorkflowMethod('KnownBatch')]
    public function run()
    {
        $queue = [1, 2, 3, 4, 5];
        $batches = [];
        while (($first = array_shift($queue)) !== null) {
            $batch = $queue === [] ? [$first] : [$first, array_shift($queue)];
            yield Workflow::timer(count($batch));
            $batches[] = $batch;
        }

        return $batches;
    }
}
