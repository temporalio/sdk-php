<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UserFunction
{
    #[WorkflowMethod]
    public function run()
    {
        return call_user_func('time');
    }
}
