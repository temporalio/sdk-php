<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NewDefaultWorkflow
{
    #[WorkflowMethod]
    public function run(Greeting $greeting = new Greeting())
    {
        $greeting->size++;

        return yield Workflow::executeActivity('a', [$greeting->prefix, $greeting->size], ActivityOptions::new()->withStartToCloseTimeout(5));
    }
}
