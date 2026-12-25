<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DynamicObject
{
    #[WorkflowMethod]
    public function run(string $name)
    {
        $clock = new CallClock();
        return $clock->$name();
    }
}
