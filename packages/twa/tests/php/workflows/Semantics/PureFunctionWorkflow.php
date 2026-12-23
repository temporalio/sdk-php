<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PureFunctionWorkflow
{
    #[WorkflowMethod('PureFunction')]
    public function run(string $name, ?array $tags)
    {
        $clean = strtolower(trim($name));
        if (str_contains($clean, 'ann') || str_starts_with(strtoupper($clean), 'B')) {
            yield Workflow::timer(1);
        }
        if (is_array($tags) && !is_string($name) === false && is_int(strlen($clean)) && !is_bool($tags)) {
            yield Workflow::timer(2);
        }
        $merged = array_merge(['size' => mb_strlen($clean)], $tags ?? [], ['last']);

        return [$clean, $merged];
    }
}
