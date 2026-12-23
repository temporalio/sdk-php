<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ForwardDate
{
    #[WorkflowMethod]
    public function run()
    {
        call_user_func('gmdate', 'Y', 0);
        return call_user_func('date', 'Y', null);
    }
}
