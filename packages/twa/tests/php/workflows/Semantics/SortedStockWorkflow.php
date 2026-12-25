<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SortedStockWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $stock = ['pen' => 2, 'cup' => 1];
        uasort($stock, static fn(int $first, int $second): int => $first <=> $second);
        foreach ($stock as $name => $count) {
            if ($name === 'cup') {
                yield Shop::activities()->ship();
            }
            break;
        }
    }
}
