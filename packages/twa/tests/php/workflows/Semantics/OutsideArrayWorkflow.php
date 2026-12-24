<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class Basket
{
    public array $items = [];
}

#[WorkflowInterface]
final class OutsideArrayWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $basket = new Basket();
        $basket->items = [5, 4];
        $sum = 0;
        foreach ($basket->items as $item) {
            $sum += $item;
        }

        return $sum;
    }
}
