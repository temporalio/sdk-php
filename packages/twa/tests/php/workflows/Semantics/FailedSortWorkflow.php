<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FailedSortWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $numbers = [2, 1];
        usort($numbers, static function (int $first, int $second): int {
            if ($first === 1 || $second === 1) {
                throw new \DomainException('one');
            }

            return $first <=> $second;
        });
        yield Shop::activities()->ship();
    }
}
