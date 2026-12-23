<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UninitializedElementWorkflow
{
    private array $marks;

    #[WorkflowMethod]
    public function run()
    {
        return $this->marks['a'] ?? 0;
    }
}
