<?php

declare(strict_types=1);

namespace App\Options;

use Temporal\Workflow;
use Temporal\Workflow\ContinueAsNewOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ContinueAsNewOptionsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(1);

        return yield Workflow::continueAsNew(
            'Next',
            [],
            ContinueAsNewOptions::new()->withTaskQueue('queue')->withWorkflowRunTimeout(50)->withWorkflowTaskTimeout(5),
        );
    }
}
