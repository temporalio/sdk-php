<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MapCallback
{
    #[WorkflowMethod]
    public function run()
    {
        return array_map('time', [1]);
    }
}
