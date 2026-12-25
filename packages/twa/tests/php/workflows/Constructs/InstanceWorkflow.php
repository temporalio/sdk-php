<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class InstanceWorkflow
{
    public string $name = 'first';

    #[WorkflowMethod('Instance')]
    public function run()
    {
        yield Workflow::timer(1);
        CurrentInstance::rename('second');

        return [$this->name, Workflow::getInstance() === $this];
    }
}
