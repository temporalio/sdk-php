<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PrintedWorkflow
{
    #[WorkflowMethod('Printed')]
    public function run(string $name)
    {
                yield Workflow::timer(1);
                echo 'Hello ', $name, 5;
                $printed = print $name;

                return $printed;
    }
}
