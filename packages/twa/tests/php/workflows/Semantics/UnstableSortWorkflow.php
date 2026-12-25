<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnstableSortWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $numbers = [2, 1];
        usort($numbers, static fn(int $first, int $second): int => $first > $second ? 1 : 0);
        if ($numbers[0] === 1) {
            yield Shop::activities()->ship();
        }
    }
}
