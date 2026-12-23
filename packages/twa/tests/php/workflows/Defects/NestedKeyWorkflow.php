<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NestedKeyWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $first = [];
        $first['x']['y'] ??= 5;
        $second = [];
        $second['x']['y'] = 5;
        $second['x']['z'][] = 6;
        $third = [];

        return [$first, $second, $third['x']['y'] ?? 7, isset($third['x']['y'])];
    }
}
