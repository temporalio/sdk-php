<?php

namespace Example;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LoopOnUnknownData
{
    #[WorkflowMethod]
    public function run(\Countable $names)
    {
        while ($names->count() > 0) {
        }

        return 'empty';
    }
}
