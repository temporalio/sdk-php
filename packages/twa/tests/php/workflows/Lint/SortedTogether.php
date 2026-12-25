<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SortedTogether
{
    private static array $labels = [];

    #[WorkflowMethod]
    public function run()
    {
        $values = [2, 1];
        return array_multisort($values, SORT_ASC, self::$labels);
    }
}
