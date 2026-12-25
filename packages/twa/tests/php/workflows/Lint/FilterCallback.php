<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FilterCallback
{
    #[WorkflowMethod]
    public function run()
    {
        return array_filter([1], 'time');
    }
}
