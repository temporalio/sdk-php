<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ForwardArrayDate
{
    #[WorkflowMethod]
    public function run()
    {
        call_user_func_array('gmdate', ['Y', 0]);
        return call_user_func_array('date', ['Y', null]);
    }
}
