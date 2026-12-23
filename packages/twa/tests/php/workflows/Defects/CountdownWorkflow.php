<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CountdownWorkflow
{
    #[WorkflowMethod]
    public function run(int $from)
    {
        return [\range($from, 1), \range($from, $from), \range(1, $from), \range(-1, -$from)];
    }
}
