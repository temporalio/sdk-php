<?php

declare(strict_types=1);

namespace App\State;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChangingAnswerWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $info = Workflow::getInfo();
        $count = $info->historyLength > 100 ? 1 : 0;
        yield Workflow::timer(1);
        $count += $info->historyLength > 100 ? 1 : 0;

        return $count;
    }
}
