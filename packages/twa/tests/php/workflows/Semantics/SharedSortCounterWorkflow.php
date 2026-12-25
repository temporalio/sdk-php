<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SharedSortCounterWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $comparisons = 0;
        $numbers = [2, 1];
        usort($numbers, static function (int $first, int $second) use (&$comparisons): int {
            $comparisons++;

            return $first <=> $second;
        });
        if ($comparisons === 1) {
            yield Shop::activities()->ship();
        }
    }
}
