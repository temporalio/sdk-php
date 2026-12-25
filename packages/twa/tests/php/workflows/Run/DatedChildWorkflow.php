<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DatedChildWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        return yield Workflow::executeChildWorkflow('Child', [], null, \DateTimeImmutable::class);
    }
}
