<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RewordedMessageWorkflow
{
    #[WorkflowMethod('RewordedMessage')]
    public function run()
    {
        yield Workflow::timer(1);

        throw new Reworded('late');
    }
}
