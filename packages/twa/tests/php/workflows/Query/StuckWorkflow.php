<?php

declare(strict_types=1);

namespace App\Query;

use Temporal\Workflow\QueryMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StuckWorkflow
{
    private int $count = 1;

    #[WorkflowMethod('Stuck')]
    public function run()
    {
        throw new \ArithmeticError('overflow');
    }

    #[QueryMethod('count')]
    public function count(): int
    {
        return $this->count;
    }
}
