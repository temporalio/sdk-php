<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UserMethod
{
    #[WorkflowMethod]
    public function run()
    {
        return call_user_func([CallClock::class, 'now']);
    }
}
