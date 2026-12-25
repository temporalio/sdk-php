<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ForgottenTimerWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        Workflow::timer(60);
        yield Workflow::executeActivity('send', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
    }
}
