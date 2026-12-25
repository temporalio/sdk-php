<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FirstOfTwoCallbacksWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return \array_udiff_uassoc([1], [2], 'App\compare', 'strcmp');
    }
}
