<?php

declare(strict_types=1);

namespace App\Dto;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DtoMixedWorkflow
{
    #[WorkflowMethod('DtoMixed')]
    public function run(Envelope $envelope)
    {
        yield Workflow::timer(1);

        return $envelope->value;
    }
}
