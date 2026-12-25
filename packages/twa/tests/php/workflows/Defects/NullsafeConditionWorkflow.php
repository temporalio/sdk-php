<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NullsafeConditionWorkflow
{
    #[WorkflowMethod]
    public function run(?NullsafeFlag $flag = null)
    {
        $branch = 'slow';
        if ($flag?->rush) {
            $branch = 'rush';
        }

        return [$branch, $flag?->rush, !$flag?->rush, $flag?->rush ? 1 : 2, (bool) $flag?->rush];
    }
}
