<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownEqualityWorkflow
{
    #[WorkflowMethod]
    public function run($x)
    {
        if ($x === 'a') {
            return 'yes';
        }

        return 'no';
    }
}
