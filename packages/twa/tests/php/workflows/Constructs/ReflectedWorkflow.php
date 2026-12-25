<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReflectedWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return (new \ReflectionClass($this))->getShortName();
    }
}
