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
        $m = ['b' => 1, 'a' => $n, 'C' => 3];
        ksort($m);
        $k = [10 => 'x', 9 => 'y', -1 => 'z'];
        krsort($k);

        return [$m, $k, array_keys($m), array_key_first($k)];
    }
}
