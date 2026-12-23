<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TimestampWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [
            date('Y', 0), gmdate('Y', 0), idate('Y', 0), getdate(0), localtime(0), localtime(0, true),
            strtotime('+1 day', 0), mktime(0, 0, 0, 1, 1, 2020), gmmktime(0, 0, 0, 1, 1, 2020),
            gmmktime(12),
        ];
    }
}
