<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LateCallback
{
    #[WorkflowMethod]
    public function run()
    {
        return register_shutdown_function('time');
    }
}
