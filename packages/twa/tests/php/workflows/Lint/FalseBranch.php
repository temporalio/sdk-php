<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FalseBranch
{
    #[WorkflowMethod]
    public function run()
    {
        if (false) {
            return time();
        }
        return 1;
    }
}
