<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class BoolTextWorkflow
{
    #[WorkflowMethod('BoolText')]
    public function run(bool $flag)
    {
                yield Workflow::timer(1);

                return ["a$flag", 'b' . !$flag, (string) $flag];
    }
}
