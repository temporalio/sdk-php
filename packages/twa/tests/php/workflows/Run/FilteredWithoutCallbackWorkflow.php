<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FilteredWithoutCallbackWorkflow
{
    #[WorkflowMethod('FilteredWithoutCallback')]
    public function run(string $first, string $second, string $third)
    {
        $kept = \array_filter([$first, $second, $third]);

        return [$kept, \implode(' ', $kept)];
    }
}
