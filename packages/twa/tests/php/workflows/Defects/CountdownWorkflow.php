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
        return [\array_reverse([1, 2, $from]), \array_reverse([$from]), \array_reverse(['a' => 1, 5 => $from]), \array_reverse([])];
    }
}
