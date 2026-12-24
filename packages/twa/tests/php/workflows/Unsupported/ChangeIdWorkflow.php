<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChangeIdWorkflow
{
    #[WorkflowMethod('Example')]
    public function run()
    {
        $id = yield Workflow::executeActivity('id', [], ActivityOptions::new()->withStartToCloseTimeout(10));
        return yield Workflow::getVersion($id, Workflow::DEFAULT_VERSION, 1);
    }
}
