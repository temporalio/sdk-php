<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StoredArrow
{
    #[WorkflowMethod]
    public function run()
    {
        $f = fn () => random_int(0, 1);
        return yield Workflow::sideEffect($f);
    }
}
