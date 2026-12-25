<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NumericTextWorkflow
{
    #[WorkflowMethod('NumericText')]
    public function run(string $text, ?int $none)
    {
        yield Workflow::timer(1);
        $count = $text;
        $count++;
        $total = $text;
        $total += 2;
        $none++;

        return [$text * 2, -$text, 7 % $text, $count, $total, true + 1, [1] + [2, 3], $none];
    }
}
