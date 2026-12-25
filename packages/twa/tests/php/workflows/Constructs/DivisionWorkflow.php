<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DivisionWorkflow
{
    #[WorkflowMethod('Division')]
    public function run(int $total, int $parts)
    {
        $share = $total;
        $share /= 4;

        try {
            $failed = $total / ($parts - 2);
        } catch (\DivisionByZeroError $error) {
            $failed = $error->getMessage();
        }

        return [12 / 4, $total / $parts, $share, $failed];
    }
}
