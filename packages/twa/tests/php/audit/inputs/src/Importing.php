<?php

declare(strict_types=1);

namespace Example\Inputs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Importing
{
    #[WorkflowMethod]
    public function run(Chunk $chunk)
    {
        for ($offset = 0; $offset < $chunk->total; $offset += $chunk->size) {
            yield Workflow::executeActivity('process', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        }
    }
}
