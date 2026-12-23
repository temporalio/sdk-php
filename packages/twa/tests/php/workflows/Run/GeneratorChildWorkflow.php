<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class GeneratorChildWorkflow
{
    #[WorkflowMethod('GeneratorChild')]
    public function run(): \Generator
    {
        yield Workflow::timer(1);

        return 'done';
    }
}
