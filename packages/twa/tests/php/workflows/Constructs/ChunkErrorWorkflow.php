<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChunkErrorWorkflow
{
    #[WorkflowMethod('ChunkError')]
    public function run(int $size)
    {
                yield Workflow::timer(1);

                return array_chunk([1, 2], $size);
    }
}
