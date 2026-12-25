<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\ContinueAsNewOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OptionOrderWorkflow
{
    private int $count = 0;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::continueAsNew(
            options: ContinueAsNewOptions::new()->withWorkflowTaskTimeout(++$this->count),
            type: 'OptionOrder',
            args: [$this->count],
        );
    }
}
