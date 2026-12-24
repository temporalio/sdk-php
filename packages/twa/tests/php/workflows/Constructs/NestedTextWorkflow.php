<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NestedTextWorkflow
{
    #[WorkflowMethod('NestedText')]
    public function run(string $owner)
    {
                $path = new Path(new Name($owner), 'readme');
                yield Workflow::timer(1);

                return "at $path";
    }
}
