<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class InvokeFunction
{
    #[WorkflowMethod]
    public function run()
    {
        $unused = getdate(...);
        $f = time(...);
        return $f();
    }
}
