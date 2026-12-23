<?php

declare(strict_types=1);

namespace App;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RequiredWorkflow
{
    #[WorkflowMethod]
    public function run(string $who, int $count, bool $ok): array
    {
        return [$who, $count, $ok];
    }
}
