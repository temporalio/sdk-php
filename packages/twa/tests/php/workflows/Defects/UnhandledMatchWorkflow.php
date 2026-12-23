<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnhandledMatchWorkflow
{
    #[WorkflowMethod]
    public function run($value)
    {
        yield Workflow::timer(1);
        try {
            return match ($value) {
                1 => 'one',
            };
        } catch (\UnhandledMatchError $error) {
            return $error->getMessage();
        }
    }
}
