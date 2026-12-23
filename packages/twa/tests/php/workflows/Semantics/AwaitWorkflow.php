<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AwaitWorkflow
{
    #[WorkflowMethod('Await')]
    public function run()
    {
        return [yield Workflow::await(fn() => true), yield Workflow::await(fn() => false, fn() => true)];
    }
}
