<?php

declare(strict_types=1);

namespace App\Docblock;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LocalTimeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $day = Workflow::now()->modify('+1 day')->format('Y-m-d');
        yield Workflow::executeActivity('report', [$day], \Temporal\Activity\ActivityOptions::new()->withStartToCloseTimeout(5), 'string');

        return 'done';
    }
}
