<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PowerWorkflow
{
    #[WorkflowMethod('Power')]
    public function run(int $base, int $exponent)
    {
        $grown = $base;
        $grown **= 2;

        return [$base ** $exponent, $grown, $base ** 0, 2 ** 10];
    }
}
