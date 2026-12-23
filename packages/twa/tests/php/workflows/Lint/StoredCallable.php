<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StoredCallable
{
    #[WorkflowMethod]
    public function run()
    {
        $f = time(...);
        return yield Workflow::sideEffect($f);
    }
}
