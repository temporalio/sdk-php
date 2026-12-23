<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MatchStepWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $first = 1;
        $count = 0;
        $list = [$first, match (2) {
            1 => 0,
            2 => ++$first,
        }, ++$count, ++$count, ++$count];
        $text = (string) $first . match ($count) {
            3 => 'x',
        };

        return [$list, $text, $first];
    }
}
