<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SortedMixedKeysWorkflow
{
    #[WorkflowMethod('SortedMixedKeys')]
    public function run()
    {
        yield Workflow::timer(1);
        $mixed = ['b' => 1, 3 => 2];
        ksort($mixed);
        $numbers = ['1.5' => 1, '10.5' => 2];
        ksort($numbers);
        $flagged = [2 => 1, 1 => 2];
        ksort($flagged, SORT_STRING);

        return [$mixed, $numbers, $flagged];
    }
}
