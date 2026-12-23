<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Argument
{
    #[WorkflowMethod('Example')]
    public function run()
    {
        yield Workflow::executeActivity('alpha', [2], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
    }
}
