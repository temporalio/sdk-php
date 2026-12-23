<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class WalkCallback
{
    #[WorkflowMethod]
    public function run()
    {
        $values = [1, 2];
        return array_walk($values, 'time');
    }
}
