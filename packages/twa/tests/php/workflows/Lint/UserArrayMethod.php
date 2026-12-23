<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UserArrayMethod
{
    #[WorkflowMethod]
    public function run()
    {
        $f = [CallClock::class, 'now'];
        return call_user_func_array($f, []);
    }
}
