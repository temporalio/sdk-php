<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DuplicateKeysWorkflow
{
    #[WorkflowMethod('DuplicateKeys')]
    public function run(string $name)
    {
        return [\array_fill_keys(['a', 'b', 'a'], true), [$name => 1, 'x' => 2]];
    }
}
