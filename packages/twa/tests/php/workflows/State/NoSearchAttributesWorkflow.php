<?php

declare(strict_types=1);

namespace App\State;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NoSearchAttributesWorkflow
{
    #[WorkflowMethod]
    public function run(?string $status)
    {
        Workflow::upsertSearchAttributes(\array_filter(['status' => $status]));
        yield Workflow::timer(1);
    }
}
