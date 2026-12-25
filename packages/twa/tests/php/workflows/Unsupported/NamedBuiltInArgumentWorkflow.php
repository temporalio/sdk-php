<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NamedBuiltInArgumentWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return \str_contains(needle: 'x', haystack: 'axb');
    }
}
