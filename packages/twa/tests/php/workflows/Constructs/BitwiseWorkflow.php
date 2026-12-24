<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class BitwiseWorkflow
{
    #[WorkflowMethod('Bitwise')]
    public function run(int $left, int $right)
    {
        $flags = $left;
        $flags |= 8;
        $flags &= ~2;
        $flags ^= 1;

        return [$left & $right, $left | $right, $left ^ $right, ~$left, $flags];
    }
}
