<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CountedSortWorkflow
{
    private int $comparisons = 0;

    #[WorkflowMethod]
    public function run()
    {
        $numbers = [2, 1];
        usort($numbers, function (int $first, int $second): int {
            $this->comparisons++;

            return $first <=> $second;
        });
        if ($this->comparisons === 1) {
            yield Shop::activities()->ship();
        }
    }
}
