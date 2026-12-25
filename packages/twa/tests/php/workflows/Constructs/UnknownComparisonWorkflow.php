<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownComparisonWorkflow
{
    #[WorkflowMethod('UnknownComparison')]
    public function run(string $text, int $size)
    {
        yield Workflow::timer(1);

        return [
            $text < 'b',
            $text <=> 'b',
            $text == '01',
            $text == $size,
            new Weight(1) == new Weight(2),
            [1, 2] == [2, 1],
            max($text, 'b'),
        ];
    }
}
