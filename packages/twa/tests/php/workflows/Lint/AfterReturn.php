<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AfterReturn
{
    #[WorkflowMethod]
    public function run()
    {
        return 1;
        echo "no";
    }
}
