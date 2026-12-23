<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NamedArgumentWorkflow
{
    #[WorkflowMethod('NamedArgument')]
    public function run()
    {
        return $this->price(discount: 2, amount: 10);
    }

    private function price(int $amount, int $discount = 0, int $tax = 1): int
    {
        return $amount - $discount + $tax;
    }
}
