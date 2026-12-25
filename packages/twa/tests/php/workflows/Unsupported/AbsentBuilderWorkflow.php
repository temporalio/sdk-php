<?php

declare(strict_types=1);

namespace App\Unsupported;

use App\Activities;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentBuilderWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        yield AbsentBuilderOptions::make()->build(Activities::class)->withdraw('A', 'ref', 1);
    }
}
