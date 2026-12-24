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
        while ($batch = array_splice($queue, 0, 2)) {
            yield Workflow::timer(count($batch));
            $batches[] = $batch;
        }
        array_splice($queue, 0, 0, [7, 8, 9]);
        $cut = array_splice($queue, -2, 1);
        $named = ['a' => 1, 5 => 2, 'b' => 3, 9 => 4];
        $middle = array_splice($named, 1, -1, [6, 6]);
        $letters = ['x', 'y', 'z'];
        $rest = array_splice($letters, 1);
        $none = array_splice($letters, 5, 2);
        $kept = array_splice($letters, -9, -7);
        $letters[] = 'n';

        return $kept;
    }
}
