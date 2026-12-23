<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class VariableVersionWorkflow
{
    #[WorkflowMethod('Example')]
    public function run()
    {
        $id = yield Workflow::executeActivity('id', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'string');
        return yield Workflow::getVersion($id, Workflow::DEFAULT_VERSION, 1);
    }
}
