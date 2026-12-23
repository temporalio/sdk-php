<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownNamedArgumentWorkflow
{
    #[WorkflowMethod('UnknownNamedArgument')]
    public function run()
    {
        return $this->price(amount: 10, rebate: 2);
    }

    private function price(int $amount, int $discount = 0, int $tax = 1): int
    {
        return $amount - $discount + $tax;
    }
}
