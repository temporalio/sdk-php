<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentInputWorkflow
{
    #[WorkflowMethod('AbsentInput')]
    public function run()
    {
        yield Workflow::timer(1);
        try {
            return Workflow::getInput()->getValue(3, 'int');
        } catch (\OutOfBoundsException $error) {
            return [$error->getMessage(), Workflow::getInput()->getValue(0)];
        }
    }
}
