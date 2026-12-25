<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SortedResultWorkflow
{
    #[WorkflowMethod('SortedResult')]
    public function run(int $n)
    {
        yield Workflow::newUntypedActivityStub()->execute('work');
        $m = ['C' => 3, 'a' => $n, 'b' => 1];
        $k = [10 => 'x', 9 => 'y', -1 => 'z'];

        return [$m, $k, array_keys($m), array_key_first($k)];
    }
}
