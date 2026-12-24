<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownResult
{
    #[WorkflowMethod('Example')]
    public function run()
    {
        return yield Workflow::executeActivity('load', [], ActivityOptions::new()->withStartToCloseTimeout(10));
    }
}
