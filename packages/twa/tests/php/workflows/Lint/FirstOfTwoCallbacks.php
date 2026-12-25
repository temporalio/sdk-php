<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FirstOfTwoCallbacks
{
    #[WorkflowMethod]
    public function run()
    {
        return array_udiff_uassoc([1], [2], 'time', 'strcmp');
    }
}
